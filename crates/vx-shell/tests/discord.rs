//! Port of test_discord.py: the IPC protocol against a fake Discord on a Unix socket, and the presence rules against a
//! fake client.
#![cfg(unix)]
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::os::unix::net::UnixListener;
use std::sync::{Arc, Mutex};
use vx_core::events::EventBus;
use vx_shell::discord_ipc::*;
use vx_shell::presence::*;

const CID: &str = "123456789012345678";

#[derive(Clone, Default)]
struct Opts {
    ready: bool,
    reply_error: bool,
    oversize: bool,
    ping_first: bool,
}

struct FakeDiscord {
    path: String,
    received: Arc<Mutex<Vec<(u32, Value)>>>,
}

fn fake(dir: &std::path::Path, n: usize, o: Opts) -> FakeDiscord {
    let path = dir
        .join(format!("discord-ipc-{n}"))
        .to_string_lossy()
        .into_owned();
    let l = UnixListener::bind(&path).unwrap();
    let received: Arc<Mutex<Vec<(u32, Value)>>> = Arc::default();
    let r2 = received.clone();
    std::thread::spawn(move || {
        let Ok((mut c, _)) = l.accept() else { return };
        loop {
            let mut head = [0u8; 8];
            if c.read_exact(&mut head).is_err() {
                break;
            }
            let (op, len) = (
                u32::from_le_bytes(head[..4].try_into().unwrap()),
                u32::from_le_bytes(head[4..].try_into().unwrap()) as usize,
            );
            let mut body = vec![0u8; len];
            c.read_exact(&mut body).unwrap();
            let data: Value = if body.is_empty() {
                json!({})
            } else {
                serde_json::from_slice(&body).unwrap()
            };
            r2.lock().unwrap().push((op, data.clone()));
            if op == OP_HANDSHAKE {
                c.write_all(&encode(
                    OP_FRAME,
                    &json!({"cmd": "DISPATCH", "evt": if o.ready { "READY" } else { "ERROR" }}),
                ))
                .unwrap();
            } else if data["cmd"] == "SET_ACTIVITY" {
                if o.ping_first {
                    c.write_all(&encode(OP_PING, &json!({"n": 1}))).unwrap()
                }
                if o.oversize {
                    let mut h = OP_FRAME.to_le_bytes().to_vec();
                    h.extend(((MAX_FRAME + 1) as u32).to_le_bytes());
                    c.write_all(&h).unwrap();
                    continue;
                }
                c.write_all(&encode(OP_FRAME, &json!({"cmd": "SET_ACTIVITY", "nonce": data["nonce"], "evt": if o.reply_error { json!("ERROR") } else { Value::Null }}))).unwrap();
            } else if op == OP_CLOSE {
                break;
            }
        }
    });
    FakeDiscord { path, received }
}

fn ready() -> Opts {
    Opts {
        ready: true,
        ..Default::default()
    }
}

#[test]
fn handshake_set_and_clear_activity() {
    let d = tempfile::tempdir().unwrap();
    let f = fake(d.path(), 0, ready());
    let mut ipc = DiscordIpc::new(
        CID,
        Some(vec![format!("{}x", f.path), f.path.clone()]),
        None,
    ); // the first slot does not exist: skipped
    ipc.connect().unwrap();
    assert!(ipc.connected());
    assert!(ipc
        .set_activity(Some(&json!({"details": "Playing Minecraft"})))
        .unwrap());
    assert!(ipc.set_activity(None).unwrap());
    ipc.close();
    std::thread::sleep(std::time::Duration::from_millis(100));
    let r = f.received.lock().unwrap().clone();
    assert_eq!(r[0], (OP_HANDSHAKE, json!({"v": 1, "client_id": CID})));
    assert_eq!(
        (
            r[1].0,
            r[1].1["cmd"].clone(),
            r[1].1["args"].get("activity").is_some()
        ),
        (OP_FRAME, json!("SET_ACTIVITY"), true)
    );
    assert_eq!(
        (r[2].0, r[2].1["args"].get("activity").is_some()),
        (OP_FRAME, false)
    );
}

