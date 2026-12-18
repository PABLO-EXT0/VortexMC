//! eula.txt. The launcher writes it only when the person accepts the Minecraft EULA on create; it never accepts for them.

pub const FILE: &str = "eula.txt";

/// The file Minecraft reads, with `eula=true` for an accepted EULA.
pub fn text(accepted: bool) -> String {
    format!(
        "#By changing the setting below to TRUE you are indicating your agreement to our EULA (https://aka.ms/MinecraftEULA).\neula={accepted}\n"
    )
}

/// Does this file accept the EULA?
pub fn is_accepted(text: &str) -> bool {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .any(|l| l.eq_ignore_ascii_case("eula=true"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepted_text_round_trips() {
        assert!(text(true).contains("\neula=true\n"));
        assert!(is_accepted(&text(true)));
    }

    #[test]
    fn declined_text_does_not_accept() {
        assert!(!is_accepted(&text(false)));
        assert!(!is_accepted("#eula=true\n"), "a comment is not a setting");
        assert!(is_accepted("EULA=TRUE\n"));
        assert!(!is_accepted(""));
    }
}
