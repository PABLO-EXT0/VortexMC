//! discord_ipc.py: Discord Rich Presence over Discord's own local IPC. Discord listens on a named pipe (Windows) or a
//! Unix socket (Linux/macOS) on this machine, so nothing here touches the network. Every packet is an 8-byte header, two
//! little-endian uint32 (opcode, JSON length), then the JSON. Handshake = opcode 0 `{"v":1,"client_id":...}`, answered by
//! a FRAME whose evt is READY; SET_ACTIVITY is a FRAME. Anything larger than MAX_FRAME is treated as garbage.

use serde_json::{json, Value};
use std::time::Duration;

pub const OP_HANDSHAKE: u32 = 0;
pub const OP_FRAME: u32 = 1;
pub const OP_CLOSE: u32 = 2;
pub const OP_PING: u32 = 3;
pub const OP_PONG: u32 = 4;
pub const MAX_FRAME: usize = 64 * 1024;
pub const TIMEOUT: Duration = Duration::from_secs(3);
/// Most frames `set_activity` reads while waiting for its reply. Discord sends other frames too, so
/// the reply is searched for only this many times before giving up.
pub const MAX_REPLY_FRAMES: usize = 16;

/// Discord is not running, or refused us. Normal: the caller retries later.
#[derive(Debug)]
pub struct Unavailable(pub String);

type Res<T> = Result<T, Unavailable>;

fn un(e: impl std::fmt::Display) -> Unavailable {
    Unavailable(e.to_string())
}

/// What the protocol needs from a pipe or socket. Both implementations enforce a timeout.
pub trait Conn: Send {
    fn send(&mut self, data: &[u8]) -> std::io::Result<()>;
    fn recv(&mut self, n: usize, timeout: Duration) -> Res<Vec<u8>>;
    fn close(&mut self);
}

#[cfg(unix)]
pub struct UnixConn(std::os::unix::net::UnixStream);

#[cfg(unix)]
impl UnixConn {
    pub fn open(path: &str) -> std::io::Result<Self> {
        let s = std::os::unix::net::UnixStream::connect(path)?;
        s.set_write_timeout(Some(TIMEOUT))?;
        Ok(Self(s))
    }
}

#[cfg(unix)]
impl Conn for UnixConn {
    fn send(&mut self, data: &[u8]) -> std::io::Result<()> {
        use std::io::Write;
        self.0.write_all(data)
    }
    fn recv(&mut self, n: usize, timeout: Duration) -> Res<Vec<u8>> {
        use std::io::Read;
        self.0.set_read_timeout(Some(timeout)).map_err(un)?;
        let mut out = vec![0u8; n];
        let mut got = 0;
        while got < n {
            match self.0.read(&mut out[got..]) {
                Ok(0) => return Err(Unavailable("Discord closed the connection".into())),
                Ok(k) => got += k,
                Err(e) => return Err(un(e)),
            }
        }
        Ok(out)
    }
    fn close(&mut self) {
        let _ = self.0.shutdown(std::net::Shutdown::Both);
    }
}

/// Windows named pipe. Reads poll PeekNamedPipe so they can time out (a plain read would block forever).
#[cfg(windows)]
pub struct PipeConn(std::fs::File);

#[cfg(windows)]
impl PipeConn {
    pub fn open(path: &str) -> std::io::Result<Self> {
        use std::os::windows::io::AsRawHandle;
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)?;
        // PIPE_NOWAIT (1): writes return at once when the pipe is full, so send() can enforce TIMEOUT.
        const PIPE_NOWAIT: u32 = 1;
        // SAFETY: the handle belongs to the open file, and the mode pointer is to a live u32.
        let ok = unsafe {
            SetNamedPipeHandleState(
                file.as_raw_handle() as _,
                &PIPE_NOWAIT,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Self(file))
    }
}

#[cfg(windows)]
extern "system" {
    fn PeekNamedPipe(
        h: *mut std::ffi::c_void,
        buf: *mut u8,
        size: u32,
        read: *mut u32,
        avail: *mut u32,
        left: *mut u32,
    ) -> i32;
    fn SetNamedPipeHandleState(
        h: *mut std::ffi::c_void,
        mode: *const u32,
        max_collection: *const u32,
        collect_timeout: *const u32,
    ) -> i32;
}

/// ERROR_NO_DATA: a non-blocking pipe write that found the pipe buffer full.
#[cfg(windows)]
const ERROR_NO_DATA: i32 = 232;