#[test]
fn error_reply_is_not_fatal_and_pings_are_answered() {
    let d = tempfile::tempdir().unwrap();
    let f = fake(
        d.path(),
        0,
        Opts {
            ready: true,
            reply_error: true,
            ping_first: true,
            ..Default::default()
        },
    );
    let mut ipc = DiscordIpc::new(CID, Some(vec![f.path.clone()]), None);
    ipc.connect().unwrap();
    assert!(!ipc.set_activity(Some(&json!({"details": "x"}))).unwrap());
    assert!(ipc.connected());
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(f
        .received
        .lock()
        .unwrap()
        .iter()
        .any(|(op, _)| *op == OP_PONG));
}

#[test]
fn no_discord_refused_handshake_and_oversize_reply() {
    let d = tempfile::tempdir().unwrap();
    assert!(DiscordIpc::new(
        CID,
        Some(vec![d.path().join("nope").to_string_lossy().into_owned()]),
        None
    )
    .connect()
    .is_err());
    let refused = fake(
        d.path(),
        0,
        Opts {
            ready: false,
            ..Default::default()
        },
    );
    assert!(DiscordIpc::new(CID, Some(vec![refused.path.clone()]), None)
        .connect()
        .is_err());
    let big = fake(
        d.path(),
        1,
        Opts {
            ready: true,
            oversize: true,
            ..Default::default()
        },
    );
    let mut ipc = DiscordIpc::new(CID, Some(vec![big.path.clone()]), None);
    ipc.connect().unwrap();
    assert!(ipc.set_activity(Some(&json!({"details": "x"}))).is_err());
    assert!(!ipc.connected());
}

#[test]
fn candidate_paths_per_platform() {
    let none = |_: &str| None;
    assert_eq!(candidate_paths(true, &none)[0], r"\\?\pipe\discord-ipc-0");
    assert_eq!(candidate_paths(true, &none).len(), 10);
    let env = |k: &str| (k == "XDG_RUNTIME_DIR").then(|| "/run/user/1000".to_string());
    let p = candidate_paths(false, &env);
    assert_eq!(p[0], "/run/user/1000/discord-ipc-0");
    assert!(
        p.iter().any(|x| x.contains("app/com.discordapp.Discord"))
            && p.iter().any(|x| x.contains("snap.discord"))
    );
    assert_eq!(candidate_paths(false, &none)[0], "/tmp/discord-ipc-0");
}

#[test]
fn clean_and_activity_never_leak_more_than_chosen() {
    assert_eq!(clean("  My\x00 \n world\u{202e} ", 128), "My world");
    assert_eq!(clean("a", 128), "");
    assert_eq!(clean(&"x".repeat(500), 128).len(), 128);
    let inst = json!({"name": "Secret base", "mc_version": "1.21.4", "loader": "fabric", "type": "vanilla"});
    let low = build_activity("minimal", Some(&inst), 100.7);
    assert_eq!(low["details"], "Playing Minecraft");
    assert!(low.get("state").is_none() && !low.to_string().contains("Secret"));
    let full = build_activity("full", Some(&inst), 100.7);
    assert_eq!(
        (
            full["details"].clone(),
            full["state"].clone(),
            full["timestamps"].clone()
        ),
        (
            json!("Playing Secret base"),
            json!("Fabric · Minecraft 1.21.4"),
            json!({"start": 100})
        )
    );
    let h = build_activity(
        "full",
        Some(&json!({"name": "H", "mc_version": "26.3", "type": "horizon"})),
        1.0,
    );
    assert_eq!(
        (h["details"].clone(), h["state"].clone()),
        (
            json!("Playing Minecraft"),
            json!("Horizon · Minecraft 26.3")
        )
    );
}

