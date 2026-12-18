//! services/server_ping.py: Server List Ping. Only runs when the player asks; the reply is untrusted: sizes are
//! capped, the message of the day is flattened to text, the icon is checked to be a PNG.

use crate::printable;
use crate::srv;
use base64::Engine;
use regex::Regex;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{IpAddr, TcpStream, ToSocketAddrs};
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
/// A version-looking word: 1.21, 1.21.4, 1.20.x (a wildcard is a range, so it is never trusted).
static VERSION_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d+(?:\.(?:\d+|x))+$").unwrap());
/// A plain Minecraft version of the instance: 1.21 or 1.21.4.
static PLAIN_VERSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d+\.\d+(?:\.\d+)?$").unwrap());
/// How long the SRV lookup may take before the plain host:25565 is tried.
const SRV_TIMEOUT: Duration = Duration::from_millis(1500);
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

/// Whether the address names a port itself (then no SRV lookup is made).
fn has_port(value: &str) -> bool {
    let v = value.trim();
    let rest = match v.find(']') {
        Some(end) => &v[end + 1..],
        None => v,
    };
    rest.rsplit_once(':').is_some_and(|(_, p)| !p.is_empty())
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

/// The status pong is a packet id byte plus an 8-byte payload, so its length prefix is always 9.
const PONG_LEN: i64 = 9;

/// The socket, with every read and write bounded by one deadline for the whole ping.
struct Conn {
    s: TcpStream,
    deadline: Instant,
}

/// The time left before the deadline, or a timeout error once it has passed.
fn budget(deadline: Instant) -> std::io::Result<Duration> {
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() {
        Err(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            "deadline passed",
        ))
    } else {
        Ok(left)
    }
}

impl Read for Conn {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.s.set_read_timeout(Some(budget(self.deadline)?))?;
        self.s.read(buf)
    }
}

impl Conn {
    fn write_all(&mut self, data: &[u8]) -> std::io::Result<()> {
        self.s.set_write_timeout(Some(budget(self.deadline)?))?;
        self.s.write_all(data)
    }
}

/// Reads exactly `n` bytes. Callers check `n` against a cap first: this allocates before reading.
fn read_exact(s: &mut impl Read, n: usize) -> std::io::Result<Vec<u8>> {
    let mut buf = vec![0u8; n];
    s.read_exact(&mut buf)?;
    Ok(buf)
}

fn read_varint(s: &mut impl Read) -> std::io::Result<i64> {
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
    match node {
        // Only text leaves use the budget; parents just join what their children produced.
        Value::String(s) => {
            let text: String = CODES
                .replace_all(s, "")
                .chars()
                .filter(|c| *c == '\n' || printable(*c))
                .take(*budget as usize)
                .collect();
            *budget -= text.chars().count() as i64;
            text
        }
        Value::Array(a) => a.iter().map(|n| flatten(n, budget, depth + 1)).collect(),
        Value::Object(o) => {
            let t = flatten(o.get("text").unwrap_or(&json!("")), budget, depth + 1);
            t + &flatten(o.get("extra").unwrap_or(&json!([])), budget, depth + 1)
        }
        _ => String::new(),
    }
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

/// The MOTD as styled runs: colour names, #RRGGBB, bold and italic from the JSON chat tree, and §-codes in strings.
/// Shares the 200-character MOTD budget with `flatten`; `\n` becomes a space so the MOTD stays on one line.
pub fn motd_spans(node: &Value, budget: &mut i64) -> Vec<Value> {
    let mut out = vec![];
    spans_into(node, &Style::base(), budget, 0, &mut out);
    out
}

#[derive(Clone)]
struct Style {
    color: String,
    bold: bool,
    italic: bool,
}

const DEFAULT_COLOR: &str = "#FFFFFF";
const NAMED: [(&str, &str); 16] = [
    ("black", "#000000"),
    ("dark_blue", "#0000AA"),
    ("dark_green", "#00AA00"),
    ("dark_aqua", "#00AAAA"),
    ("dark_red", "#AA0000"),
    ("dark_purple", "#AA00AA"),
    ("gold", "#FFAA00"),
    ("gray", "#AAAAAA"),
    ("dark_gray", "#555555"),
    ("blue", "#5555FF"),
    ("green", "#55FF55"),
    ("aqua", "#55FFFF"),
    ("red", "#FF5555"),
    ("light_purple", "#FF55FF"),
    ("yellow", "#FFFF55"),
    ("white", "#FFFFFF"),
];

impl Style {
    fn base() -> Self {
        Style {
            color: DEFAULT_COLOR.into(),
            bold: false,
            italic: false,
        }
    }
}

/// A JSON colour: a colour name or "#RRGGBB". Anything else is ignored (the parent colour applies).
fn json_color(name: &str) -> Option<String> {
    if let Some(hex) = name.strip_prefix('#') {
        let ok = hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit());
        return ok.then(|| format!("#{}", hex.to_ascii_uppercase()));
    }
    NAMED
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, hex)| hex.to_string())
}

