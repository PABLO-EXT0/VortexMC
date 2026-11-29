//! Windows refuses paths over 260 characters unless they carry the `\\?\` prefix (core/longpath.py).

use std::path::{Path, PathBuf};

pub const PREFIX: &str = r"\\?\";

/// The `\\?\` form of an absolute Windows path string; anything already prefixed is returned as it is.
pub fn extended(text: &str) -> String {
    if text.starts_with(PREFIX) {
        text.to_string()
    } else if let Some(rest) = text.strip_prefix(r"\\") {
        format!(r"{PREFIX}UNC\{rest}")
    } else {
        format!("{PREFIX}{text}")
    }
}

/// `path` made safe for deep trees on Windows; unchanged on other systems.
pub fn long_path(path: &Path) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(extended(&crate::security::resolve(path).to_string_lossy()))
    } else {
        path.to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn extended_forms() {
        use super::extended;
        assert_eq!(extended(r"C:\a"), r"\\?\C:\a");
        assert_eq!(extended(r"\\server\share\x"), r"\\?\UNC\server\share\x");
        assert_eq!(extended(r"\\?\C:\a"), r"\\?\C:\a");
    }
}
