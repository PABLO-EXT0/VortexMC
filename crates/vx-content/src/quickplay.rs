//! services/quickplay.py: start the game straight into a world or onto a server (Minecraft 1.20 and newer). The
//! name or address comes from this instance's own saved worlds or server list, never from the page.

use crate::home_servers::HomeServers;
use crate::server_ping::parse_address;
use crate::servers::Servers;
use crate::worlds::Worlds;
use serde_json::{json, Map, Value};
use std::sync::Arc;
use vx_core::{VxError, VxResult};

/// The version's own launch description lists the quick play options when the game has them.
pub fn supported(meta: &Value) -> bool {
    meta["arguments"].is_object() && meta["arguments"].to_string().contains("quickPlayPath")
}

pub struct QuickPlay {
    pub worlds: Arc<Worlds>,
    pub servers: Arc<Servers>,
    pub home_servers: Arc<HomeServers>,
}

fn address(addr: &Value) -> VxResult<String> {
    let (host, port) = parse_address(addr)?;
    Ok(if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    })
}

impl QuickPlay {
    pub fn resolve(
        &self,
        instance_id: &str,
        req: &Map<String, Value>,
    ) -> VxResult<Map<String, Value>> {
        let get = |k: &str| req.get(k).unwrap_or(&Value::Null);
        let out = match get("kind").as_str() {
            Some("world") => {
                let folder = get("folder").as_str().filter(|f| {
                    self.worlds
                        .list(instance_id)
                        .is_ok_and(|l| l.iter().any(|w| w["folder"] == *f))
                });
                let Some(folder) = folder else {
                    return Err(VxError::validation(
                        "That world is no longer in this instance",
                    ));
                };
                json!({"kind": "world", "singleplayer": folder})
            }
            Some("server") => {
                let rows = self.servers.list(instance_id)?;
                let Some(row) = rows.iter().find(|r| r["index"] == *get("index")) else {
                    return Err(VxError::validation(
                        "That server is no longer in this instance's list",
                    ));
                };
                json!({"kind": "server", "multiplayer": address(&row["address"])?})
            }
            Some("home_server") => {
                let row = self.home_servers.get(get("id").as_str().unwrap_or(""))?;
                json!({"kind": "server", "multiplayer": address(&row["address"])?})
            }
            _ => return Err(VxError::validation("Quick play needs a world or a server")),
        };
        Ok(out.as_object().unwrap().clone())
    }
}
