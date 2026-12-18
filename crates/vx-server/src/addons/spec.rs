//! Which add-ons a server kind takes: the folder they go in, the Modrinth project type and loader facets.

use crate::kind::ServerKind;
use vx_core::{VxError, VxResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddonSpec {
    /// The folder inside the server folder: "mods" or "plugins".
    pub folder: &'static str,
    /// The Modrinth project_type: "mod" or "plugin".
    pub project_type: &'static str,
    /// Loader names a version must have (any of them).
    pub loaders: &'static [&'static str],
    /// Only projects whose server_side is not "unsupported" run on a server (Fabric mods can be client-only).
    pub require_server_side: bool,
}

pub fn spec_for(kind: ServerKind) -> VxResult<AddonSpec> {
    match kind {
        ServerKind::Fabric => Ok(AddonSpec {
            folder: "mods",
            project_type: "mod",
            loaders: &["fabric"],
            require_server_side: true,
        }),
        ServerKind::Paper => Ok(AddonSpec {
            folder: "plugins",
            project_type: "plugin",
            loaders: &["paper", "spigot", "bukkit"],
            require_server_side: false,
        }),
        ServerKind::Purpur => Ok(AddonSpec {
            folder: "plugins",
            project_type: "plugin",
            loaders: &["purpur", "paper", "spigot", "bukkit"],
            require_server_side: false,
        }),
        ServerKind::Vanilla => Err(VxError::validation(
            "Vanilla servers don't support mods or plugins",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_has_its_folder_and_facets() {
        let f = spec_for(ServerKind::Fabric).unwrap();
        assert_eq!(
            (f.folder, f.project_type, f.loaders),
            ("mods", "mod", &["fabric"][..])
        );
        assert!(f.require_server_side);
        let p = spec_for(ServerKind::Paper).unwrap();
        assert_eq!(p.folder, "plugins");
        assert_eq!(p.loaders, &["paper", "spigot", "bukkit"][..]);
        let u = spec_for(ServerKind::Purpur).unwrap();
        assert_eq!(u.loaders, &["purpur", "paper", "spigot", "bukkit"][..]);
    }

    #[test]
    fn vanilla_takes_no_add_ons() {
        let e = spec_for(ServerKind::Vanilla).unwrap_err();
        assert_eq!(e.code, "validation");
        assert_eq!(e.message, "Vanilla servers don't support mods or plugins");
    }
}
