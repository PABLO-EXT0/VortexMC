//! presence.py: Discord Rich Presence: shows what you are playing, only when you turned it on. Off by default. It talks
//! to the Discord app on this machine (discord_ipc), never to the internet, and announces VortexMC itself ("In the
//! launcher") while it is open, and the game once one runs. "Minimal" shows just that you are playing Minecraft; "Full"
//! adds the instance name and version. Never sent: account name, server addresses, paths.

use crate::discord_ipc::{DiscordIpc, Unavailable};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use vx_core::events::{EventBus, Subscription};

pub const ASSET: &str = "vortexmc";
/// seconds before the first retry while Discord is not running (a local socket: cheap to try)
pub const RETRY_FIRST: f64 = 3.0;
/// the retry wait doubles after each failed attempt, up to this many seconds
pub const RETRY_MAX: f64 = 300.0;
/// seconds between liveness checks while connected, so a closed or restarted Discord is noticed
pub const CHECK: f64 = 15.0;

/// Seconds to wait before attempt `failures + 1`, after `failures` failed attempts in a row.
pub fn retry_delay(failures: usize) -> f64 {
    // The exponent is capped so it cannot overflow; the cap is reached long before it matters.
    (RETRY_FIRST * 2f64.powi(failures.saturating_sub(1).min(16) as i32)).min(RETRY_MAX)
}
static CLIENT_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{17,20}$").unwrap());

/// Printable, single-line text of at most `limit` characters; "" when too short to show (Discord wants 2+).
pub fn clean(text: &str, limit: usize) -> String {
    let printable: String = text
        .chars()
        .filter(|c| !c.is_control() || c.is_whitespace())
        .filter(|c| !matches!(*c as u32, 0x200e | 0x200f | 0x202a..=0x202e | 0x2066..=0x2069))
        .collect();
    let out = printable.split_whitespace().collect::<Vec<_>>().join(" ");
    if out.chars().count() >= 2 {
        out.chars().take(limit).collect()
    } else {
        String::new()
    }
}

fn loader_name(l: &str) -> &'static str {
    match l {
        "fabric" => "Fabric",
        "quilt" => "Quilt",
        "forge" => "Forge",
        "neoforge" => "NeoForge",
        _ => "",
    }
}

pub fn build_activity(detail: &str, instance: Option<&Value>, since: f64) -> Value {
    let mut a = json!({"timestamps": {"start": since as i64}, "assets": {"large_image": ASSET, "large_text": "VortexMC"}});
    match (detail, instance) {
        ("full", Some(i)) => {
            let name = clean(i["name"].as_str().unwrap_or(""), 128);
            let mc = clean(i["mc_version"].as_str().unwrap_or(""), 32);
            let where_ = if i["type"] == "horizon" {
                format!("Horizon · Minecraft {mc}")
            } else {
                let l = loader_name(i["loader"].as_str().unwrap_or(""));
                format!(
                    "{}Minecraft {mc}",
                    if l.is_empty() {
                        String::new()
                    } else {
                        format!("{l} · ")
                    }
                )
            };
            let details = clean(
                &if name.is_empty() {
                    "Playing Minecraft".to_string()
                } else {
                    format!("Playing {name}")
                },
                128,
            );
            if !details.is_empty() {
                a["details"] = json!(details)
            }
            let state = clean(&where_, 128);
            if !state.is_empty() {
                a["state"] = json!(state)
            }
        }
        _ => a["details"] = json!("Playing Minecraft"),
    }
    a
}

type Settings = Box<dyn Fn() -> Value + Send + Sync>;
type ClientId = Box<dyn Fn() -> Option<String> + Send + Sync>;
type Describe = Box<dyn Fn(&str) -> Option<Value> + Send + Sync>;
pub type Factory = Box<dyn Fn(&str) -> DiscordIpcLike + Send + Sync>;

/// What `Presence` needs from a connection (the real `DiscordIpc`, or a fake in tests).
pub trait Ipc: Send {
    fn connect(&mut self) -> Result<(), Unavailable>;
    fn set_activity(&mut self, a: Option<&Value>) -> Result<bool, Unavailable>;
    fn close(&mut self);
}
pub type DiscordIpcLike = Box<dyn Ipc>;