/// The colour of a legacy §0-§f code.
fn legacy_color(code: char) -> Option<String> {
    let index = code.to_digit(16)? as usize;
    NAMED.get(index).map(|(_, hex)| hex.to_string())
}

fn push_run(out: &mut Vec<Value>, text: &mut String, style: &Style, budget: &mut i64) {
    if text.is_empty() {
        return;
    }
    let kept: String = text.chars().take((*budget).max(0) as usize).collect();
    *budget -= kept.chars().count() as i64;
    if !kept.is_empty() {
        out.push(
            json!({"text": kept, "color": style.color, "bold": style.bold, "italic": style.italic}),
        );
    }
    text.clear();
}

/// Splits one string at its §-codes. A colour code resets bold and italic, as the game does. §k, §m and §n are dropped.
fn legacy_runs(s: &str, style: &Style, budget: &mut i64, out: &mut Vec<Value>) {
    let mut st = style.clone();
    let mut run = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if *budget <= 0 {
            break;
        }
        if c == '§' {
            let Some(code) = chars.next() else { break };
            push_run(out, &mut run, &st, budget);
            let code = code.to_ascii_lowercase();
            if let Some(color) = legacy_color(code) {
                st = Style {
                    color,
                    bold: false,
                    italic: false,
                };
            } else {
                match code {
                    'l' => st.bold = true,
                    'o' => st.italic = true,
                    'r' => st = Style::base(),
                    _ => {}
                }
            }
        } else if c == '\n' {
            run.push(' ');
        } else if printable(c) {
            run.push(c);
        }
    }
    push_run(out, &mut run, &st, budget);
}

fn spans_into(node: &Value, style: &Style, budget: &mut i64, depth: u32, out: &mut Vec<Value>) {
    if *budget <= 0 || depth > 8 {
        return;
    }
    match node {
        Value::String(s) => legacy_runs(s, style, budget, out),
        Value::Array(a) => {
            for n in a {
                spans_into(n, style, budget, depth + 1, out);
            }
        }
        Value::Object(o) => {
            let mut st = style.clone();
            if let Some(c) = o.get("color").and_then(Value::as_str).and_then(json_color) {
                st.color = c;
            }
            if let Some(b) = o.get("bold").and_then(Value::as_bool) {
                st.bold = b;
            }
            if let Some(i) = o.get("italic").and_then(Value::as_bool) {
                st.italic = i;
            }
            if let Some(t) = o.get("text") {
                spans_into(t, &st, budget, depth + 1, out);
            }
            if let Some(e) = o.get("extra") {
                spans_into(e, &st, budget, depth + 1, out);
            }
        }
        _ => {}
    }
}

fn numbers(text: &str) -> Option<Vec<u32>> {
    PLAIN_VERSION
        .is_match(text)
        .then(|| text.split('.').filter_map(|p| p.parse().ok()).collect())
}

/// Compares the server's version text with the instance's Minecraft version. Returns (version_ok, version_note).
/// Only one clear version word is compared, and only when it is the instance's major version (so "Velocity 3.3.0"
/// is not read as a game version). Ranges, wildcards, several words and other text give (true, "").
pub fn version_check(server: &str, mc: &str) -> (bool, String) {
    let unsure = (true, String::new());
    let Some(mine) = numbers(mc.trim()) else {
        return unsure;
    };
    let words: Vec<&str> = server
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '.'))
        .filter(|w| VERSION_WORD.is_match(w))
        .collect();
    let [word] = words.as_slice() else {
        return unsure;
    };
    if word.contains('x') {
        return unsure;
    }
    let Some(theirs) = numbers(word) else {
        return unsure;
    };
    if theirs.first() != mine.first() {
        return unsure;
    }
    let pad = |mut v: Vec<u32>| {
        v.resize(3, 0);
        v
    };
    if pad(theirs) == pad(mine) {
        (true, String::new())
    } else {
        (false, format!("Needs {word}"))
    }
}

