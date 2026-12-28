//! The Java activity owns SAF grants and performs file IO off the UI thread.
//! Only summaries and requested actions cross JNI.
use crate::{
    routing::{self, Engine},
    AppWindow, HomeState, InstancesState, LibraryState, Nav,
};
use jni::{
    objects::{GlobalRef, JClass, JObject, JString, JValue},
    JNIEnv, JavaVM,
};
use serde::Deserialize;
use serde_json::{json, Value};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::sync::Arc;

#[derive(Clone, Debug, Deserialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub loader: String,
    pub version: String,
    #[serde(default)]
    pub loader_version: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Response {
    skin_front: Vec<i32>,
    skin_back: Vec<i32>,
    skin_error: String,
    items: Option<Vec<Item>>,
    folder: String,
    selected: String,
    message: String,
    error: String,
}

pub struct Bridge {
    vm: JavaVM,
    activity: GlobalRef,
}
impl Bridge {
    pub fn new(app: &slint::android::AndroidApp) -> jni::errors::Result<Self> {
        // AndroidApp owns the activity pointer. Hold a separate global reference
        // only for this launcher's lifetime, never delete Android's own reference.
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }?;
        let activity = {
            let env = vm.attach_current_thread()?;
            let borrowed = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
            env.new_global_ref(&borrowed)?
        };
        Ok(Self { vm, activity })
    }
    fn send(&self, command: String) -> jni::errors::Result<()> {
        let mut env = self.vm.attach_current_thread()?;
        let value = env.new_string(command)?;
        let result = env.call_method(
            &self.activity,
            "libraryCommand",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&value)],
        );
        if result.is_err() && env.exception_check()? {
            env.exception_clear()?;
        }
        result.map(|_| ())
    }
}

thread_local! {
    static WINDOW: RefCell<slint::Weak<AppWindow>> = RefCell::default();
    static BRIDGE: RefCell<Option<Arc<Bridge>>> = const { RefCell::new(None) };
    static ITEMS: RefCell<Vec<Item>> = const { RefCell::new(Vec::new()) };
}

fn skin_image(pixels: &[i32]) -> slint::Image {
    let mut data = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(16, 32);
    for (pixel, argb) in data.make_mut_slice().iter_mut().zip(pixels) {
        let [a, r, g, b] = argb.to_be_bytes();
        *pixel = slint::Rgba8Pixel::new(r, g, b, a);
    }
    slint::Image::from_rgba8(data)
}
fn deliver(reply: Response) {
    let _ = slint::invoke_from_event_loop(move || {
        let Some(app) = WINDOW.with_borrow(|w| w.upgrade()) else {
            return;
        };
        let ui = app.global::<LibraryState>();
        ui.set_busy(false);
        ui.set_skin_error(reply.skin_error.into());
        if reply.skin_front.len() == 512 && reply.skin_back.len() == 512 {
            ui.set_skin_front(skin_image(&reply.skin_front));
            ui.set_skin_back(skin_image(&reply.skin_back));
        }
        app.global::<HomeState>().set_loading(false);
        app.global::<InstancesState>().set_loading(false);
        if !reply.error.is_empty() {
            ui.set_message(reply.error.into());
            return;
        }
        if let Some(items) = reply.items {
            let previous = app.global::<HomeState>().get_selected_id();
            let selected = if reply.selected.is_empty() && ui.get_folder() == reply.folder.as_str()
            {
                previous.as_str()
            } else {
                reply.selected.as_str()
            };
            ui.set_folder(reply.folder.into());
            ITEMS.with_borrow_mut(|current| *current = items.clone());
            crate::state::apply(&app, items, selected);
            if !reply.selected.is_empty() {
                ui.set_create_open(false);
                ui.set_create_name("".into());
                app.global::<HomeState>().set_notice_text("".into());
                app.global::<InstancesState>().set_play_error("".into());
            }
        }
        ui.set_message(reply.message.into());
    });
}

