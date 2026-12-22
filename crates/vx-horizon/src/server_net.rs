//! Network facts for the dedicated server: can its port be bound, and which addresses a friend on the LAN joins with.
//! A local copy of vx-server's checks, because vx-horizon does not depend on vx-server.

use serde_json::{json, Value};
use std::net::{Ipv4Addr, TcpListener, UdpSocket};

/// Can the port be bound on every interface, the way the server binds it?
pub fn port_free(port: u16) -> bool {
    TcpListener::bind(("0.0.0.0", port)).is_ok()
}

/// The private (LAN) address this machine uses for outbound traffic, if it has one. A UDP connect only picks the
/// route; no packet is sent.
pub fn lan_ips() -> Vec<Ipv4Addr> {
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else {
        return vec![];
    };
    // TEST-NET-1 address: nothing answers there, and connect sends nothing
    if socket.connect("192.0.2.1:9").is_err() {
        return vec![];
    }
    match socket.local_addr().map(|a| a.ip()) {
        Ok(std::net::IpAddr::V4(ip)) if is_lan(ip) => vec![ip],
        _ => vec![],
    }
}

fn is_lan(ip: Ipv4Addr) -> bool {
    let [a, b, _, _] = ip.octets();
    a == 10 || (a == 172 && (16..=31).contains(&b)) || (a == 192 && b == 168)
}

/// How players join the server on `port`: this machine, and the LAN addresses found.
pub fn join_address(port: u16) -> Value {
    json!({
        "address": format!("localhost:{port}"),
        "lan": lan_ips().iter().map(|ip| format!("{ip}:{port}")).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_private_addresses_count_as_lan() {
        assert!(is_lan(Ipv4Addr::new(192, 168, 1, 20)));
        assert!(is_lan(Ipv4Addr::new(10, 0, 0, 5)));
        assert!(is_lan(Ipv4Addr::new(172, 31, 0, 1)));
        assert!(!is_lan(Ipv4Addr::new(172, 32, 0, 1)));
        assert!(!is_lan(Ipv4Addr::new(8, 8, 8, 8)));
        assert!(!is_lan(Ipv4Addr::new(127, 0, 0, 1)));
    }

    #[test]
    fn a_bound_port_is_not_free() {
        let held = TcpListener::bind(("0.0.0.0", 0)).unwrap();
        let port = held.local_addr().unwrap().port();
        assert!(!port_free(port));
        drop(held);
        assert!(port_free(port));
    }

    #[test]
    fn join_address_names_localhost_and_the_port() {
        let v = join_address(25570);
        assert_eq!(v["address"], "localhost:25570");
        assert!(v["lan"].is_array());
    }
}