fn clean(reply: &Value, latency: Option<i64>, mc: Option<&str>) -> VxResult<Value> {
    if !reply.is_object() {
        return Err(VxError::error("not an object"));
    }
    let (version, players) = (&reply["version"], &reply["players"]);
    let spans = motd_spans(&reply["description"], &mut 200);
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
    let version = flatten(&json!(vname), &mut 40, 0);
    let (version_ok, version_note) =
        mc.map_or((true, String::new()), |m| version_check(&version, m));
    Ok(
        json!({"ok": true, "error": "", "latency_ms": latency, "motd": flatten(&reply["description"], &mut 200, 0).trim(),
        "motd_spans": spans, "version": version, "version_ok": version_ok, "version_note": version_note,
        "online": int(&players["online"]), "max": int(&players["max"]), "favicon": favicon(&reply["favicon"])}),
    )
}

fn fail(message: &str) -> Value {
    json!({"ok": false, "error": message, "latency_ms": null, "motd": "", "motd_spans": [], "version": "",
        "version_ok": true, "version_note": "", "online": null, "max": null, "favicon": ""})
}

const NOT_MC: &str = "It did not answer like a Minecraft server (1.7 or newer).";

/// Never fails: a failure is `{"ok": false, "error": "plain reason"}`.
pub fn ping(address: &str, timeout: f64) -> Value {
    ping_for(address, timeout, None)
}

/// As `ping`, and `mc` (the instance's Minecraft version) sets `version_ok` and `version_note`.
pub fn ping_for(address: &str, timeout: f64, mc: Option<&str>) -> Value {
    let (host, port) = match parse_address(&json!(address)) {
        Ok(v) => v,
        Err(e) => return fail(&e.message),
    };
    let t = Duration::from_secs_f64(timeout);
    // One deadline covers SRV, DNS, connect, status and ping together.
    let deadline = Instant::now() + t;
    let no_answer = || fail(&format!("No answer within {} seconds.", timeout as i64));
    // Without a port (and not an IP address) the SRV record may name another host and port to connect to.
    // The handshake still sends the typed host, as the game does.
    let connect_to = if has_port(address) || host.parse::<IpAddr>().is_ok() || host.contains(':') {
        (host.clone(), port)
    } else {
        let wait = SRV_TIMEOUT.min(deadline.saturating_duration_since(Instant::now()));
        srv::lookup(&host, wait).unwrap_or((host.clone(), port))
    };
    // The resolver has no timeout of its own, so it runs on a helper thread that we stop waiting for.
    let (tx, rx) = std::sync::mpsc::channel();
    let target = connect_to;
    std::thread::spawn(move || {
        let _ = tx.send(target.to_socket_addrs().map(|a| a.collect::<Vec<_>>()));
    });
    let addrs = match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        Ok(Ok(a)) => a,
        Ok(Err(_)) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            return fail("Could not find that address.")
        }
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => return no_answer(),
    };
    let mut last: Option<std::io::Error> = None;
    let mut stream = None;
    for a in addrs {
        let Ok(left) = budget(deadline) else {
            return no_answer();
        };
        match TcpStream::connect_timeout(&a, left) {
            Ok(s) => {
                stream = Some(s);
                break;
            }
            Err(e) => last = Some(e),
        }
    }
    let Some(s) = stream else {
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
    let mut conn = Conn { s, deadline };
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
        conn.write_all(&out).map_err(io)?;
        let length = read_varint(&mut conn).map_err(io)?;
        // Checked before anything is allocated.
        if !(2..=MAX_REPLY).contains(&length) {
            return Err(Err(NOT_MC.into()));
        }
        let body = read_exact(&mut conn, length as usize).map_err(io)?;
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
        if conn.write_all(&packet(1, &1i64.to_be_bytes())).is_ok() {
            if let Ok(n) = read_varint(&mut conn) {
                // Any other length is not read at all.
                if n == PONG_LEN && read_exact(&mut conn, n as usize).is_ok() {
                    latency =
                        Some(((started.elapsed().as_secs_f64() * 1000.0).round() as i64).max(1));
                }
            }
        }
        clean(&reply, latency, mc).map_err(|_| Err(NOT_MC.to_string()))
    };
    match run() {
        Ok(v) => v,
        Err(Err(m)) => fail(&m),
        Err(Ok(())) => fail(NOT_MC),
    }
}

pub fn ping_many(addresses: &[String]) -> Vec<Value> {
    ping_many_for(addresses, None)
}

