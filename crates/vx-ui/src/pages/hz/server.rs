//! pages/horizon/server.js: the Horizon dedicated server card. The server runs on its own, so it survives closing
//! VortexMC. Set up (world, port, offline mode, the EULA), start and stop, the log (polled every 4 s while it runs) and
//! a console command line.

use super::{bo, fail, st, tr, tw};
use crate::pages::port::{confirm, Api, Ask, Block, Button, ButtonKind, Tasks, Ui};
use crate::pages::snap::{card, ActSpec, RowSpec, Snap};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const POLL_MS: u64 = 4000;
pub const DEFAULT_PORT: i64 = 25565;

/// The setup form's values (`setupForm`): the EULA is never ticked for the player.
#[derive(Debug, Clone, PartialEq)]
pub struct Setup {
    pub eula: bool,
    pub offline: bool,
    pub world: String,
    pub port: i64,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            eula: false,
            offline: false,
            world: "world".into(),
            port: DEFAULT_PORT,
        }
    }
}

/// `numberStepper` min 1, max 65535.
pub fn clamp_port(v: i64) -> i64 {
    v.clamp(1, 65535)
}

/// Our server task names end with "Horizon server": a finished one redraws the card.
pub fn finished_server_tasks(tasks: &BTreeMap<String, Value>) -> usize {
    tasks
        .values()
        .filter(|t| {
            st(t, "name").ends_with("Horizon server") && t["finished"].as_f64().unwrap_or(0.0) > 0.0
        })
        .count()
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Server {
    /// `horizon_status().step == "ready"`.
    pub ready: bool,
    pub status: Option<Value>,
    pub logs: Vec<String>,
    pub setup: Setup,
    /// `<data>/horizon/server` (the backend's `HorizonServer.folder`), read once from `get_paths`.
    pub folder: Option<std::path::PathBuf>,
}

/// `key = "value"` or `key = 25565` anywhere in a server.toml; None when absent. Tolerant on purpose: the file is upstream's.
fn toml_val(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == key).then(|| v.trim().trim_matches('"').to_string())
    })
}

impl Server {
    pub fn new(ready: bool) -> Self {
        Self {
            ready,
            ..Self::default()
        }
    }

    /// `draw()`: nothing when the runtime is not ready or the server is not available here.
    pub fn draw(&mut self, api: &dyn Api, ui: &dyn Ui) {
        if !self.ready {
            return;
        }
        if self.folder.is_none() {
            self.folder = api.call("get_paths", vec![]).ok().and_then(|p| {
                p["data"]
                    .as_str()
                    .map(|d| std::path::Path::new(d).join("horizon").join("server"))
            });
        }
        match api.call("horizon_server_status", vec![]) {
            Ok(s) => self.status = Some(s),
            Err(e) => {
                fail(ui, &e);
                return;
            }
        }
        if self.running() {
            self.poll_logs(api);
        }
    }

    pub fn available(&self) -> bool {
        self.status.as_ref().is_some_and(|s| bo(s, "available"))
    }
    pub fn configured(&self) -> bool {
        self.status.as_ref().is_some_and(|s| bo(s, "configured"))
    }
    pub fn running(&self) -> bool {
        self.status
            .as_ref()
            .is_some_and(|s| st(s, "phase") == "running")
    }

    /// `pollLogs()`: a failed poll is ignored, the next one retries.
    pub fn poll_logs(&mut self, api: &dyn Api) {
        if let Ok(v) = api.call("horizon_server_logs", vec![]) {
            self.logs = v
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|l| l.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
        }
    }

