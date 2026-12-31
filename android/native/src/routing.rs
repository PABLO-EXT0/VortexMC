//! Translate a stored loader into a launch plan without exposing engine selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Java,
    Horizon,
}

pub fn route(loader: &str) -> Option<Engine> {
    match loader.trim().to_ascii_lowercase().as_str() {
        "horizon" => Some(Engine::Horizon),
        "vanilla" | "fabric" | "quilt" | "forge" | "neoforge" => Some(Engine::Java),
        _ => None,
    }
}

pub fn validate(name: &str, loader: &str, version: &str) -> Result<(), &'static str> {
    if name.is_empty()
        || name.chars().count() > 64
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, '/' | '\\'))
        || matches!(name, "." | "..")
    {
        return Err("Use a name of 1–64 characters without path separators.");
    }
    if !matches!(loader, "fabric" | "quilt" | "vanilla" | "horizon") {
        return Err("Choose Vanilla, Fabric, Quilt or Horizon.");
    }
    if version.is_empty()
        || version.len() > 64
        || !version
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-+".contains(&c))
        || version.starts_with('.')
    {
        return Err("Enter a Minecraft version such as 1.21.1.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn routes_by_metadata() {
        assert_eq!(route("Horizon"), Some(Engine::Horizon));
        for kind in ["Fabric", "Vanilla", "Forge", "NeoForge", "Quilt"] {
            assert_eq!(route(kind), Some(Engine::Java));
        }
        assert_eq!(route("unknown"), None);
    }
    #[test]
    fn accepts_supported_local_profiles() {
        for kind in ["vanilla", "fabric", "quilt", "horizon"] {
            assert!(validate("Test world", kind, "1.21.1").is_ok());
        }
    }
    #[test]
    fn rejects_invalid_profiles() {
        for name in ["", "..", "a/b", "a\\b", "bad\nname"] {
            assert!(validate(name, "fabric", "1.21.1").is_err());
        }
        for version in ["", "../a", "/system", "..", "x y"] {
            assert!(validate("World", "vanilla", version).is_err());
        }
        assert!(validate("World", "unknown", "1.21").is_err());
    }
}