// --- presence against a fake client ---
#[derive(Default)]
struct Shared {
    log: Mutex<Vec<Option<Value>>>,
    fail: std::sync::atomic::AtomicBool,
}
struct FakeIpc(Arc<Shared>);
impl Ipc for FakeIpc {
    fn connect(&mut self) -> Result<(), Unavailable> {
        if self.0.fail.load(std::sync::atomic::Ordering::SeqCst) {
            Err(Unavailable("not running".into()))
        } else {
            Ok(())
        }
    }
    fn set_activity(&mut self, a: Option<&Value>) -> Result<bool, Unavailable> {
        if self.0.fail.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(Unavailable("connection lost".into()));
        }
        self.0.log.lock().unwrap().push(a.cloned());
        Ok(true)
    }
    fn close(&mut self) {}
}

fn presence(cfg: Value, cid: &str) -> (Presence, Arc<Shared>) {
    let sh = Arc::new(Shared::default());
    let s2 = sh.clone();
    let cid = cid.to_string();
    let inst = json!({"name": "Home", "mc_version": "1.21.4", "loader": "", "type": "vanilla"});
    let p = Presence::new(
        EventBus::new(),
        Box::new(move || cfg.clone()),
        Box::new(move || Some(cid.clone())),
        Box::new(move |_| Some(inst.clone())),
        Some(Box::new(move |_| Box::new(FakeIpc(s2.clone())))),
        Some(Box::new(|| 1000.0)),
    );
    (p, sh)
}

fn last(sh: &Shared) -> Value {
    sh.log.lock().unwrap().last().cloned().flatten().unwrap()
}

#[test]
fn every_presence_state_has_the_one_vortexmc_button() {
    let button = json!([{"label": "VortexMC", "url": "https://vortexmc.space"}]);
    for detail in ["minimal", "full"] {
        let (p, sh) = presence(json!({"discord_rpc": true, "discord_detail": detail}), CID);
        for state in ["preparing", "running", "stopped"] {
            p.on_game(&json!({"instance_id": "a", "state": state}));
            p.step();
            assert_eq!(last(&sh)["buttons"], button, "{detail} {state}");
        }
    }
}

#[test]
fn presence_off_by_default_and_without_client_id() {
    let (p, sh) = presence(
        json!({"discord_rpc": false, "discord_detail": "minimal"}),
        CID,
    );
    p.on_game(&json!({"instance_id": "a", "state": "running"}));
    assert!(p.step().is_none() && sh.log.lock().unwrap().is_empty());
    assert_eq!(p.status()["state"], "off");
    let (p, sh) = presence(
        json!({"discord_rpc": true, "discord_detail": "minimal"}),
        "",
    );
    assert_eq!(
        p.status(),
        json!({"configured": false, "enabled": true, "state": "not_configured", "message": ""})
    );
    assert!(p.step().is_none() && sh.log.lock().unwrap().is_empty());
}

#[test]
fn presence_follows_the_game_and_clears_when_it_ends() {
    let (p, sh) = presence(json!({"discord_rpc": true, "discord_detail": "full"}), CID);
    p.on_game(&json!({"instance_id": "a", "state": "preparing"}));
    assert_eq!(p.step(), Some(CHECK));
    assert_eq!(last(&sh)["details"], "In the launcher");
    p.on_game(&json!({"instance_id": "a", "state": "running"}));
    p.step();
    assert_eq!(last(&sh)["details"], "Playing Home");
    assert_eq!(p.status()["state"], "connected");
    p.on_game(&json!({"instance_id": "a", "state": "stopped"}));
    p.step();
    assert_eq!(last(&sh)["details"], "In the launcher");
}

#[test]
fn presence_retries_with_backoff_and_picks_up_discord_opened_later() {
    let (p, sh) = presence(
        json!({"discord_rpc": true, "discord_detail": "minimal"}),
        CID,
    );
    sh.fail.store(true, std::sync::atomic::Ordering::SeqCst);
    p.on_game(&json!({"instance_id": "a", "state": "running"}));
    assert_eq!((p.step(), p.step()), (Some(3.0), Some(5.0)));
    assert_eq!(p.status()["state"], "unavailable");
    sh.fail.store(false, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(p.step(), Some(CHECK));
    assert_eq!(p.status()["state"], "connected");
    sh.fail.store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(p.step(), Some(3.0)); // Discord closed: noticed at the next check
    sh.fail.store(false, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(p.step(), Some(CHECK));
}
