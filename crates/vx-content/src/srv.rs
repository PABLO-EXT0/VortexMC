//! DNS SRV lookup for `_minecraft._tcp.<host>`, so a server address without a port can point at another host and port,
//! as the game client does. A minimal DNS-over-UDP query to the system resolver (unix: the first `nameserver` in
//! /etc/resolv.conf). Any failure returns None and the caller uses host:25565. Windows has no such file here, so the
//! lookup is skipped there rather than sending the name to a third-party resolver.

use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::time::Duration;

const TYPE_SRV: u16 = 33;
const CLASS_IN: u16 = 1;
const FLAG_RD: u16 = 0x0100;
const FLAG_TC: u16 = 0x0200;
const FLAG_QR: u16 = 0x8000;
/// Bounds on name decoding: a DNS name is at most 255 bytes, and compression pointers may not loop.
const MAX_NAME: usize = 255;
const MAX_JUMPS: usize = 16;

/// The name the game client looks up for a server host.
pub fn srv_name(host: &str) -> Option<String> {
    let name = format!("_minecraft._tcp.{}", host.trim_end_matches('.'));
    let ok = name.len() <= 253
        && name.split('.').all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && l.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        });
    ok.then_some(name)
}

/// A DNS query for one SRV record: header (recursion desired, one question), then the name and type/class.
pub fn build_query(id: u16, name: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(32 + name.len());
    out.extend(id.to_be_bytes());
    out.extend(FLAG_RD.to_be_bytes());
    out.extend([0, 1, 0, 0, 0, 0, 0, 0]);
    for label in name.split('.') {
        out.push(label.len() as u8);
        out.extend(label.as_bytes());
    }
    out.push(0);
    out.extend(TYPE_SRV.to_be_bytes());
    out.extend(CLASS_IN.to_be_bytes());
    out
}

fn u16_at(msg: &[u8], pos: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*msg.get(pos)?, *msg.get(pos + 1)?]))
}

/// Decodes a (possibly compressed) name at `pos`. Returns the dotted name and the position just after it in place.
fn read_name(msg: &[u8], mut pos: usize) -> Option<(String, usize)> {
    let mut labels: Vec<String> = vec![];
    let mut end: Option<usize> = None;
    let mut jumps = 0;
    let mut total = 0;
    loop {
        let len = *msg.get(pos)?;
        match len & 0xC0 {
            0x00 if len == 0 => {
                return Some((labels.join("."), end.unwrap_or(pos + 1)));
            }
            0x00 => {
                let n = len as usize;
                let bytes = msg.get(pos + 1..pos + 1 + n)?;
                total += n + 1;
                if total > MAX_NAME || !bytes.iter().all(|b| b.is_ascii_graphic()) {
                    return None;
                }
                labels.push(String::from_utf8_lossy(bytes).into_owned());
                pos += 1 + n;
            }
            0xC0 => {
                let offset = (((len & 0x3F) as usize) << 8) | *msg.get(pos + 1)? as usize;
                if end.is_none() {
                    end = Some(pos + 2);
                }
                jumps += 1;
                if jumps > MAX_JUMPS {
                    return None;
                }
                pos = offset;
            }
            _ => return None,
        }
    }
}

/// One SRV answer: priority, weight, port, target host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Srv {
    pub priority: u16,
    pub weight: u16,
    pub port: u16,
    pub target: String,
}

/// The SRV answers in a reply to query `id`. None for a mismatched, failed, truncated or malformed reply.
pub fn parse_response(msg: &[u8], id: u16) -> Option<Vec<Srv>> {
    if u16_at(msg, 0)? != id {
        return None;
    }
    let flags = u16_at(msg, 2)?;
    if flags & FLAG_QR == 0 || flags & FLAG_TC != 0 || flags & 0x000F != 0 {
        return None;
    }
    let (qd, an) = (u16_at(msg, 4)?, u16_at(msg, 6)?);
    let mut pos = 12;
    for _ in 0..qd {
        pos = read_name(msg, pos)?.1 + 4;
    }
    let mut out = vec![];
    for _ in 0..an {
        let (_, after) = read_name(msg, pos)?;
        let rtype = u16_at(msg, after)?;
        let rdlen = u16_at(msg, after + 8)? as usize;
        let data = after + 10;
        if data + rdlen > msg.len() {
            return None;
        }
        if rtype == TYPE_SRV {
            let (target, _) = read_name(msg, data + 6)?;
            out.push(Srv {
                priority: u16_at(msg, data)?,
                weight: u16_at(msg, data + 2)?,
                port: u16_at(msg, data + 4)?,
                target,
            });
        }
        pos = data + rdlen;
    }
    Some(out)
}

/// The record to use: lowest priority, then highest weight. A target of "." means the service is not offered.
pub fn pick(mut records: Vec<Srv>) -> Option<(String, u16)> {
    records.sort_by(|a, b| a.priority.cmp(&b.priority).then(b.weight.cmp(&a.weight)));
    let first = records.into_iter().next()?;
    let target = first.target.trim_end_matches('.').to_string();
    if target.is_empty() || first.port == 0 {
        return None;
    }
    Some((target, first.port))
}

/// The first nameserver in a resolv.conf text.
pub fn nameserver_from(resolv: &str) -> Option<IpAddr> {
    resolv.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        if parts.next()? != "nameserver" {
            return None;
        }
        parts.next()?.parse::<IpAddr>().ok()
    })
}

#[cfg(unix)]
fn system_nameserver() -> Option<IpAddr> {
    nameserver_from(&std::fs::read_to_string("/etc/resolv.conf").ok()?)
}