impl Ipc for DiscordIpc {
    fn connect(&mut self) -> Result<(), Unavailable> {
        DiscordIpc::connect(self)
    }
    fn set_activity(&mut self, a: Option<&Value>) -> Result<bool, Unavailable> {
        DiscordIpc::set_activity(self, a)
    }
    fn close(&mut self) {
        DiscordIpc::close(self)
    }
}

struct Inner {
    bus: EventBus,
    settings: Settings,
    client_id: ClientId,
    describe: Describe,
    factory: Factory,
    clock: Box<dyn Fn() -> f64 + Send + Sync>,
    opened: f64,
    playing: Mutex<HashMap<String, f64>>,
    ipc: Mutex<Option<DiscordIpcLike>>,
    failures: Mutex<usize>,
    state: Mutex<(String, String)>,
    wake: (Mutex<bool>, std::sync::Condvar),
    stop: std::sync::atomic::AtomicBool,
}

pub struct Presence {
    inner: Arc<Inner>,
    sub: Mutex<Option<Subscription>>,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl Presence {
    pub fn new(
        bus: EventBus,
        settings: Settings,
        client_id: ClientId,
        describe: Describe,
        factory: Option<Factory>,
        clock: Option<Box<dyn Fn() -> f64 + Send + Sync>>,
    ) -> Self {
        let clock = clock.unwrap_or_else(|| Box::new(vx_core::now));
        let factory =
            factory.unwrap_or_else(|| Box::new(|cid| Box::new(DiscordIpc::new(cid, None, None))));
        let opened = clock();
        Self {
            inner: Arc::new(Inner {
                bus,
                settings,
                client_id,
                describe,
                factory,
                clock,
                opened,
                playing: Mutex::default(),
                ipc: Mutex::new(None),
                failures: Mutex::new(0),
                state: Mutex::new(("off".into(), String::new())),
                wake: (Mutex::new(false), Default::default()),
                stop: Default::default(),
            }),
            sub: Mutex::new(None),
            thread: Mutex::new(None),
        }
    }

    pub fn start(&self) {
        let me = self.inner.clone();
        *self.sub.lock().unwrap() = Some(
            self.inner
                .bus
                .subscribe(move |_, d| me.on_game(d), Some("game")),
        );
        let me = self.inner.clone();
        *self.thread.lock().unwrap() = std::thread::Builder::new()
            .name("discord-presence".into())
            .spawn(move || me.run())
            .ok();
    }

    pub fn stop(&self) {
        if let Some(s) = self.sub.lock().unwrap().take() {
            s.unsubscribe()
        }
        self.inner
            .stop
            .store(true, std::sync::atomic::Ordering::SeqCst);
        self.inner.poke_wake();
        if let Some(t) = self.thread.lock().unwrap().take() {
            let _ = t.join();
        }
        self.inner.drop_ipc(true);
    }

    /// Settings changed: look again now.
    pub fn poke(&self) {
        *self.inner.failures.lock().unwrap() = 0;
        self.inner.poke_wake();
    }

    pub fn status(&self) -> Value {
        self.inner.status()
    }

    /// For tests: one pass of the worker. Returns the seconds to wait, or None.
    pub fn step(&self) -> Option<f64> {
        self.inner.step()
    }

    pub fn on_game(&self, data: &Value) {
        self.inner.on_game(data)
    }
}

impl Inner {
    fn poke_wake(&self) {
        *self.wake.0.lock().unwrap() = true;
        self.wake.1.notify_all();
    }

    fn status(&self) -> Value {
        let cfg = (self.settings)();
        let valid = CLIENT_ID.is_match(&(self.client_id)().unwrap_or_default());
        let (st, msg) = self.state.lock().unwrap().clone();
        let enabled = vx_core::bridge::truthy(&cfg["discord_rpc"]);
        let state = if !valid {
            "not_configured".to_string()
        } else if enabled {
            st
        } else {
            "off".into()
        };
        json!({"configured": valid, "enabled": enabled, "state": state, "message": msg})
    }

    fn on_game(&self, data: &Value) {
        let Some(iid) = data["instance_id"].as_str() else {
            return;
        };
        {
            let mut p = self.playing.lock().unwrap();
            if data["state"] == "running" {
                p.entry(iid.into()).or_insert_with(|| (self.clock)());
            } else {
                p.remove(iid);
            }
        }
        self.poke_wake();
    }

