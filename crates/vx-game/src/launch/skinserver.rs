//! offline_skin_server.py: a tiny local Yggdrasil server so an offline player shows the launcher's skin in a vanilla or
//! loader game. authlib-injector points the game at it; the game asks for the profile of the player's offline UUID and
//! gets a `textures` property that links to the skin PNG served here. Bound to 127.0.0.1 only; nothing but the profiles
//! registered for the running games can be read.

use base64::Engine;
use serde_json::json;
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct State {
    /// uuid -> (skin token, arms, name, cape token); a token may be ""
    profiles: HashMap<String, (String, String, String, String)>,
    /// token -> picture path
    files: HashMap<String, PathBuf>,
}

#[derive(Default)]
pub struct OfflineSkinServer {
    started: Mutex<Option<(u16, Arc<Mutex<State>>)>>,
}

/// Python's `json.dumps` (the bytes are compared with Python's server in the tests)
fn py(v: &serde_json::Value) -> String {
    vx_core::pyjson::dumps(v, vx_core::pyjson::Style::Default)
}

fn send(s: &mut TcpStream, code: u16, body: &[u8], kind: &str) {
    let reason = match code {
        200 => "OK",
        204 => "No Content",
        _ => "Not Found",
    };
    let _ = write!(
        s,
        "HTTP/1.0 {code} {reason}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    let _ = s.write_all(body);
}

fn handle(mut s: TcpStream, st: &Mutex<State>) {
    respond(&mut s, st);
    // Closing with unread bytes (a POST body) resets the connection and the game loses the answer: say we are done,
    // then take what the client still sends. Python's server shuts the sending side down the same way.
    let _ = s.shutdown(std::net::Shutdown::Write);
    let _ = std::io::copy(&mut (&s).take(1 << 20), &mut std::io::sink());
}

fn respond(s: &mut TcpStream, st: &Mutex<State>) {
    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let mut r = BufReader::new(s.try_clone().unwrap());
    let mut first = String::new();
    if r.read_line(&mut first).is_err() {
        return;
    }
    let mut host = String::new();
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
            break;
        }
        if line.to_lowercase().starts_with("host:") {
            host = line[5..].trim().to_string()
        }
    }
    let mut parts = first.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if method != "GET" {
        return send(s, 501, b"", "text/plain");
    }
    let path = target.split('?').next().unwrap_or("").trim_end_matches('/');
    let base = format!(
        "http://{}",
        if host.is_empty() { "127.0.0.1" } else { &host }
    );
    if path.is_empty() {
        let meta = json!({"meta": {"serverName": "VortexMC", "implementationName": "vortexmc-offline-skin"}, "skinDomains": ["127.0.0.1", "localhost"]});
        return send(s, 200, py(&meta).as_bytes(), "application/json");
    }
    if let Some(rest) = path.strip_prefix("/sessionserver/session/minecraft/profile/") {
        let uuid = rest
            .rsplit('/')
            .next()
            .unwrap_or("")
            .replace('-', "")
            .to_lowercase();
        let found = st.lock().unwrap().profiles.get(&uuid).cloned();
        let Some((skin, model, name, cape)) = found else {
            return send(s, 204, b"", "application/json");
        };
        let mut textures = serde_json::Map::new();
        if !skin.is_empty() {
            let mut t = json!({"url": format!("{base}/tex/{skin}.png")});
            if model == "slim" {
                t["metadata"] = json!({"model": "slim"})
            }
            textures.insert("SKIN".into(), t);
        }
        if !cape.is_empty() {
            textures.insert(
                "CAPE".into(),
                json!({"url": format!("{base}/tex/{cape}.png")}),
            );
        }
        let value =
            json!({"timestamp": 0, "profileId": uuid, "profileName": name, "textures": textures});
        let body = json!({"id": uuid, "name": name, "properties": [{"name": "textures", "value": base64::engine::general_purpose::STANDARD.encode(py(&value))}]});
        return send(s, 200, py(&body).as_bytes(), "application/json");
    }
    if let Some(tok) = path
        .strip_prefix("/tex/")
        .and_then(|p| p.strip_suffix(".png"))
    {
        let file = st.lock().unwrap().files.get(tok).cloned();
        return match file.and_then(|f| std::fs::read(f).ok()) {
            Some(b) => send(s, 200, &b, "image/png"),
            None => send(s, 404, b"", "text/plain"),
        };
    }
    send(s, 404, b"", "text/plain")
}

impl OfflineSkinServer {
    /// Makes `name` show `skin` and `cape` in a game that asks this server. Returns the API root for authlib-injector.
    pub fn register(
        &self,
        uuid: &str,
        name: &str,
        skin: &str,
        model: &str,
        cape: &str,
    ) -> std::io::Result<String> {
        let mut g = self.started.lock().unwrap();
        if g.is_none() {
            let l = TcpListener::bind(("127.0.0.1", 0))?;
            let port = l.local_addr()?.port();
            let st: Arc<Mutex<State>> = Arc::default();
            let st2 = st.clone();
            std::thread::Builder::new()
                .name("offline-skin".into())
                .spawn(move || {
                    for c in l.incoming().flatten() {
                        let st3 = st2.clone();
                        std::thread::spawn(move || handle(c, &st3));
                    }
                })?;
            *g = Some((port, st));
        }
        let (port, st) = g.as_ref().unwrap();
        // The game caches a texture under the last part of its address, so each picture gets its own name that changes
        // with its content: a skin and a cape never share a cache file, and a new skin is not served from the old one's.
        let mut tokens = vec![];
        for (kind, path) in [("s", skin), ("c", cape)] {
            let token = if path.is_empty() {
                String::new()
            } else {
                match std::fs::read(path) {
                    Ok(b) => format!("{kind}{}", &hex::encode(Sha1::digest(&b))[..32]),
                    Err(_) => String::new(),
                }
            };
            if !token.is_empty() {
                st.lock()
                    .unwrap()
                    .files
                    .insert(token.clone(), PathBuf::from(path));
            }
            tokens.push(token);
        }
        st.lock().unwrap().profiles.insert(
            uuid.replace('-', "").to_lowercase(),
            (
                tokens[0].clone(),
                model.to_string(),
                name.to_string(),
                tokens[1].clone(),
            ),
        );
        Ok(format!("http://127.0.0.1:{port}"))
    }
}