#[cfg(windows)]
impl Conn for PipeConn {
    fn send(&mut self, data: &[u8]) -> std::io::Result<()> {
        use std::io::Write;
        let deadline = std::time::Instant::now() + TIMEOUT;
        let mut sent = 0;
        while sent < data.len() {
            match self.0.write(&data[sent..]) {
                Ok(0) => return Err(std::io::ErrorKind::WriteZero.into()),
                Ok(k) => sent += k,
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.raw_os_error() == Some(ERROR_NO_DATA) =>
                {
                    if std::time::Instant::now() > deadline {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::TimedOut,
                            "Discord did not accept the request",
                        ));
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
    fn recv(&mut self, n: usize, timeout: Duration) -> Res<Vec<u8>> {
        use std::io::Read;
        use std::os::windows::io::AsRawHandle;
        let (deadline, mut out) = (std::time::Instant::now() + timeout, Vec::with_capacity(n));
        while out.len() < n {
            let mut avail = 0u32;
            // SAFETY: the handle belongs to the open file for the duration of the call
            let ok = unsafe {
                PeekNamedPipe(
                    self.0.as_raw_handle() as _,
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                    &mut avail,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                return Err(Unavailable("Discord closed the connection".into()));
            }
            if avail > 0 {
                let mut buf = vec![0u8; (n - out.len()).min(avail as usize)];
                self.0.read_exact(&mut buf).map_err(un)?;
                out.extend(buf);
            } else if std::time::Instant::now() > deadline {
                return Err(Unavailable("Discord did not answer".into()));
            } else {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        Ok(out)
    }
    fn close(&mut self) {}
}

/// Where a Unix Discord puts its socket: the runtime dir first, then the Flatpak and Snap subfolders.
pub fn socket_dirs(env: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let base = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .iter()
        .find_map(|k| env(k).filter(|v| !v.is_empty()))
        .unwrap_or_else(|| "/tmp".into());
    vec![
        base.clone(),
        format!("{base}/app/com.discordapp.Discord"),
        format!("{base}/snap.discord"),
        format!("{base}/snap.discord-canary"),
    ]
}

pub fn candidate_paths(windows: bool, env: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    if windows {
        return (0..10)
            .map(|i| format!(r"\\?\pipe\discord-ipc-{i}"))
            .collect();
    }
    socket_dirs(env)
        .iter()
        .flat_map(|d| (0..10).map(move |i| format!("{d}/discord-ipc-{i}")))
        .collect()
}

pub fn encode(op: u32, payload: &Value) -> Vec<u8> {
    let body = vx_core::pyjson::dumps(payload, vx_core::pyjson::Style::Compact).into_bytes();
    let mut out = op.to_le_bytes().to_vec();
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    out
}

pub fn read_frame(conn: &mut dyn Conn, timeout: Duration) -> Res<(u32, Value)> {
    let head = conn.recv(8, timeout)?;
    let op = u32::from_le_bytes(head[0..4].try_into().unwrap());
    let len = u32::from_le_bytes(head[4..8].try_into().unwrap()) as usize;
    if len > MAX_FRAME {
        return Err(Unavailable("Discord sent an oversized reply".into()));
    }
    let data = if len > 0 {
        let body = conn.recv(len, timeout)?;
        serde_json::from_slice::<Value>(&body)
            .map_err(|_| Unavailable("Discord sent an unreadable reply".into()))?
    } else {
        json!({})
    };
    Ok((op, if data.is_object() { data } else { json!({}) }))
}

pub type Opener = Box<dyn Fn(&str) -> std::io::Result<Box<dyn Conn>> + Send>;

pub fn default_opener() -> Opener {
    #[cfg(unix)]
    {
        Box::new(|p| UnixConn::open(p).map(|c| Box::new(c) as Box<dyn Conn>))
    }
    #[cfg(windows)]
    {
        Box::new(|p| PipeConn::open(p).map(|c| Box::new(c) as Box<dyn Conn>))
    }
}

/// One connection. Not thread-safe: Presence drives it from a single worker thread.
pub struct DiscordIpc {
    pub client_id: String,
    paths: Vec<String>,
    open: Opener,
    conn: Option<Box<dyn Conn>>,
}

impl DiscordIpc {
    pub fn new(client_id: &str, paths: Option<Vec<String>>, opener: Option<Opener>) -> Self {
        let paths =
            paths.unwrap_or_else(|| candidate_paths(cfg!(windows), &|k| std::env::var(k).ok()));
        Self {
            client_id: client_id.into(),
            paths,
            open: opener.unwrap_or_else(default_opener),
            conn: None,
        }
    }

    pub fn connected(&self) -> bool {
        self.conn.is_some()
    }

    /// Try each slot until one answers the handshake with READY.
    pub fn connect(&mut self) -> Res<()> {
        let mut last: Option<String> = None;
        for path in &self.paths {
            let mut conn = match (self.open)(path) {
                Ok(c) => c,
                Err(e) => {
                    last = Some(e.to_string());
                    continue;
                }
            };
            let r = conn
                .send(&encode(
                    OP_HANDSHAKE,
                    &json!({"v": 1, "client_id": self.client_id}),
                ))
                .map_err(un)
                .and_then(|_| read_frame(conn.as_mut(), TIMEOUT));
            match r {
                Err(e) => {
                    conn.close();
                    last = Some(e.0);
                    continue;
                }
                Ok((op, data)) if op == OP_FRAME && data["evt"] == "READY" => {
                    self.conn = Some(conn);
                    return Ok(());
                }
                Ok((_, data)) => {
                    conn.close();
                    last = Some(
                        data["message"]
                            .as_str()
                            .filter(|m| !m.is_empty())
                            .unwrap_or("Discord refused the connection")
                            .to_string(),
                    );
                }
            }
        }
        Err(Unavailable(
            last.unwrap_or_else(|| "Discord is not running".into()),
        ))
    }

    /// Show `activity`, or clear it with None. `false` when Discord answered with an error (not fatal).
    pub fn set_activity(&mut self, activity: Option<&Value>) -> Res<bool> {
        if self.conn.is_none() {
            return Err(Unavailable("not connected".into()));
        }
        let nonce = uuid::Uuid::new_v4().simple().to_string();
        let mut args = json!({"pid": std::process::id()});
        if let Some(a) = activity {
            args["activity"] = a.clone();
        }
        let r = (|| -> Res<bool> {
            let conn = self.conn.as_mut().unwrap();
            conn.send(&encode(
                OP_FRAME,
                &json!({"cmd": "SET_ACTIVITY", "args": args, "nonce": nonce}),
            ))
            .map_err(un)?;
            // Bounded by both an overall deadline and a frame count, so chatter from Discord
            // cannot keep this loop going.
            let deadline = std::time::Instant::now() + TIMEOUT;
            for _ in 0..MAX_REPLY_FRAMES {
                let left = deadline
                    .saturating_duration_since(std::time::Instant::now())
                    .max(Duration::from_millis(1));
                let (op, data) = read_frame(conn.as_mut(), left)?;
                match op {
                    OP_PING => conn.send(&encode(OP_PONG, &data)).map_err(un)?,
                    OP_CLOSE => return Err(Unavailable("Discord closed the connection".into())),
                    OP_FRAME if data["nonce"] == nonce.as_str() => {
                        return Ok(data["evt"] != "ERROR")
                    }
                    _ => {}
                }
                if std::time::Instant::now() > deadline {
                    break;
                }
            }
            Err(Unavailable("Discord did not answer".into()))
        })();
        if r.is_err() {
            self.close();
        }
        r
    }

    pub fn close(&mut self) {
        if let Some(mut c) = self.conn.take() {
            let _ = c.send(&encode(OP_CLOSE, &json!({})));
            c.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// A connection that answers every request with frames that never carry its nonce.
    struct Chatty {
        pending: VecDeque<u8>,
    }

    impl Conn for Chatty {
        fn send(&mut self, _data: &[u8]) -> std::io::Result<()> {
            Ok(())
        }
        fn recv(&mut self, n: usize, _timeout: Duration) -> Res<Vec<u8>> {
            while self.pending.len() < n {
                let frame = encode(OP_FRAME, &json!({"evt": "NOISE", "nonce": "not-ours"}));
                self.pending.extend(frame);
            }
            Ok(self.pending.drain(..n).collect())
        }
        fn close(&mut self) {}
    }

    #[test]
    fn set_activity_gives_up_when_discord_only_sends_other_frames() {
        let mut ipc = DiscordIpc::new("1", Some(vec![]), None);
        ipc.conn = Some(Box::new(Chatty {
            pending: VecDeque::new(),
        }));
        let r = ipc.set_activity(Some(&json!({"details": "x"})));
        assert!(
            r.is_err(),
            "a reply that never arrives must end in an error"
        );
        assert!(
            !ipc.connected(),
            "the connection is dropped after the failure"
        );
    }
}
