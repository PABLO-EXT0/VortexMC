//! The CHANGELOG.md section of one version (packaging/release_notes.py `section`): the release body and update.json notes.

/// The lines under `## [<version>]` up to the next `## ` heading, trimmed; empty when the version has no section.
pub fn section(text: &str, version: &str) -> String {
    let head = format!("## [{version}]");
    let (mut lines, mut inside) = (Vec::new(), false);
    for line in text.lines() {
        let is_head = line
            .strip_prefix(&head)
            .is_some_and(|r| r.is_empty() || r.starts_with(char::is_whitespace));
        if is_head {
            inside = true;
            continue;
        }
        if inside && line.starts_with("## ") {
            break;
        }
        if inside {
            lines.push(line);
        }
    }
    lines.join("\n").trim().to_string()
}
