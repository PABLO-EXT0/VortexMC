//! Single instance and the `vortexmc://` link argument. The first copy listens on a loopback port; a second copy
//! sends its link (or just "show") to it and exits, so the running window comes to the front. The port is fixed per
//! user-visible app (not secret): the message carries no data beyond the link, and the listener only acts on lines
//! that start with the magic word.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// One port per data directory, so copies that use different `--home` folders do not block each other.
pub fn port_for(data_dir: &std::path::Path) -> u16 {
    47_000 + (fnv1a(&data_dir.to_string_lossy()) % 1000) as u16
}

/// FNV-1a: a stable hash, so the same data folder always maps to the same port across runs.
fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

const MAGIC: &str = "vortexmc-show";
const MAX_LINK: usize = 2048;

pub enum Role {
    /// This copy runs; each line is a request from a later copy (the link, possibly empty).
    First(TcpListener),
    /// Another copy runs and has been told to come to the front.
    Second,
}

fn line(link: Option<&str>) -> String {
    let link: String = link
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_LINK)
        .collect();
    format!("{MAGIC} {link}\n")
}

/// Claim the port, or hand the link to the copy that has it. A copy that is restarting itself (`restart_app`
/// starts the new copy first and quits 600 ms later) answers "leaving": the new copy then waits for the port
/// (up to `wait`) instead of exiting, so a relaunch never ends with no window.
pub fn claim(port: u16, link: Option<&str>, wait: Duration) -> std::io::Result<Role> {
    let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
    let deadline = std::time::Instant::now() + wait;
    loop {
        match TcpListener::bind(addr) {
            Ok(l) => return Ok(Role::First(l)),
            Err(_) => {
                if ask(addr, link) {
                    return Ok(Role::Second);
                }
                if std::time::Instant::now() >= deadline {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::AddrInUse,
                        "another copy holds the port and is not answering",
                    ));
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

/// True when a running copy took the request ("ok").
fn ask(addr: SocketAddrV4, link: Option<&str>) -> bool {
    let Ok(mut s) = TcpStream::connect_timeout(&addr.into(), Duration::from_millis(800)) else {
        return false;
    };
    let _ = s.set_write_timeout(Some(Duration::from_millis(800)));
    let _ = s.set_read_timeout(Some(Duration::from_millis(800)));
    if s.write_all(line(link).as_bytes()).is_err() || s.shutdown(std::net::Shutdown::Write).is_err()
    {
        return false;
    }
    let mut reply = String::new();
    let _ = s.read_to_string(&mut reply);
    reply.trim() == "ok"
}

/// What a request line asks for: `Some(link)` (empty = just show the window), None for anything else.
pub fn parse_request(text: &str) -> Option<String> {
    let rest = text.lines().next()?.strip_prefix(MAGIC)?;
    Some(rest.trim().to_string())
}

/// Serve requests on a thread until the process ends. `on_request(link)` runs for each valid one, unless
/// `leaving` is set (the answer is then "leaving" and nothing runs).
pub fn serve(
    listener: TcpListener,
    leaving: Arc<AtomicBool>,
    on_request: impl Fn(String) + Send + 'static,
) {
    std::thread::Builder::new()
        .name("vx-single".into())
        .spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut buf = Vec::new();
                let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                let _ = (&stream).take(MAX_LINK as u64 + 64).read_to_end(&mut buf);
                let Some(link) = parse_request(&String::from_utf8_lossy(&buf)) else {
                    continue;
                };
                if leaving.load(Ordering::SeqCst) {
                    let _ = stream.write_all(b"leaving\n");
                    continue;
                }
                on_request(link);
                let _ = stream.write_all(b"ok\n");
            }
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn port_depends_on_the_folder() {
        let (a, b) = (
            port_for("/home/a/.vortexmc".as_ref()),
            port_for("/home/b/.vortexmc".as_ref()),
        );
        assert!(
            (47_000..48_000).contains(&a) && a != b && a == port_for("/home/a/.vortexmc".as_ref())
        );
    }

    #[test]
    fn parse() {
        assert_eq!(
            parse_request("vortexmc-show vortexmc://x?a=1\n").as_deref(),
            Some("vortexmc://x?a=1")
        );
        assert_eq!(parse_request("vortexmc-show \n").as_deref(), Some(""));
        assert_eq!(parse_request("GET / HTTP/1.1\r\n"), None);
        assert_eq!(parse_request(""), None);
        assert_eq!(line(Some("a\nb")), "vortexmc-show ab\n");
        assert!(line(Some(&"x".repeat(5000))).len() < 2100);
    }

    #[test]
    fn second_copy_reaches_the_first() {
        let Role::First(l) = claim(0, None, Duration::ZERO).unwrap() else {
            panic!("port 0 is always free")
        };
        let port = l.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        serve(l, Arc::new(AtomicBool::new(false)), move |link| {
            tx.send(link).unwrap()
        });
        assert!(matches!(
            claim(port, Some("vortexmc://open"), Duration::ZERO).unwrap(),
            Role::Second
        ));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(3)).unwrap(),
            "vortexmc://open"
        );
        assert!(matches!(
            claim(port, None, Duration::ZERO).unwrap(),
            Role::Second
        ));
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), "");
    }

    #[test]
    fn a_restarting_copy_hands_the_port_over() {
        let Role::First(l) = claim(0, None, Duration::ZERO).unwrap() else {
            panic!()
        };
        let port = l.local_addr().unwrap().port();
        let leaving = Arc::new(AtomicBool::new(true));
        let (tx, rx) = mpsc::channel();
        serve(l, leaving, move |link| tx.send(link).unwrap());
        // the old copy answers "leaving" and then exits (its listener is dropped with the process); here we model
        // the exit by failing to get the port within the wait
        let r = claim(port, None, Duration::from_millis(300));
        assert!(
            r.is_err(),
            "no Second role while the old copy says it is leaving"
        );
        assert!(rx.try_recv().is_err(), "and the request never ran");
    }
}
