//! services/server_ping.py: Server List Ping. Only runs when the player asks; the reply is untrusted: sizes are
//! capped, the message of the day is flattened to text, the icon is checked to be a PNG.

use crate::printable;
use base64::Engine;
use regex::Regex;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    LazyLock, Mutex,
};
use std::time::{Duration, Instant};
use vx_core::{VxError, VxResult};

pub const DEFAULT_PORT: u16 = 25565;
pub const TIMEOUT: f64 = 3.0;
pub const MAX_REPLY: i64 = 1024 * 1024;
pub const MAX_FAVICON: usize = 48 * 1024;
pub const MAX_SERVERS: usize = 64;
static HOST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[^\s/\\:@?#\[\]<>\x00-\x1f]{1,253}$").unwrap());
static CODES: LazyLock<Regex> = LazyLock::new(|| Regex::new("§.").unwrap());
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// 'host', 'host:port', '[v6]' or '[v6]:port' -> (host, port).
pub fn parse_address(text: &Value) -> VxResult<(String, u16)> {
    let value = text.as_str().map(str::trim).unwrap_or("");
    if value.is_empty() || value.chars().count() > 260 {
        return Err(VxError::validation(
            "Type the server address, like play.example.com or 192.168.1.20:25566",
        ));
    }
    let (mut host, mut port) = (value.to_string(), DEFAULT_PORT as u32);
    let port_text: String;
    if value.starts_with('[') {
        let end = value
            .find(']')
            .ok_or_else(|| VxError::validation("That address is missing a closing bracket"))?;
        host = value[1..end].to_string();
        let rest = &value[end + 1..];
        if host.parse::<std::net::Ipv6Addr>().is_err() {
            return Err(VxError::validation("That is not a valid IPv6 address"));
        }
        if !rest.is_empty() && !rest.starts_with(':') {
            return Err(VxError::validation("Only a port can follow the address"));
        }
        port_text = rest.strip_prefix(':').unwrap_or("").to_string();
    } else if value.matches(':').count() == 1 {
        let (h, p) = value.split_once(':').unwrap();
        host = h.to_string();
        port_text = p.to_string();
    } else if value.matches(':').count() > 1 {
        return Err(VxError::validation(
            "Put an IPv6 address in square brackets, like [::1]:25565",
        ));
    } else {
        port_text = String::new();
    }
    if !port_text.is_empty() {
        let n: Option<u32> = if port_text.chars().all(|c| c.is_ascii_digit()) {
            port_text.parse().ok()
        } else {
            None
        };
        match n {
            Some(n) if (1..=65535).contains(&n) => port = n,
            _ => {
                return Err(VxError::validation(
                    "The port must be a number from 1 to 65535",
                ))
            }
        }
    }
    if !HOST.is_match(&host) && !host.contains(':') {
        return Err(VxError::validation(
            "That address has characters a server name cannot have",
        ));
    }
    Ok((host, port as u16))
}

fn varint(n: i64) -> Vec<u8> {
    let mut n = (n as u64) & 0xFFFF_FFFF;
    let mut out = vec![];
    loop {
        let part = (n & 0x7F) as u8;
        n >>= 7;
        out.push(part | if n != 0 { 0x80 } else { 0 });
        if n == 0 {
            return out;
        }
    }
}

fn packet(pid: i64, body: &[u8]) -> Vec<u8> {
    let mut data = varint(pid);
    data.extend_from_slice(body);
    let mut out = varint(data.len() as i64);
    out.extend(data);
    out
}

fn read_exact(s: &mut TcpStream, n: usize) -> std::io::Result<Vec<u8>> {
    let mut buf = vec![0u8; n];
    s.read_exact(&mut buf)?;
    Ok(buf)
}

fn read_varint(s: &mut TcpStream) -> std::io::Result<i64> {
    let mut value = 0i64;
    for shift in (0..35).step_by(7) {
        let b = read_exact(s, 1)?[0];
        value |= ((b & 0x7F) as i64) << shift;
        if b & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        "bad varint",
    ))
}

/// A chat component (text, list, or object with extra) as plain text, within a character budget.
pub fn flatten(node: &Value, budget: &mut i64, depth: u32) -> String {
    if *budget <= 0 || depth > 8 {
        return String::new();
    }
    let text = match node {
        Value::String(s) => CODES.replace_all(s, "").to_string(),
        Value::Array(a) => a.iter().map(|n| flatten(n, budget, depth + 1)).collect(),
        Value::Object(o) => {
            let t = flatten(o.get("text").unwrap_or(&json!("")), budget, depth + 1);
            t + &flatten(o.get("extra").unwrap_or(&json!([])), budget, depth + 1)
        }
        _ => return String::new(),
    };
    let text: String = text
        .chars()
        .filter(|c| *c == '\n' || printable(*c))
        .take(*budget as usize)
        .collect();
    *budget -= text.chars().count() as i64;
    text
}

fn favicon(v: &Value) -> String {
    let prefix = "data:image/png;base64,";
    let Some(s) = v
        .as_str()
        .filter(|s| s.starts_with(prefix) && s.len() <= MAX_FAVICON * 2)
    else {
        return String::new();
    };
    match base64::engine::general_purpose::STANDARD.decode(&s[prefix.len()..]) {
        Ok(raw) if raw.len() <= MAX_FAVICON && raw.starts_with(PNG) => s.to_string(),
        _ => String::new(),
    }
}

