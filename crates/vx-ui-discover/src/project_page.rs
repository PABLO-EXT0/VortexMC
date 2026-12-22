//! The "Project page" link: opens the project in the browser, from the result the page is showing.
use crate::controller::with;
use slint::ComponentHandle;
use vx_ui_slint::{AppWindow, DiscoverState};

/// Opens the project's page in the browser. Modrinth has a page per project id; CurseForge is searched by name,
/// since its page address needs a slug the result does not carry.
pub fn open(ui: &AppWindow, id: &str) {
    let Some((source, title)) = with(|c| {
        c.vm.results
            .items
            .iter()
            .find(|i| i.id == id)
            .map(|i| (i.source.clone(), i.title.clone()))
    }) else {
        return;
    };
    let url = match source.as_str() {
        "modrinth" => format!("https://modrinth.com/project/{}", percent_encode(id)),
        "curseforge" => format!(
            "https://www.curseforge.com/minecraft/search?search={}",
            percent_encode(&title)
        ),
        _ => return,
    };
    if let Err(e) = vx_core::osutil::open_url(&url) {
        let state = ui.global::<DiscoverState>();
        // The banner has no project of its own: the sentinel matches no card, so no Install button reads Try again.
        state.set_install_error_id("project-page".into());
        state.set_install_error_message(format!("Couldn't open the project page: {e}").into());
    }
}

/// Percent-encodes everything but the unreserved characters, so a name can sit in a URL.
fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