    /// Stop (when running), then Start again; each is a task, so wait for it. A failure is a toast.
    pub fn restart(&self, api: &dyn Api, ui: &dyn Ui, tasks: &dyn Tasks) {
        for call in ["horizon_server_stop", "horizon_server_start"] {
            let id = match api.call(call, vec![]) {
                Ok(v) => v.as_str().unwrap_or_default().to_string(),
                Err(e) => return fail(ui, &e),
            };
            let end = tasks.wait(&id);
            if end.state == "error" {
                ui.toast(
                    crate::pages::port::ToastKind::Error,
                    &end.error
                        .unwrap_or_else(|| tr("horizon_server.restart_failed")),
                );
                return;
            }
        }
    }

    /// Delete the dedicated server: confirm, stop it if it runs, remove its folder (world, settings, logs).
    /// The backend has no delete call (nor does the webview), so this is the filesystem removal of `HorizonServer.folder`.
    /// true: removed, the page reloads.
    pub fn delete(&mut self, api: &dyn Api, ui: &dyn Ui, tasks: &dyn Tasks) -> bool {
        let Some(folder) = self.folder.clone() else {
            return false;
        };
        // never remove anything but the server folder itself
        if folder.file_name().is_none_or(|n| n != "server")
            || folder
                .parent()
                .and_then(|p| p.file_name())
                .is_none_or(|n| n != "horizon")
        {
            return false;
        }
        let body = tw(
            "horizon_server.delete_body",
            &[("folder", &folder.to_string_lossy())],
        );
        if !confirm(
            ui,
            &tr("horizon_server.delete_title"),
            &body,
            &tr("horizon_server.delete_confirm"),
            true,
        ) {
            return false;
        }
        if self.running() {
            match api.call("horizon_server_stop", vec![]) {
                Ok(v) => {
                    tasks.wait(v.as_str().unwrap_or_default());
                }
                Err(e) => {
                    fail(ui, &e);
                    return false;
                }
            }
        }
        match std::fs::remove_dir_all(&folder) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                ui.toast(
                    crate::pages::port::ToastKind::Error,
                    &format!("{}: {e}", folder.display()),
                );
                return false;
            }
        }
        ui.toast(
            crate::pages::port::ToastKind::Success,
            &tr("horizon_server.deleted"),
        );
        self.status = None;
        self.logs.clear();
        true
    }

    /// The setup button.
    pub fn set_up(&mut self, api: &dyn Api, ui: &dyn Ui) {
        let s = &self.setup;
        let args =
            json!({"eula": s.eula, "world": s.world.trim(), "port": s.port, "offline": s.offline});
        match api.call("horizon_server_setup", vec![args]) {
            Ok(_) => self.draw(api, ui),
            Err(e) => fail(ui, &e),
        }
    }

    /// Start or Stop: the call, then the card is drawn again by the task that finishes.
    pub fn run(&self, api: &dyn Api, ui: &dyn Ui, call: &str) {
        if let Err(e) = api.call(call, vec![]) {
            fail(ui, &e);
        }
    }

    /// Enter in the command box: a blank line is ignored; success clears the box (returns true) and polls the log.
    pub fn command(&mut self, api: &dyn Api, ui: &dyn Ui, text: &str) -> bool {
        if text.trim().is_empty() {
            return false;
        }
        match api.call("horizon_server_command", vec![json!(text)]) {
            Ok(_) => {
                self.poll_logs(api);
                true
            }
            Err(e) => {
                fail(ui, &e);
                false
            }
        }
    }

    /// The setup form as a dialog (`setupForm`): its answer fills `setup`. false: cancelled.
    pub fn ask_setup(&mut self, ui: &dyn Ui) -> bool {
        let r = ui.ask(Ask {
            title: tr("horizon_server.dedicated_server"),
            blocks: vec![
                Block::Input {
                    id: "world",
                    label: tr("common.world"),
                    initial: self.setup.world.clone(),
                },
                Block::Input {
                    id: "port",
                    label: tr("horizon_server.port"),
                    initial: self.setup.port.to_string(),
                },
                Block::Check {
                    id: "offline",
                    label: tr("horizon_server.offline_mode"),
                    hint: tr("horizon_server.lets_players_join_without_microsoft_sign"),
                    required: false,
                },
                Block::Check {
                    id: "eula",
                    label: tr("horizon_server.i_agree_to_the_minecraft_eula"),
                    hint: tr("horizon_server.i_agree_to_the_minecraft_eula_2"),
                    required: false,
                },
            ],
            buttons: vec![Button::new(
                "confirm",
                tr("horizon_server.set_up_server"),
                ButtonKind::Primary,
            )],
            has_confirm: true,
        });
        if !r.pressed("confirm") {
            return false;
        }
        if let Some(w) = r.input("world") {
            self.setup.world = w.to_string();
        }
        if let Some(p) = r.input("port").and_then(|p| p.trim().parse::<i64>().ok()) {
            self.setup.port = clamp_port(p);
        }
        self.setup.offline = r.ticked("offline");
        self.setup.eula = r.ticked("eula");
        true
    }

    /// "World: x · Port: n" from server.toml, then the folder; empty parts are left out.
    fn info(&self) -> String {
        let Some(f) = &self.folder else {
            return String::new();
        };
        let toml = std::fs::read_to_string(f.join("server.toml")).unwrap_or_default();
        let mut parts = vec![];
        if let Some(w) = toml_val(&toml, "world") {
            parts.push(tw("horizon_server.info_world", &[("world", &w)]));
        }
        if let Some(p) = toml_val(&toml, "port") {
            parts.push(tw("horizon_server.info_port", &[("port", &p)]));
        }
        parts.push(f.to_string_lossy().into_owned());
        parts.join(" · ")
    }

    /// The Server tab's rows and buttons.
    pub fn fill(&self, sn: &mut Snap) {
        if !self.ready {
            let mut r = RowSpec::row("server-first", &tr("horizon_server.dedicated_server"));
            r.sub = tr("horizon_server.prepare_horizon_s_resources_first");
            sn.rows.extend(card(vec![r]));
            return;
        }
        if !self.available() {
            return;
        }
        if !self.configured() {
            let mut r = RowSpec::row("server-setup", &tr("horizon_server.set_up_server"));
            r.sub = tr("horizon_server.minecraft_eula");
            r.acts = vec![ActSpec::new(
                "setup",
                &tr("horizon_server.set_up_server"),
                "primary",
            )];
            sn.rows.extend(card(vec![r]));
            return;
        }
        let up = self.running();
        let status = self.status.clone().unwrap_or(Value::Null);
        let phase = st(&status, "phase").to_string();
        let label = if up {
            match status["tps"].as_f64() {
                Some(tps) => tw("horizon.running_tps", &[("tps", &super::fmt_tps(tps))]),
                None => tr("common.running"),
            }
        } else {
            phase
        };
        let mut head = RowSpec::row("server-state", &label);
        head.badges = vec![(if up { "ok".into() } else { String::new() }, label.clone())];
        head.acts = vec![if up {
            ActSpec::new("stop", &tr("common.stop"), "secondary").icon("square")
        } else {
            ActSpec::new("start", &tr("horizon_server.start"), "primary").icon("play")
        }];
        if up {
            let restart = ActSpec::new("restart", &tr("horizon_server.restart"), "secondary");
            // the VortexMC card has one circling arrow: Refresh (Restart is named)
            head.acts.push(if crate::u6host::unified() {
                restart
            } else {
                restart.icon("refresh-cw")
            });
        }
        head.acts.push(
            ActSpec::new("refresh", "", "ghost")
                .icon("refresh-cw")
                .a11y(&tr("horizon_server.refresh")),
        );
        head.acts.push(
            ActSpec::new(
                "delete-server",
                &tr("horizon_server.delete_title"),
                "danger-quiet",
            )
            .icon("trash-2"),
        );
        head.title = tr("horizon_server.dedicated_server");
        head.sub = self.info();
        let mut rows = vec![head];
        if !self.logs.is_empty() {
            let skip = self.logs.len().saturating_sub(super::prepare::LOG_KEEP);
            rows.push(RowSpec::log(&self.logs[skip..]));
        }
        sn.rows.extend(card(rows));
        sn.field = Some((
            tr("horizon_server.console_command"),
            tr("horizon_server.console_command_for_example_list"),
        ));
        // Enter in the box sends the command (the field commits); no button
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::port::testkit::*;

    #[test]
    fn nothing_shows_until_the_runtime_is_ready() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        let ui = FakeUi::default();
        let mut s = Server::new(false);
        s.draw(&api, &ui);
        assert!(
            api.names().is_empty(),
            "no status call before the runtime is ready"
        );
        let mut sn = Snap::default();
        s.fill(&mut sn);
        assert_eq!(sn.rows[0].title, "Dedicated server");
        assert_eq!(sn.rows[0].sub, "Prepare Horizon's resources first.");
    }

    #[test]
    fn an_unconfigured_server_offers_setup_and_sends_the_form_as_written() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("get_paths", json!({"data": "/nonexistent"}));
        api.ok(
            "horizon_server_status",
            json!({"available": true, "configured": false, "phase": "stopped"}),
        );
        api.ok("horizon_server_setup", json!(true));
        let ui = FakeUi::default();
        let mut s = Server::new(true);
        s.draw(&api, &ui);
        let mut sn = Snap::default();
        s.fill(&mut sn);
        assert_eq!(sn.rows[0].acts[0].id, "setup");
        // the person fills the dialog: world with spaces, a big port, offline on, the EULA ticked
        ui.answers
            .lock()
            .unwrap()
            .push_back(crate::pages::port::Reply {
                button: Some("confirm".into()),
                inputs: vec![
                    ("world".into(), "  My World ".into()),
                    ("port".into(), "99999".into()),
                ],
                checks: vec!["eula".into(), "offline".into()],
                ..Default::default()
            });
        assert!(s.ask_setup(&ui));
        let asked = ui.asked.lock().unwrap()[0].clone();
        assert!(
            matches!(
                &asked.blocks[3],
                Block::Check {
                    id: "eula",
                    required: false,
                    ..
                }
            ),
            "the EULA is never pre-ticked"
        );
        s.set_up(&api, &ui);
        assert_eq!(
            api.calls("horizon_server_setup"),
            vec![vec![
                json!({"eula": true, "world": "My World", "port": 65535, "offline": true})
            ]]
        );
        assert_eq!(
            api.calls("horizon_server_status").len(),
            2,
            "the card is drawn again"
        );
    }

    #[test]
    fn cancelling_setup_changes_nothing_and_a_refused_setup_is_a_toast() {
        crate::i18n::set_locale("en");
        let ui = FakeUi::default();
        let mut s = Server::new(true);
        assert!(!s.ask_setup(&ui));
        assert_eq!(s.setup, Setup::default());
        let api = FakeApi::new();
        api.set(
            "horizon_server_setup",
            Err(err("eula", "Agree to the EULA first")),
        );
        s.set_up(&api, &ui);
        assert_eq!(ui.toast_texts(), ["Agree to the EULA first"]);
    }

    #[test]
    fn a_running_server_shows_tps_polls_logs_and_takes_commands() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("get_paths", json!({"data": "/nonexistent"}));
        api.ok(
            "horizon_server_status",
            json!({"available": true, "configured": true, "phase": "running", "tps": 19.9}),
        );
        api.ok(
            "horizon_server_logs",
            json!(["[Server] Done", "[Server] 1 player"]),
        );
        api.ok("horizon_server_command", json!(true));
        api.ok("horizon_server_stop", json!(true));
        let ui = FakeUi::default();
        let mut s = Server::new(true);
        s.draw(&api, &ui);
        assert!(s.running());
        let mut sn = Snap::default();
        s.fill(&mut sn);
        assert_eq!(
            sn.rows[0].badges[0],
            ("ok".to_string(), "Running · 19.9 TPS".to_string())
        );
        assert_eq!(sn.rows[0].acts[0].id, "stop");
        assert_eq!(sn.rows[1].kind, "log");
        assert_eq!(sn.rows[1].mono, "[Server] Done\n[Server] 1 player");
        assert!(sn.field.is_some());
        assert!(!s.command(&api, &ui, "   "), "a blank line is ignored");
        assert!(api.calls("horizon_server_command").is_empty());
        assert!(s.command(&api, &ui, "list"));
        assert_eq!(
            api.calls("horizon_server_command"),
            vec![vec![json!("list")]]
        );
        s.run(&api, &ui, "horizon_server_stop");
        assert_eq!(api.names().last().unwrap(), "horizon_server_stop");
        api.set("horizon_server_command", Err(err("x", "not running")));
        assert!(!s.command(&api, &ui, "list"));
        assert_eq!(ui.toast_texts().last().unwrap(), "not running");
    }

    #[test]
    fn a_stopped_server_offers_start_and_its_phase_in_words() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("get_paths", json!({"data": "/nonexistent"}));
        api.ok(
            "horizon_server_status",
            json!({"available": true, "configured": true, "phase": "stopped"}),
        );
        api.set("horizon_server_logs", Err(err("x", "unused")));
        let mut s = Server::new(true);
        s.draw(&api, &FakeUi::default());
        let mut sn = Snap::default();
        s.fill(&mut sn);
        assert_eq!(sn.rows[0].badges[0].1, "stopped");
        assert_eq!(sn.rows[0].acts[0].id, "start");
        assert!(
            api.calls("horizon_server_logs").is_empty(),
            "a stopped server is not polled"
        );
        let tasks: BTreeMap<String, Value> = [(
            "1".to_string(),
            json!({"name": "Starting Horizon server", "finished": 2.0}),
        )]
        .into();
        assert_eq!(finished_server_tasks(&tasks), 1);
        assert_eq!(clamp_port(0), 1);
    }

    #[test]
    fn delete_confirms_stops_a_running_server_and_removes_only_the_server_folder() {
        crate::i18n::set_locale("en");
        let tmp = std::env::temp_dir().join(format!("vx-hz-del-{}", std::process::id()));
        let folder = tmp.join("horizon").join("server");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("server.toml"),
            "world = \"My World\"\nport = 25570\n",
        )
        .unwrap();
        let api = FakeApi::new();
        api.ok("get_paths", json!({"data": tmp.to_string_lossy()}));
        api.ok(
            "horizon_server_status",
            json!({"available": true, "configured": true, "phase": "running"}),
        );
        api.ok("horizon_server_logs", json!([]));
        api.ok("horizon_server_stop", json!("t1"));
        let ui = FakeUi::default();
        let tasks = FakeTasks::done();
        let mut s = Server::new(true);
        s.draw(&api, &ui);
        let mut sn = Snap::default();
        s.fill(&mut sn);
        assert!(
            sn.rows[0].sub.starts_with("World My World · Port 25570 · "),
            "{}",
            sn.rows[0].sub
        );
        assert!(sn.rows[0].acts.iter().any(|a| a.id == "restart"));
        assert!(sn.rows[0].acts.iter().any(|a| a.id == "delete-server"));
        // cancelled: nothing happens
        assert!(!s.delete(&api, &ui, &tasks));
        assert!(folder.is_dir() && api.calls("horizon_server_stop").is_empty());
        ui.answers
            .lock()
            .unwrap()
            .push_back(crate::pages::port::Reply {
                button: Some("confirm".into()),
                ..Default::default()
            });
        assert!(s.delete(&api, &ui, &tasks));
        assert_eq!(api.calls("horizon_server_stop").len(), 1);
        assert!(!folder.exists() && tmp.join("horizon").is_dir());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
