//! The Java activity owns SAF grants and performs file IO off the UI thread.
//! Only summaries and requested actions cross JNI.
use crate::{
    routing::{self, Engine},
    AppWindow, Chrome, DiscoverState, HomeState, HorizonState, InstancesState, JoinInstance,
    LibraryState, Nav, PanelsState, SettingsMoreState, SkinThumb,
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

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SkinGalleryItemPayload {
    pub id: String,
    pub name: String,
    pub meta: String,
    pub fav: bool,
    pub equipped: bool,
    pub pixels: Vec<i32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SkinGalleryPayload {
    pub section: String,
    pub offset: i32,
    pub has_more: bool,
    pub note: String,
    pub items: Vec<SkinGalleryItemPayload>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub loader: String,
    pub version: String,
    #[serde(default)]
    pub loader_version: String,
    #[serde(default)]
    pub seconds: u64,
    #[serde(default)]
    pub played: u64,
    #[serde(default)]
    pub sessions: u64,
    #[serde(default)]
    pub prepared: bool,
    #[serde(default)]
    pub worlds:i32,
    #[serde(default)]
    pub screenshots:i32,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Response {
    catalog: Option<crate::catalog::Reply>,
    profile_name: String,
    profile_status: String,
    pub ms_account_name: String,
    skin_front: Vec<i32>,
    skin_back: Vec<i32>,
    skin_error: String,
    skin_selected_id: String,
    skin_selected_name: String,
    skin_gallery: Option<SkinGalleryPayload>,
    settings: Option<crate::pages::SettingsPayload>,
    storage_stats: Option<crate::pages::StorageStatsPayload>,
    security_status: Option<String>,
    items: Option<Vec<Item>>,
    folder: String,
    selected: String,
    message: String,
    error: String,
    running_id: Option<String>,
    update_status: String,
    prep: Option<crate::panels::PrepPayload>,
    notification: Option<crate::panels::NotificationPayload>,
    logs: Option<crate::pages::LogsPayload>,
    instance_detail: Option<crate::pages::InstanceDetailPayload>,
    trash: Option<crate::pages::TrashPayload>,
    servers: Option<crate::pages::ServersPayload>,
    pub mc_versions: Vec<String>,
}

const CURATED_VERSIONS: &[&str] = &[
    "1.21.5", "1.21.4", "1.21.1", "1.20.6", "1.20.4", "1.20.1", "1.19.4", "1.19.2", "1.18.2",
    "1.16.5",
];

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
    static RUNNING_ID: RefCell<String> = const { RefCell::new(String::new()) };
}

pub fn running_id() -> String {
    RUNNING_ID.with_borrow(Clone::clone)
}

pub fn app_window() -> Option<AppWindow> {
    WINDOW.with_borrow(|w| w.upgrade())
}

pub fn is_running(id: &str) -> bool {
    !id.is_empty() && RUNNING_ID.with_borrow(|r| r == id)
}

pub fn java_join_instances() -> Vec<JoinInstance> {
    ITEMS.with_borrow(|items| {
        items
            .iter()
            .filter(|i| !i.loader.eq_ignore_ascii_case("horizon"))
            .map(|i| JoinInstance {
                id: i.id.clone().into(),
                name: i.name.clone().into(),
            })
            .collect()
    })
}

pub fn send(command: Value) {
    let Some(bridge) = BRIDGE.with_borrow(Clone::clone) else {
        return;
    };
    std::thread::spawn(move || {
        let _ = bridge.send(command.to_string());
    });
}

fn skin_image(pixels: &[i32]) -> slint::Image {
    let mut data = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(16, 32);
    for (pixel, argb) in data.make_mut_slice().iter_mut().zip(pixels) {
        let [a, r, g, b] = argb.to_be_bytes();
        *pixel = slint::Rgba8Pixel::new(r, g, b, a);
    }
    slint::Image::from_rgba8(data)
}

fn skin_head_image(pixels: &[i32]) -> slint::Image {
    let mut data = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(8, 8);
    let dst = data.make_mut_slice();
    for y in 0..8 {
        for x in 0..8 {
            let argb = pixels[y * 16 + (4 + x)];
            let [a, r, g, b] = argb.to_be_bytes();
            dst[y * 8 + x] = slint::Rgba8Pixel::new(r, g, b, a);
        }
    }
    slint::Image::from_rgba8(data)
}
fn deliver(reply: Response) {
    let _ = slint::invoke_from_event_loop(move || {
        let Some(app) = WINDOW.with_borrow(|w| w.upgrade()) else {
            return;
        };
        if let Some(result) = reply.catalog {
            crate::catalog::deliver(&app, result);
            return;
        }
        let ui = app.global::<LibraryState>();
        let is_background_only = (reply.prep.is_some()
            || reply.skin_gallery.is_some()
            || !reply.mc_versions.is_empty())
            && reply.items.is_none()
            && reply.error.is_empty()
            && reply.notification.is_none();
        if !is_background_only {
            ui.set_busy(false);
        }
        if !reply.mc_versions.is_empty() {
            let versions: Vec<slint::SharedString> = reply
                .mc_versions
                .iter()
                .map(|v| slint::SharedString::from(v.as_str()))
                .collect();
            ui.set_available_versions(crate::model(versions.clone()));
            let discover = app.global::<DiscoverState>();
            let current = discover.get_minecraft_value();
            discover.set_versions(crate::model(versions));
            if !current.is_empty() {
                discover.set_minecraft_value(current);
            }
        }
        if !reply.skin_error.is_empty() {
            ui.set_skin_error(reply.skin_error.into());
        } else if reply.skin_front.len() == 512 {
            ui.set_skin_error("".into());
        }
        if !reply.skin_selected_id.is_empty() {
            ui.set_skin_selected_id(reply.skin_selected_id.into());
        }
        if !reply.skin_selected_name.is_empty() {
            ui.set_skin_selected_name(reply.skin_selected_name.into());
        }
        if reply.skin_front.len() == 512 && reply.skin_back.len() == 512 {
            ui.set_skin_front(skin_image(&reply.skin_front));
            ui.set_skin_back(skin_image(&reply.skin_back));
            let chrome = app.global::<Chrome>();
            chrome.set_avatar(skin_head_image(&reply.skin_front));
            chrome.set_has_avatar(true);
        }
        if let Some(gallery) = reply.skin_gallery {
            ui.set_skin_loading(false);
            if !gallery.section.is_empty() {
                ui.set_skin_section(gallery.section.into());
            }
            ui.set_skin_page(gallery.offset.max(0));
            ui.set_skin_has_more(gallery.has_more);
            ui.set_skin_gallery_note(gallery.note.into());
            let thumbs: Vec<SkinThumb> = gallery
                .items
                .into_iter()
                .map(|item| SkinThumb {
                    id: item.id.into(),
                    name: item.name.into(),
                    meta: item.meta.into(),
                    preview: if item.pixels.len() == 512 {
                        skin_image(&item.pixels)
                    } else {
                        slint::Image::default()
                    },
                    fav: item.fav,
                    equipped: item.equipped,
                })
                .collect();
            ui.set_skin_items(crate::model(thumbs));
        }
        if let Some(settings) = reply.settings {
            crate::pages::apply_settings(&app, settings);
        }
        if let Some(stats) = reply.storage_stats {
            crate::pages::apply_storage_stats(&app, stats);
        }
        if let Some(status) = reply.security_status {
            app.global::<SettingsMoreState>().set_notice_error(false);
            app.global::<SettingsMoreState>().set_notice(status.into());
        }
        if let Some(rid) = reply.running_id {
            RUNNING_ID.with_borrow_mut(|slot| *slot = rid);
            crate::state::refresh_running(&app);
        }
        if let Some(prep) = reply.prep {
            crate::panels::apply_prep(&app, prep);
        }
        if let Some(note) = reply.notification {
            crate::panels::push_notification(&app, note);
        }
        if !reply.update_status.is_empty() {
            app.global::<PanelsState>()
                .set_update_status(reply.update_status.clone().into());
            let more = app.global::<SettingsMoreState>();
            more.set_update_status(reply.update_status.clone().into());
            more.set_update_checking(false);
            more.set_update_ok(true);
            more.set_update_error(false);
            more.set_update_last_checked("Just now".into());
        }
        if let Some(logs) = reply.logs {
            crate::pages::apply_logs(&app, logs);
        }
        if let Some(detail) = reply.instance_detail {
            crate::pages::apply_instance_detail(&app, detail);
        }
        if let Some(trash) = reply.trash {
            crate::pages::apply_trash(&app, trash);
        }
        if let Some(servers) = reply.servers {
            crate::pages::apply_servers(&app, servers);
        }
        if reply.items.is_some()
            || !reply.profile_name.is_empty()
            || !reply.profile_status.is_empty()
            || !reply.ms_account_name.is_empty()
        {
            crate::panels::sync_profile(
                &app,
                &reply.profile_name,
                &reply.profile_status,
                &reply.ms_account_name,
            );
        }
        app.global::<HomeState>().set_loading(false);
        app.global::<InstancesState>().set_loading(false);
        if !reply.error.is_empty() {
            ui.set_message(reply.error.into());
            return;
        }
        if let Some(items) = reply.items {
            ui.set_profile_name(reply.profile_name.clone().into());
            ui.set_profile_status(reply.profile_status.into());
            let previous = app.global::<HomeState>().get_selected_id();
            let selected = if reply.selected.is_empty() && ui.get_folder() == reply.folder.as_str()
            {
                previous.as_str()
            } else {
                reply.selected.as_str()
            };
            ui.set_folder(reply.folder.into());
            ITEMS.with_borrow_mut(|current| *current = items.clone());
            crate::catalog::apply(&app, &items, selected);
            crate::state::apply(&app, items, selected);
            if !reply.selected.is_empty() {
                ui.set_create_open(false);
                ui.set_create_name("".into());
                app.global::<HomeState>().set_notice_text("".into());
                app.global::<InstancesState>().set_play_error("".into());
            }
        }
        if !is_background_only && !reply.message.is_empty() {
            ui.set_message(reply.message.into());
        } else if !is_background_only && reply.error.is_empty() {
            ui.set_message("".into());
        }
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
    if is_running(id) {
        send(json!({"op":"return_game"}));
        return;
    }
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
                crate::panels::apply_prep(
                    app,
                    crate::panels::PrepPayload {
                        id: item.id.clone(),
                        title: item.name.clone(),
                        stage: "Starting…".into(),
                        detail: "Starting…".into(),
                        fraction: -1.0,
                        done: false,
                        open: true,
                    },
                );
                send(json!({
                    "op": op,
                    "id": item.id,
                    "name": item.name,
                    "version": item.version,
                    "loader": item.loader,
                    "loader_version": item.loader_version
                }));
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
    ui.set_available_versions(crate::model(
        CURATED_VERSIONS
            .iter()
            .map(|v| slint::SharedString::from(*v))
            .collect(),
    ));
    ui.on_toggle_snapshots(|on| send(json!({"op":"list_versions","snapshots": on})));
    send(json!({"op":"list_versions","snapshots": false}));
    crate::catalog::setup(app);
    let horizon=app.global::<HorizonState>();
    horizon.on_open_instance(|id| request(json!({"op":"manage","id":id.as_str()}),"Opening instance…"));
    let weak=app.as_weak();
    horizon.on_setup_step(move |step| {
        let Some(app)=weak.upgrade() else {return};
        let page=app.global::<HorizonState>();
        let library=app.global::<LibraryState>();
        if step==0 {app.global::<Nav>().invoke_go("skin".into());return;}
        if step==1 || !page.get_tools_done() {
            page.set_notice(if page.get_tools_done() {"Native engine included in this APK.".into()}
                else {"Install the ARM64 developer APK to run Horizon.".into()});
            return;
        }
        let Some(item)=slint::Model::row_data(&page.get_instances(),0) else {
            library.set_create_loader("horizon".into());
            library.set_create_open(true);
            return;
        };
        if step==3 || !item.ready {play(&app,item.id.as_str());}
        else {page.invoke_open_instance(item.id);}
    });
    let weak=app.as_weak();
    horizon.on_check_update(move || if let Some(app)=weak.upgrade(){
        app.global::<HorizonState>().set_notice("Developer builds include their own Horizon version. Update the APK to change it.".into());
    });
    ui.on_skins(|action| request(json!({"op":"skins","action":action.as_str()}), "Opening skins…"));
    let weak = app.as_weak();
    ui.on_skin_browse(move |section, offset| {
        if let Some(app) = weak.upgrade() {
            let ui = app.global::<LibraryState>();
            ui.set_skin_loading(true);
            ui.set_skin_error("".into());
        }
        send(json!({"op":"skin_gallery","section":section.as_str(),"offset":offset}));
    });
    ui.on_skin_pick(|section, id| {
        request(json!({"op":"skin_pick","section":section.as_str(),"id":id.as_str()}), "Loading preview…");
    });
    ui.on_profile_page(|| request(json!({"op":"profile"}), "Opening Minecraft profile…"));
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

pub fn catalog_instances(app:&AppWindow, id:&str) {
    ITEMS.with_borrow(|items| crate::catalog::apply(app,items,id));
}

pub fn catalog_request(_app:&AppWindow, command:Value, seq:u32) {
    let bridge = BRIDGE.with_borrow(Clone::clone);
    std::thread::spawn(move || {
        if !bridge.is_some_and(|b| b.send(command.to_string()).is_ok()) {
            deliver(Response { catalog:Some(crate::catalog::Reply {
                seq, error:"Android catalog bridge unavailable.".to_owned(),
                project:command["project"].as_str().unwrap_or_default().to_owned(),
                ..Default::default()
            }), ..Default::default() });
        }
    });
}

pub fn metrics() -> std::collections::HashMap<String,(u64,u64,i32,i32)> {
    ITEMS.with_borrow(|items| items.iter().map(|i|
        (i.id.clone(),(i.played,i.seconds,i.worlds,i.screenshots))
    ).collect())
}