fn int(v: &Value) -> Value {
    match v.as_i64() {
        Some(n) if (0..=10_000_000).contains(&n) => json!(n),
        _ => Value::Null,
    }
}

fn clean(reply: &Value, latency: Option<i64>) -> VxResult<Value> {
    if !reply.is_object() {
        return Err(VxError::error("not an object"));
    }
    let (version, players) = (&reply["version"], &reply["players"]);
    let vname = version["name"]
        .as_str()
        .map(String::from)
        .unwrap_or_else(|| {
            if version["name"].is_null() {
                String::new()
            } else {
                version["name"].to_string()
            }
        });
    Ok(
        json!({"ok": true, "error": "", "latency_ms": latency, "motd": flatten(&reply["description"], &mut 200, 0).trim(),
        "version": flatten(&json!(vname), &mut 40, 0), "online": int(&players["online"]), "max": int(&players["max"]),
        "favicon": favicon(&reply["favicon"])}),
    )
}

fn fail(message: &str) -> Value {
    json!({"ok": false, "error": message, "latency_ms": null, "motd": "", "version": "", "online": null, "max": null, "favicon": ""})
}

const NOT_MC: &str = "It did not answer like a Minecraft server (1.7 or newer).";

/// Never fails: a failure is `{"ok": false, "error": "plain reason"}`.
pub fn ping(address: &str, timeout: f64) -> Value {
    let (host, port) = match parse_address(&json!(address)) {
        Ok(v) => v,
        Err(e) => return fail(&e.message),
    };
    let t = Duration::from_secs_f64(timeout);
    let addrs: Vec<_> = match (host.as_str(), port).to_socket_addrs() {
        Ok(a) => a.collect(),
        Err(_) => return fail("Could not find that address."),
    };
    let mut last: Option<std::io::Error> = None;
    let mut stream = None;
    for a in addrs {
        match TcpStream::connect_timeout(&a, t) {
            Ok(s) => {
                stream = Some(s);
                break;
            }
            Err(e) => last = Some(e),
        }
    }
    let Some(mut s) = stream else {
        return match last {
            Some(e)
                if e.kind() == std::io::ErrorKind::TimedOut
                    || e.kind() == std::io::ErrorKind::WouldBlock =>
            {
                fail(&format!("No answer within {} seconds.", timeout as i64))
            }
            Some(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => {
                fail("The server refused the connection. It may be offline.")
            }
            _ => fail(NOT_MC),
        };
    };
    let _ = s.set_read_timeout(Some(t));
    let _ = s.set_write_timeout(Some(t));
    let mut run = || -> Result<Value, Result<(), String>> {
        let io = |e: std::io::Error| -> Result<(), String> {
            if e.kind() == std::io::ErrorKind::TimedOut
                || e.kind() == std::io::ErrorKind::WouldBlock
            {
                Err(format!("No answer within {} seconds.", timeout as i64))
            } else if e.kind() == std::io::ErrorKind::ConnectionRefused {
                Err("The server refused the connection. It may be offline.".into())
            } else {
                Err(NOT_MC.into())
            }
        };
        let mut hello = varint(-1);
        hello.extend(varint(host.len() as i64));
        hello.extend(host.as_bytes());
        hello.extend(port.to_be_bytes());
        hello.extend(varint(1));
        let mut out = packet(0, &hello);
        out.extend(packet(0, &[]));
        s.write_all(&out).map_err(io)?;
        let length = read_varint(&mut s).map_err(io)?;
        if !(2..=MAX_REPLY).contains(&length) {
            return Err(Err(NOT_MC.into()));
        }
        let body = read_exact(&mut s, length as usize).map_err(io)?;
        if body[0] != 0 {
            return Err(Err(NOT_MC.into()));
        }
        let (mut size, mut used) = (0usize, 1usize);
        for shift in (0..35).step_by(7) {
            let b = *body.get(used).ok_or(Err(NOT_MC.to_string()))?;
            used += 1;
            size |= ((b & 0x7F) as usize) << shift;
            if b & 0x80 == 0 {
                break;
            }
        }
        let end = (used + size).min(body.len());
        let reply: Value = serde_json::from_str(&String::from_utf8_lossy(&body[used..end]))
            .map_err(|_| Err(NOT_MC.to_string()))?;
        let mut latency = None;
        let started = Instant::now();
        if s.write_all(&packet(1, &1i64.to_be_bytes())).is_ok() {
            if let Ok(n) = read_varint(&mut s) {
                if n >= 0 && read_exact(&mut s, n as usize).is_ok() {
                    latency =
                        Some(((started.elapsed().as_secs_f64() * 1000.0).round() as i64).max(1));
                }
            }
        }
        clean(&reply, latency).map_err(|_| Err(NOT_MC.to_string()))
    };
    match run() {
        Ok(v) => v,
        Err(Err(m)) => fail(&m),
        Err(Ok(())) => fail(NOT_MC),
    }
}

pub fn ping_many(addresses: &[String]) -> Vec<Value> {
    let list: Vec<&String> = addresses.iter().take(MAX_SERVERS).collect();
    let results: Mutex<Vec<Option<Value>>> = Mutex::new(vec![None; list.len()]);
    let next = AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..8.min(list.len()) {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= list.len() {
                    break;
                }
                let r = ping(list[i], TIMEOUT);
                results.lock().unwrap()[i] = Some(r);
            });
        }
    });
    results
        .into_inner()
        .unwrap()
        .into_iter()
        .map(|r| r.unwrap())
        .collect()
}