    fn wanted(&self, detail: &str) -> Value {
        let (iid, since) = {
            let p = self.playing.lock().unwrap();
            match p.iter().max_by(|a, b| a.1.total_cmp(b.1)) {
                None => {
                    return json!({"timestamps": {"start": self.opened as i64}, "assets": {"large_image": ASSET, "large_text": "VortexMC"}, "details": "In the launcher"})
                }
                Some((i, s)) => (i.clone(), *s),
            }
        };
        let instance = (self.describe)(&iid); // an instance that vanished must not break presence
        build_activity(detail, instance.as_ref(), since)
    }

    fn set_state(&self, state: &str, message: &str) {
        let changed = {
            let mut s = self.state.lock().unwrap();
            let new = (state.to_string(), message.to_string());
            if *s != new {
                *s = new;
                true
            } else {
                false
            }
        };
        if changed {
            self.bus.emit("presence", self.status())
        }
    }

    fn drop_ipc(&self, clear: bool) {
        let ipc = self.ipc.lock().unwrap().take();
        if let Some(mut i) = ipc {
            if clear {
                let _ = i.set_activity(None);
            }
            i.close();
        }
    }

    fn run(&self) {
        while !self.stop.load(std::sync::atomic::Ordering::SeqCst) {
            let delay = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.step()))
                .unwrap_or_else(|_| {
                    tracing::error!("Discord presence failed");
                    self.drop_ipc(false);
                    Some(60.0)
                });
            let (m, cv) = &self.wake;
            let mut g = m.lock().unwrap();
            if !*g {
                g = match delay {
                    Some(d) => {
                        cv.wait_timeout(g, std::time::Duration::from_secs_f64(d))
                            .unwrap()
                            .0
                    }
                    None => cv.wait(g).unwrap(),
                };
            }
            *g = false;
        }
    }

    fn step(&self) -> Option<f64> {
        let cfg = (self.settings)();
        let cid = (self.client_id)().unwrap_or_default();
        if !vx_core::bridge::truthy(&cfg["discord_rpc"]) || !CLIENT_ID.is_match(&cid) {
            self.drop_ipc(true);
            self.set_state("off", "");
            return None;
        }
        let mut want = self.wanted(cfg["discord_detail"].as_str().unwrap_or("minimal"));
        // the one button, on every state
        want["buttons"] = json!([{"label": "VortexMC", "url": "https://vortexmc.space"}]);
        let r = (|| -> Result<(), Unavailable> {
            let mut g = self.ipc.lock().unwrap();
            if g.is_none() {
                let mut i = (self.factory)(&cid);
                i.connect()?;
                *g = Some(i);
            }
            g.as_mut().unwrap().set_activity(Some(&want))?; // also re-sent every CHECK seconds: it fails fast when Discord went away
            Ok(())
        })();
        if let Err(e) = r {
            self.drop_ipc(false);
            let mut f = self.failures.lock().unwrap();
            *f += 1;
            // Doubling wait, capped: 3, 6, 12, ... 300 seconds. The exponent is capped so it cannot overflow.
            let delay = retry_delay(*f);
            drop(f);
            // Log the first failure of a run only; later retries go to debug until a connection succeeds.
            let first = self.state.lock().unwrap().0 != "unavailable";
            self.set_state(
                "unavailable",
                "Discord is not running, or is not reachable. Trying again.",
            );
            if first {
                tracing::info!("Discord presence unavailable: {}", e.0);
            } else {
                tracing::debug!("Discord presence still unavailable: {}", e.0);
            }
            return Some(delay);
        }
        *self.failures.lock().unwrap() = 0;
        self.set_state("connected", "");
        Some(CHECK)
    }
}

#[cfg(test)]
mod retry_tests {
    use super::*;

    #[test]
    fn retry_delay_doubles_then_caps_at_five_minutes() {
        assert_eq!(retry_delay(1), 3.0);
        assert_eq!(retry_delay(2), 6.0);
        assert_eq!(retry_delay(3), 12.0);
        assert_eq!(retry_delay(7), 192.0);
        assert_eq!(retry_delay(8), RETRY_MAX);
        assert_eq!(retry_delay(usize::MAX), RETRY_MAX);
    }
}
