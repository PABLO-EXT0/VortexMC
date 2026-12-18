//! The four kinds of server the launcher can host, and their wire names.

use vx_core::{VxError, VxResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerKind {
    Vanilla,
    Paper,
    Purpur,
    Fabric,
}

impl ServerKind {
    pub const ALL: [ServerKind; 4] = [
        ServerKind::Vanilla,
        ServerKind::Paper,
        ServerKind::Purpur,
        ServerKind::Fabric,
    ];

    /// The name stored in server.json and sent over the bridge.
    pub fn as_str(self) -> &'static str {
        match self {
            ServerKind::Vanilla => "vanilla",
            ServerKind::Paper => "paper",
            ServerKind::Purpur => "purpur",
            ServerKind::Fabric => "fabric",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ServerKind::Vanilla => "Vanilla",
            ServerKind::Paper => "Paper",
            ServerKind::Purpur => "Purpur",
            ServerKind::Fabric => "Fabric",
        }
    }

    pub fn parse(s: &str) -> VxResult<Self> {
        ServerKind::ALL
            .into_iter()
            .find(|k| k.as_str() == s)
            .ok_or_else(|| VxError::validation("Unknown server kind"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for k in ServerKind::ALL {
            assert_eq!(ServerKind::parse(k.as_str()).unwrap(), k);
        }
    }

    #[test]
    fn unknown_kind_is_a_validation_error() {
        let e = ServerKind::parse("forge").unwrap_err();
        assert_eq!(e.code, "validation");
        assert!(ServerKind::parse("Paper").is_err(), "names are lower case");
    }
}