/// As `ping_many`, with the instance's Minecraft version for the version check.
pub fn ping_many_for(addresses: &[String], mc: Option<&str>) -> Vec<Value> {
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
                let r = ping_for(list[i], TIMEOUT, mc);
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// A length-prefixed packet body.
    fn frame(body: &[u8]) -> Vec<u8> {
        let mut out = varint(body.len() as i64);
        out.extend_from_slice(body);
        out
    }

    /// A status reply frame carrying `json`.
    fn status_frame(json: &str) -> Vec<u8> {
        let mut body = vec![0u8];
        body.extend(varint(json.len() as i64));
        body.extend_from_slice(json.as_bytes());
        frame(&body)
    }

    /// A one-shot server on localhost: after the client's first request it sends `reply`, then waits.
    fn one_shot(reply: Vec<u8>, linger_ms: u64) -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut c, _)) = l.accept() {
                let mut buf = [0u8; 4096];
                let _ = c.read(&mut buf);
                let _ = c.write_all(&reply);
                std::thread::sleep(Duration::from_millis(linger_ms));
            }
        });
        port
    }

    const STATUS: &str =
        r#"{"version":{"name":"1.21"},"players":{"online":1,"max":20},"description":"hi"}"#;

    #[test]
    fn pong_length_is_capped_before_allocation() {
        // A pong that claims 2^35-1 bytes (varint FF FF FF FF 7F) must be ignored, not allocated.
        let mut reply = status_frame(STATUS);
        reply.extend([0xFF, 0xFF, 0xFF, 0xFF, 0x7F]);
        let port = one_shot(reply, 1500);
        let started = Instant::now();
        let r = ping(&format!("127.0.0.1:{port}"), 3.0);
        assert!(r["ok"] == true, "{r}");
        assert!(r["latency_ms"].is_null(), "{r}");
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "waited for a bogus pong"
        );
    }

    #[test]
    fn valid_pong_still_gives_latency() {
        let mut reply = status_frame(STATUS);
        reply.extend(frame(&[1, 0, 0, 0, 0, 0, 0, 0, 7]));
        let port = one_shot(reply, 200);
        let r = ping(&format!("127.0.0.1:{port}"), 3.0);
        assert!(
            r["ok"] == true && r["latency_ms"].as_i64().unwrap() >= 1,
            "{r}"
        );
    }

    #[test]
    fn oversized_status_length_is_refused() {
        let port = one_shot(varint(MAX_REPLY + 1), 200);
        let r = ping(&format!("127.0.0.1:{port}"), 3.0);
        assert!(
            r["ok"] == false && r["error"].as_str().unwrap().contains("Minecraft server"),
            "{r}"
        );
    }

    #[test]
    fn slow_trickle_hits_the_overall_deadline() {
        // Announces 1000 bytes, then sends one byte every 200 ms: each read is inside the timeout,
        // but the ping as a whole must still stop at the deadline.
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut c, _)) = l.accept() {
                let mut buf = [0u8; 4096];
                let _ = c.read(&mut buf);
                let _ = c.write_all(&varint(1000));
                for _ in 0..25 {
                    std::thread::sleep(Duration::from_millis(200));
                    if c.write_all(&[0]).is_err() {
                        break;
                    }
                }
            }
        });
        let started = Instant::now();
        let r = ping(&format!("127.0.0.1:{port}"), 1.0);
        assert!(
            r["ok"] == false && r["error"].as_str().unwrap().contains("No answer"),
            "{r}"
        );
        assert!(
            started.elapsed() < Duration::from_millis(2000),
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn motd_counts_each_character_once() {
        let motd = json!({"text": "", "extra": [{"text": "Line one", "extra": [{"text": " more", "extra": [{"text": "!"}]}]}]});
        // The budget is exactly the text length: nothing may be cut.
        assert_eq!(flatten(&motd, &mut 14, 0), "Line one more!");
        let mut budget = 200;
        flatten(&motd, &mut budget, 0);
        assert_eq!(budget, 186);
        let siblings = json!({"text": "A", "extra": [{"text": "B"}, {"text": "C"}]});
        let mut budget = 200;
        assert_eq!(flatten(&siblings, &mut budget, 0), "ABC");
        assert_eq!(budget, 197);
    }

    fn spans(v: Value) -> Vec<(String, String, bool, bool)> {
        let mut budget = 200;
        motd_spans(&v, &mut budget)
            .iter()
            .map(|s| {
                (
                    s["text"].as_str().unwrap().to_string(),
                    s["color"].as_str().unwrap().to_string(),
                    s["bold"] == true,
                    s["italic"] == true,
                )
            })
            .collect()
    }

    #[test]
    fn json_motd_keeps_colours_names_and_nesting() {
        let v = json!({"text": "", "extra": [
            {"text": "Hi ", "color": "gold"},
            {"text": "there", "color": "#ff00aa", "bold": true, "extra": [{"text": "!", "italic": true}]},
            {"text": " bad", "color": "nope"}
        ]});
        assert_eq!(
            spans(v),
            vec![
                ("Hi ".into(), "#FFAA00".into(), false, false),
                ("there".into(), "#FF00AA".into(), true, false),
                ("!".into(), "#FF00AA".into(), true, true),
                (" bad".into(), "#FFFFFF".into(), false, false),
            ]
        );
    }

    #[test]
    fn legacy_codes_colour_and_reset() {
        let got = spans(json!("§aGreen §lBold§r plain §cRed§o"));
        assert_eq!(
            got,
            vec![
                ("Green ".into(), "#55FF55".into(), false, false),
                ("Bold".into(), "#55FF55".into(), true, false),
                (" plain ".into(), "#FFFFFF".into(), false, false),
                ("Red".into(), "#FF5555".into(), false, false),
            ]
        );
        // Obfuscated, strikethrough and underline codes are dropped, not shown.
        assert_eq!(
            spans(json!("§kA§mB§nC"))
                .iter()
                .map(|s| s.0.clone())
                .collect::<String>(),
            "ABC"
        );
        // A trailing § is dropped.
        assert_eq!(
            spans(json!("end§"))
                .iter()
                .map(|s| s.0.clone())
                .collect::<String>(),
            "end"
        );
    }

    #[test]
    fn motd_spans_respect_the_budget_and_stay_on_one_line() {
        let mut budget = 3;
        let out = motd_spans(&json!("abcdef\nxyz"), &mut budget);
        assert_eq!(out[0]["text"], "abc");
        assert_eq!(budget, 0);
        assert_eq!(
            spans(json!("a\nb")),
            vec![("a b".into(), "#FFFFFF".into(), false, false)]
        );
        // Depth is capped like the plain MOTD.
        let mut deep = json!("x");
        for _ in 0..12 {
            deep = json!({"text": "", "extra": [deep]});
        }
        assert!(spans(deep).is_empty());
    }

    #[test]
    fn version_badge_only_for_a_clear_mismatch() {
        assert_eq!(version_check("1.21.4", "1.21.4"), (true, String::new()));
        assert_eq!(version_check("1.21", "1.21.0"), (true, String::new()));
        assert_eq!(
            version_check("Paper 1.21.4", "1.20.1"),
            (false, "Needs 1.21.4".into())
        );
        assert_eq!(
            version_check("1.21.4-Spigot", "1.21.5"),
            (false, "Needs 1.21.4".into())
        );
        // Ranges, wildcards and several versions are not judged.
        assert_eq!(
            version_check("1.20.x-1.21.x", "1.21.4"),
            (true, String::new())
        );
        assert_eq!(
            version_check("1.20-1.21.4", "1.20.1"),
            (true, String::new())
        );
        // Brand text with no game version, or a non-game version number, is not judged.
        assert_eq!(version_check("Velocity", "1.21.4"), (true, String::new()));
        assert_eq!(
            version_check("Velocity 3.3.0-SNAPSHOT", "1.21.4"),
            (true, String::new())
        );
        // Snapshot instances cannot be compared.
        assert_eq!(version_check("1.21.4", "24w14a"), (true, String::new()));
        assert_eq!(version_check("", "1.21.4"), (true, String::new()));
    }

    #[test]
    fn ping_reply_carries_spans_and_version_fields() {
        let status = r#"{"version":{"name":"Paper 1.21.4","protocol":769},"players":{"online":0,"max":5},"description":{"text":"Hello","color":"aqua"}}"#;
        let port = one_shot(status_frame(status), 200);
        let r = ping_for(&format!("127.0.0.1:{port}"), 3.0, Some("1.20.1"));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["motd_spans"][0]["text"], "Hello");
        assert_eq!(r["motd_spans"][0]["color"], "#55FFFF");
        assert_eq!(r["version_ok"], false, "{r}");
        assert_eq!(r["version_note"], "Needs 1.21.4", "{r}");
        let plain = ping(&format!("127.0.0.1:{port}"), 3.0);
        assert_eq!(plain["version_ok"], true);
        assert_eq!(plain["version_note"], "");
    }

    #[test]
    fn port_detection_for_srv() {
        assert!(has_port("mc.example.com:25566"));
        assert!(has_port("[::1]:25565"));
        assert!(!has_port("mc.example.com"));
        assert!(!has_port("[::1]"));
        assert!(!has_port("mc.example.com:"));
    }
}