#[no_mangle]
pub extern "system" fn Java_space_vortexmc_android_VortexActivity_libraryResult(
    mut env: JNIEnv,
    _class: JClass,
    text: JString,
) {
    let parsed = env
        .get_string(&text)
        .ok()
        .map(String::from)
        .and_then(|s| serde_json::from_str::<Response>(&s).ok());
    deliver(parsed.unwrap_or_else(|| Response {
        error: "Could not read the folder response. Try refreshing.".into(),
        ..Default::default()
    }));
}

fn request(command: Value, message: &str) {
    let Some(app) = WINDOW.with_borrow(|w| w.upgrade()) else {
        return;
    };
    let ui = app.global::<LibraryState>();
    if ui.get_busy() {
        return;
    }
    let Some(bridge) = BRIDGE.with_borrow(Clone::clone) else {
        ui.set_message("Android storage is unavailable. Reopen VortexMC.".into());
        return;
    };
    ui.set_busy(true);
    ui.set_message(message.into());
    std::thread::spawn(move || {
        if bridge.send(command.to_string()).is_err() {
            deliver(Response {
                error: "Could not open Android storage. Try again.".into(),
                ..Default::default()
            });
        }
    });
}

pub fn play(app: &AppWindow, id: &str) {
    let kind = ITEMS.with_borrow(|items| {
        items
            .iter()
            .find(|row| row.id == id)
            .and_then(|i| routing::route(&i.loader))
    });
    let message = match kind {
        Some(engine) => {
            let horizon = engine == Engine::Horizon;
            let op = if horizon { "horizon" } else { "java" };
            let item = ITEMS.with_borrow(|items| items.iter().find(|row| row.id == id).cloned());
            if let Some(item) = item {
                app.global::<HomeState>().set_notice_text("".into());
                app.global::<InstancesState>().set_play_error("".into());
                request(
                    json!({"op":op,"id":item.id,"version":item.version,"loader":item.loader,
                    "loader_version":item.loader_version}),
                    if horizon { "Opening Horizon…" } else { "Preparing Java…" },
                );
            }
            return;
        }
        None => "Select an instance with a supported loader.",
    };
    app.global::<HomeState>().set_notice_text(message.into());
    app.global::<InstancesState>()
        .set_play_error(message.into());
}

pub fn connect(app: &AppWindow, bridge: jni::errors::Result<Bridge>) {
    WINDOW.with_borrow_mut(|w| *w = app.as_weak());
    BRIDGE.with_borrow_mut(|slot| *slot = bridge.ok().map(Arc::new));
    let ui = app.global::<LibraryState>();
    ui.on_pick_skin(|| request(json!({"op":"skin"}), "Choose a skin PNG…"));
    ui.on_choose(|| request(json!({"op":"choose"}), "Choose a local game folder…"));
    ui.on_import_folder(|| {
        request(
            json!({"op":"import"}),
            "Choose an instance folder to import…",
        )
    });
    ui.on_manage(|id| {
        if !id.is_empty() {
            request(json!({"op":"manage","id":id.as_str()}), "Reading instance…");
        }
    });
    ui.on_duplicate(|id| {
        if !id.is_empty() {
            request(
                json!({"op":"duplicate","id":id.as_str()}),
                "Copying this instance…",
            );
        }
    });
    ui.on_create(|name, loader, version| {
        let name = name.trim();
        let kind = loader.trim().to_ascii_lowercase();
        let version = if kind == "horizon" {
            "26.3"
        } else {
            version.trim()
        };
        if let Err(message) = routing::validate(name, &kind, version) {
            if let Some(app) = WINDOW.with_borrow(|w| w.upgrade()) {
                app.global::<LibraryState>().set_message(message.into());
            }
            return;
        }
        request(
            json!({"op":"create","name":name,"loader":kind,"version":version}),
            "Creating instance…",
        );
    });
    app.global::<Nav>()
        .on_refresh_page(|| request(json!({"op":"list"}), "Reading instances…"));
    request(json!({"op":"list"}), "Reading instances…");
}
pub fn disconnect() {
    BRIDGE.with_borrow_mut(|slot| *slot = None);
    WINDOW.with_borrow_mut(|w| *w = Default::default());
    ITEMS.with_borrow_mut(Vec::clear);
}
