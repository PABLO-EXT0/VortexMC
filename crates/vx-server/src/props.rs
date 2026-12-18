//! server.properties: read one value, and merge updates into an existing file without losing its comments, order or
//! keys we do not know (Minecraft fills in the rest on first start).

/// The raw value of `key`, if the file sets it. The last setting wins, as Java's Properties does.
pub fn get(text: &str, key: &str) -> Option<String> {
    text.lines()
        .filter_map(split)
        .rfind(|(k, _)| *k == key)
        .map(|(_, v)| v.to_string())
}

/// `key` and its raw value for a setting line; None for comments, blank lines and lines without a key.
fn split(line: &str) -> Option<(&str, &str)> {
    let t = line.trim_start();
    if t.is_empty() || t.starts_with('#') || t.starts_with('!') {
        return None;
    }
    let idx = t.find(['=', ':', ' ', '\t']).unwrap_or(t.len());
    let key = t[..idx].trim_end();
    if key.is_empty() {
        return None;
    }
    let rest = t[idx..].trim_start();
    let value = match rest.strip_prefix(['=', ':']) {
        Some(v) => v.trim_start(),
        None => rest,
    };
    Some((key, value))
}

/// Set `updates` in `existing`: a key already there is rewritten where it stands, a new key is appended in the order
/// given. Every other line is kept byte for byte.
pub fn merge(existing: &str, updates: &[(&str, String)]) -> String {
    let mut done = vec![false; updates.len()];
    let mut out: Vec<String> = Vec::new();
    for line in existing.lines() {
        let found = split(line).and_then(|(k, _)| updates.iter().position(|(u, _)| *u == k));
        match found {
            Some(i) => {
                // a repeated key is dropped, so the file keeps one setting per key
                if !done[i] {
                    out.push(format!("{}={}", updates[i].0, updates[i].1));
                    done[i] = true;
                }
            }
            None => out.push(line.to_string()),
        }
    }
    for (i, (k, v)) in updates.iter().enumerate() {
        if !done[i] {
            out.push(format!("{k}={v}"));
        }
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

/// A value as Java's Properties reads it back: backslashes are escaped. Control characters must be rejected first.
pub fn escape(value: &str) -> String {
    value.replace('\\', "\\\\")
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "#Minecraft server properties\n#Sun Jan 01\nallow-flight=false\nmotd=A Minecraft Server\nserver-port = 25565\nonline-mode:true\n\n! legacy comment\nmax-players=20\n";

    #[test]
    fn reads_values_with_all_separators() {
        assert_eq!(get(FILE, "server-port").as_deref(), Some("25565"));
        assert_eq!(get(FILE, "online-mode").as_deref(), Some("true"));
        assert_eq!(get(FILE, "motd").as_deref(), Some("A Minecraft Server"));
        assert_eq!(get(FILE, "missing"), None);
        assert_eq!(get("a=1\na=2\n", "a").as_deref(), Some("2"));
    }

    #[test]
    fn comments_are_not_settings() {
        assert_eq!(get("#port=1\n", "port"), None);
        assert_eq!(get("! port=1\n", "port"), None);
    }

    #[test]
    fn merge_rewrites_in_place_and_keeps_the_rest() {
        let out = merge(
            FILE,
            &[
                ("server-port", "25566".into()),
                ("online-mode", "false".into()),
            ],
        );
        assert_eq!(
            out,
            "#Minecraft server properties\n#Sun Jan 01\nallow-flight=false\nmotd=A Minecraft Server\nserver-port=25566\nonline-mode=false\n\n! legacy comment\nmax-players=20\n"
        );
    }

    #[test]
    fn merge_appends_new_keys_in_order() {
        let out = merge(
            "motd=x\n",
            &[
                ("server-port", "25565".into()),
                ("max-players", "10".into()),
            ],
        );
        assert_eq!(out, "motd=x\nserver-port=25565\nmax-players=10\n");
    }

    #[test]
    fn merge_into_nothing_writes_only_the_updates() {
        assert_eq!(
            merge("", &[("online-mode", "false".into())]),
            "online-mode=false\n"
        );
    }

    #[test]
    fn merge_twice_is_stable_and_keeps_one_line_per_key() {
        let once = merge(
            "online-mode=true\nonline-mode=true\n",
            &[("online-mode", "false".into())],
        );
        assert_eq!(once, "online-mode=false\n");
        let twice = merge(&once, &[("online-mode", "false".into())]);
        assert_eq!(twice, once);
    }

    #[test]
    fn escape_doubles_backslashes_only() {
        assert_eq!(escape(r"a\b"), r"a\\b");
        assert_eq!(escape("Hi: there=x"), "Hi: there=x");
    }
}
