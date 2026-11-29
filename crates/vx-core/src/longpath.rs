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

/// The inverse of `extended` for drive and share paths: `canonicalize()` adds the prefix on Windows, Python's
/// `resolve()` does not, and Java and cmd.exe cannot start from a prefixed path.
pub fn simplified(text: &str) -> String {
    match text.strip_prefix(PREFIX) {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => rest.to_string(),
        Some(rest) => match rest.strip_prefix(r"UNC\") {
            Some(share) => format!(r"\\{share}"),
            None => text.to_string(),
        },
        None => text.to_string(),
    }
}

/// Python's `str(path)`: one kind of separator (`\` on Windows), no doubled or trailing ones.
pub fn native(path: &Path) -> String {
    let tidy: PathBuf = path.components().collect();
    tidy.to_string_lossy().into_owned()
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

    #[test]
    fn simplified_undoes_extended() {
        use super::{extended, simplified};
        for plain in [r"C:\a", r"\\server\share\x"] {
            assert_eq!(simplified(&extended(plain)), plain);
            assert_eq!(simplified(plain), plain);
        }
        assert_eq!(simplified(r"\\?\Volume{1}\a"), r"\\?\Volume{1}\a");
    }

    #[test]
    fn native_uses_one_separator() {
        let sep = std::path::MAIN_SEPARATOR;
        let got = super::native(std::path::Path::new("a//b/c/"));
        assert_eq!(got, format!("a{sep}b{sep}c"));
    }
}