#[cfg(not(unix))]
fn system_nameserver() -> Option<IpAddr> {
    None
}

/// The (host, port) an address without a port should connect to, or None when there is no SRV record or the lookup
/// fails. The whole query, including any retries of stray packets, stays within `timeout`.
pub fn lookup(host: &str, timeout: Duration) -> Option<(String, u16)> {
    let name = srv_name(host)?;
    let server = system_nameserver()?;
    let bind: SocketAddr = match server {
        IpAddr::V4(_) => "0.0.0.0:0".parse().ok()?,
        IpAddr::V6(_) => "[::]:0".parse().ok()?,
    };
    let socket = UdpSocket::bind(bind).ok()?;
    socket.connect(SocketAddr::new(server, 53)).ok()?;
    let id = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0)
        & 0xFFFF) as u16;
    let deadline = std::time::Instant::now() + timeout;
    socket.send(&build_query(id, &name)).ok()?;
    let mut buf = [0u8; 1500];
    loop {
        let left = deadline.checked_duration_since(std::time::Instant::now())?;
        socket.set_read_timeout(Some(left)).ok()?;
        let n = socket.recv(&mut buf).ok()?;
        if let Some(records) = parse_response(&buf[..n], id) {
            return pick(records);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reply to a query for `_minecraft._tcp.play.example.com` with two SRV answers, the second one compressed.
    fn reply(id: u16, answers: &[(u16, u16, u16, &str)]) -> Vec<u8> {
        let mut m = vec![];
        m.extend(id.to_be_bytes());
        m.extend((FLAG_QR | FLAG_RD | 0x0080).to_be_bytes());
        m.extend([0, 1, 0, answers.len() as u8, 0, 0, 0, 0]);
        // Question at offset 12.
        let q = build_query(id, "_minecraft._tcp.play.example.com");
        m.extend(&q[12..]);
        for (prio, weight, port, target) in answers {
            // Name: pointer to the question name at offset 12.
            m.extend([0xC0, 12]);
            m.extend(TYPE_SRV.to_be_bytes());
            m.extend(CLASS_IN.to_be_bytes());
            m.extend(300u32.to_be_bytes());
            let mut data = vec![];
            data.extend(prio.to_be_bytes());
            data.extend(weight.to_be_bytes());
            data.extend(port.to_be_bytes());
            for label in target.split('.') {
                data.push(label.len() as u8);
                data.extend(label.as_bytes());
            }
            data.push(0);
            m.extend((data.len() as u16).to_be_bytes());
            m.extend(data);
        }
        m
    }

    #[test]
    fn query_packet_has_the_srv_question() {
        let q = build_query(0xBEEF, "_minecraft._tcp.mc.example.net");
        assert_eq!(&q[..2], &[0xBE, 0xEF]);
        assert_eq!(&q[2..4], &[0x01, 0x00]);
        assert_eq!(&q[4..12], &[0, 1, 0, 0, 0, 0, 0, 0]);
        assert_eq!(q[12], 10);
        assert_eq!(&q[13..23], b"_minecraft");
        assert_eq!(&q[q.len() - 4..], &[0, 33, 0, 1]);
    }

    #[test]
    fn srv_name_needs_a_host_name() {
        assert_eq!(
            srv_name("mc.example.net").as_deref(),
            Some("_minecraft._tcp.mc.example.net")
        );
        assert_eq!(srv_name("bad host"), None);
        assert_eq!(srv_name("a..b"), None);
    }

    #[test]
    fn parses_and_picks_lowest_priority_then_highest_weight() {
        let msg = reply(
            7,
            &[
                (10, 5, 25570, "old.example.com"),
                (5, 1, 25571, "low.example.com"),
                (5, 9, 25572, "best.example.com."),
            ],
        );
        let records = parse_response(&msg, 7).unwrap();
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].target, "old.example.com");
        assert_eq!(pick(records), Some(("best.example.com".to_string(), 25572)));
    }

    #[test]
    fn rejects_wrong_id_errors_and_truncation() {
        let good = reply(7, &[(0, 0, 25565, "mc.example.com")]);
        assert!(parse_response(&good, 8).is_none());
        let mut err = good.clone();
        err[3] |= 0x03; // NXDOMAIN
        assert!(parse_response(&err, 7).is_none());
        let mut tc = good.clone();
        tc[2] |= 0x02; // truncated
        assert!(parse_response(&tc, 7).is_none());
        assert!(parse_response(&good[..good.len() - 3], 7).is_none());
        assert!(parse_response(&[0u8; 5], 0).is_none());
    }

    #[test]
    fn root_target_and_zero_port_mean_no_service() {
        assert_eq!(
            pick(vec![Srv {
                priority: 0,
                weight: 0,
                port: 25565,
                target: ".".into()
            }]),
            None
        );
        assert_eq!(
            pick(vec![Srv {
                priority: 0,
                weight: 0,
                port: 0,
                target: "mc.example.com".into()
            }]),
            None
        );
        assert_eq!(pick(vec![]), None);
    }

    #[test]
    fn compression_loops_are_refused() {
        let mut m = vec![0u8; 12];
        m[5] = 1; // one question
        m.extend([0xC0, 12]); // points at itself
        assert!(read_name(&m, 12).is_none());
    }

    #[test]
    fn reads_the_resolver_from_resolv_conf() {
        let text = "# comment\nsearch lan\nnameserver 10.0.0.53\nnameserver 1.1.1.1\n";
        assert_eq!(nameserver_from(text), Some("10.0.0.53".parse().unwrap()));
        assert_eq!(nameserver_from("options edns0\n"), None);
    }
}
