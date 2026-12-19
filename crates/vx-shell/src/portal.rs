//! The file and folder pickers inside Flatpak: `org.freedesktop.portal.FileChooser` over D-Bus. The desktop draws the
//! dialog and hands the sandbox only what was picked.

use crate::dialogs::{parse_type, Kind};
use dbus::arg::{PropMap, RefArg, Variant};
use dbus::blocking::Connection;
use dbus::message::MatchRule;
use dbus::Message;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vx_core::{VxError, VxResult};

const BUS: &str = "org.freedesktop.portal.Desktop";
const OBJECT: &str = "/org/freedesktop/portal/desktop";
const CHOOSER: &str = "org.freedesktop.portal.FileChooser";
const REQUEST: &str = "org.freedesktop.portal.Request";

/// (name, [(0 = glob, pattern)])
type Filters = Vec<(String, Vec<(u32, String)>)>;

fn filters(types: &[&str]) -> Filters {
    types
        .iter()
        .map(|t| {
            let (label, globs) = parse_type(t);
            (label, globs.into_iter().map(|g| (0, g)).collect())
        })
        .collect()
}

/// The player sees one plain sentence; the portal detail (D-Bus errors, exit codes) goes to the log.
fn unavailable(why: impl std::fmt::Display) -> VxError {
    tracing::warn!("file portal: {why}");
    VxError::validation("Choosing a file is not available here.")
}

/// One dialog on `bus`. None when the player closed it.
pub fn choose_on(bus: &Connection, kind: Kind) -> VxResult<Option<PathBuf>> {
    let mut options = PropMap::new();
    let mut put = |key: &str, value: Box<dyn RefArg>| {
        options.insert(key.to_string(), Variant(value));
    };
    let (method, title) = match kind {
        Kind::OpenFile(types) => {
            put("filters", Box::new(filters(types)));
            ("OpenFile", "Choose a file")
        }
        Kind::Folder => {
            put("directory", Box::new(true));
            ("OpenFile", "Choose a folder")
        }
        Kind::Save(name, label) => {
            put("current_name", Box::new(name.to_string()));
            put("filters", Box::new(filters(&[label])));
            ("SaveFile", "Save as")
        }
    };

    // Subscribe before calling, so an answer that comes at once is not missed.
    type Answer = (String, u32, Vec<String>);
    let answers: Arc<Mutex<Vec<Answer>>> = Arc::default();
    let seen = answers.clone();
    let matched = bus
        .add_match(
            MatchRule::new_signal(REQUEST, "Response"),
            move |(code, results): (u32, PropMap), _, msg: &Message| {
                let uris = results
                    .get("uris")
                    .and_then(|v| v.0.as_iter())
                    .into_iter()
                    .flatten()
                    .filter_map(|u| u.as_str().map(String::from))
                    .collect();
                let path = msg.path().map(|p| p.to_string()).unwrap_or_default();
                seen.lock().unwrap().push((path, code, uris));
                true
            },
        )
        .map_err(unavailable)?;

    let (request,): (dbus::Path<'static>,) = bus
        .with_proxy(BUS, OBJECT, Duration::from_secs(25))
        .method_call(CHOOSER, method, ("", title, options))
        .map_err(unavailable)?;
    let request = request.to_string();
    // no deadline: the player may leave the dialog open; a lost bus connection ends the wait with an error
    let (_, code, uris) = loop {
        let mut all = answers.lock().unwrap();
        if let Some(i) = all.iter().position(|a| a.0 == request) {
            break all.swap_remove(i);
        }
        drop(all);
        bus.process(Duration::from_millis(200))
            .map_err(unavailable)?;
    };
    // a signal goes to the first matching callback only: this one must not outlive its dialog
    bus.remove_match(matched).map_err(unavailable)?;
    match code {
        0 => uris
            .first()
            .and_then(|u| url::Url::parse(u).ok())
            .and_then(|u| u.to_file_path().ok())
            .map(Some)
            .ok_or_else(|| unavailable("it answered without a local file")),
        1 => Ok(None),
        other => Err(unavailable(format!("it ended with code {other}"))),
    }
}

pub fn choose(kind: Kind) -> VxResult<Option<PathBuf>> {
    let bus = Connection::new_session().map_err(unavailable)?;
    choose_on(&bus, kind)
}
