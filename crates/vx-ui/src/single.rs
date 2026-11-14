//! Single instance and the `vortexmc://` link argument. The first copy listens on a loopback port; a second copy
//! sends its link (or just "show") to it and exits, so the running window comes to the front. The port is fixed per
//! user-visible app (not secret): the message carries no data beyond the link, and the listener only acts on lines
//! that start with the magic word.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream};
use std::time::Duration;

/// One port per data directory, so copies that use different `--home` folders do not block each other.
pub fn port_for(data_dir: &std::path::Path) -> u16 {
    47_000 + (crate::icons::hash(&data_dir.to_string_lossy()) % 1000) as u16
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
    let link: String = link.unwrap_or("").chars().filter(|c| !c.is_control()).take(MAX_LINK).collect();
    format!("{MAGIC} {link}\n")
}

/// Claim the port, or hand the link to the copy that has it.
pub fn claim(port: u16, link: Option<&str>) -> std::io::Result<Role> {
    let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
    match TcpListener::bind(addr) {
        Ok(l) => Ok(Role::First(l)),
        Err(_) => {
            let mut s = TcpStream::connect_timeout(&addr.into(), Duration::from_millis(800))?;
            s.set_write_timeout(Some(Duration::from_millis(800)))?;
            s.write_all(line(link).as_bytes())?;
            Ok(Role::Second)
        }
    }
}

/// What a request line asks for: `Some(link)` (empty = just show the window), None for anything else.
pub fn parse_request(text: &str) -> Option<String> {
    let rest = text.lines().next()?.strip_prefix(MAGIC)?;
    Some(rest.trim().to_string())
}

/// Serve requests on a thread until the process ends. `on_request(link)` runs for each valid one.
pub fn serve(listener: TcpListener, on_request: impl Fn(String) + Send + 'static) {
    std::thread::Builder::new()
        .name("vx-single".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut buf = Vec::new();
                let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                let _ = stream.take(MAX_LINK as u64 + 64).read_to_end(&mut buf);
                if let Some(link) = parse_request(&String::from_utf8_lossy(&buf)) {
                    on_request(link);
                }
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
        let (a, b) = (port_for("/home/a/.vortexmc".as_ref()), port_for("/home/b/.vortexmc".as_ref()));
        assert!((47_000..48_000).contains(&a) && a != b && a == port_for("/home/a/.vortexmc".as_ref()));
    }

    #[test]
    fn parse() {
        assert_eq!(parse_request("vortexmc-show vortexmc://x?a=1\n").as_deref(), Some("vortexmc://x?a=1"));
        assert_eq!(parse_request("vortexmc-show \n").as_deref(), Some(""));
        assert_eq!(parse_request("GET / HTTP/1.1\r\n"), None);
        assert_eq!(parse_request(""), None);
        assert_eq!(line(Some("a\nb")), "vortexmc-show ab\n");
        assert!(line(Some(&"x".repeat(5000))).len() < 2100);
    }

    #[test]
    fn second_copy_reaches_the_first() {
        let Role::First(l) = claim(0, None).unwrap() else { panic!("port 0 is always free") };
        let port = l.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        serve(l, move |link| tx.send(link).unwrap());
        assert!(matches!(claim(port, Some("vortexmc://open")).unwrap(), Role::Second));
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), "vortexmc://open");
        assert!(matches!(claim(port, None).unwrap(), Role::Second));
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), "");
    }
}
