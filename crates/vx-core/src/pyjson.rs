//! `json.dumps` exactly as Python writes it, so files written by Rust are byte-identical to Python's.
//!
//! Python defaults: `ensure_ascii=True` (every non-ASCII character and DEL become `\uXXXX`, astral ones as surrogate
//! pairs), separators `", "` / `": "` (or `","` / `": "` with `indent`), floats as `repr()`. Key order is the map's
//! order (serde_json is built with `preserve_order`, so it is insertion order like a Python dict).

use serde_json::Value;

#[derive(Clone, Copy)]
pub enum Style {
    /// `json.dumps(x)`
    Default,
    /// `json.dumps(x, separators=(",", ":"))`
    Compact,
    /// `json.dumps(x, indent=n)`
    Indent(usize),
}

pub fn dumps(v: &Value, style: Style) -> String {
    let mut out = String::new();
    write(&mut out, v, style, 0, true);
    out
}

/// `json.dumps(v, indent=2)`: what fsutil.write_json writes.
pub fn dumps_indent2(v: &Value) -> String {
    dumps(v, Style::Indent(2))
}

/// `json.dumps(v, ensure_ascii=False, ...)`, used by a few writers (ledger, exports).
pub fn dumps_unicode(v: &Value, style: Style) -> String {
    let mut out = String::new();
    write(&mut out, v, style, 0, false);
    out
}

fn write(out: &mut String, v: &Value, style: Style, level: usize, ascii: bool) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                out.push_str(&i.to_string())
            } else if let Some(u) = n.as_u64() {
                out.push_str(&u.to_string())
            } else {
                out.push_str(&float_repr(n.as_f64().unwrap_or(0.0)))
            }
        }
        Value::String(s) => string(out, s, ascii),
        Value::Array(a) => {
            if a.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (i, item) in a.iter().enumerate() {
                sep(out, style, level + 1, i == 0);
                write(out, item, style, level + 1, ascii);
            }
            close(out, style, level);
            out.push(']');
        }
        Value::Object(m) => {
            if m.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            for (i, (k, item)) in m.iter().enumerate() {
                sep(out, style, level + 1, i == 0);
                string(out, k, ascii);
                out.push_str(if matches!(style, Style::Compact) {
                    ":"
                } else {
                    ": "
                });
                write(out, item, style, level + 1, ascii);
            }
            close(out, style, level);
            out.push('}');
        }
    }
}

fn sep(out: &mut String, style: Style, level: usize, first: bool) {
    match style {
        Style::Indent(n) => {
            if !first {
                out.push(',');
            }
            out.push('\n');
            out.push_str(&" ".repeat(n * level));
        }
        Style::Default if !first => out.push_str(", "),
        Style::Compact if !first => out.push(','),
        _ => {}
    }
}

fn close(out: &mut String, style: Style, level: usize) {
    if let Style::Indent(n) = style {
        out.push('\n');
        out.push_str(&" ".repeat(n * level));
    }
}

fn string(out: &mut String, s: &str, ascii: bool) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c if ascii && (c as u32) >= 0x7f => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{:04x}", unit));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Python's `repr(float)`: the shortest digits that round-trip, fixed notation for 1e-4 <= |x| < 1e16, else
/// `d.ddde+XX`.
pub fn float_repr(f: f64) -> String {
    if f.is_nan() {
        return "NaN".into();
    }
    if f.is_infinite() {
        return if f > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    let sign = if f.is_sign_negative() { "-" } else { "" };
    let sci = format!("{:e}", f.abs()); // shortest round-trip digits, e.g. "1.2345e3"
    let (mant, exp) = sci.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let digits = if digits.chars().all(|c| c == '0') {
        "0".to_string()
    } else {
        digits
    };
    let decpt = if digits == "0" { 1 } else { exp + 1 };
    if (-4 < decpt) && decpt <= 16 {
        let n = digits.len() as i32;
        let s = if decpt <= 0 {
            format!("0.{}{}", "0".repeat((-decpt) as usize), digits)
        } else if decpt >= n {
            format!("{}{}.0", digits, "0".repeat((decpt - n) as usize))
        } else {
            format!(
                "{}.{}",
                &digits[..decpt as usize],
                &digits[decpt as usize..]
            )
        };
        format!("{sign}{s}")
    } else {
        let e = decpt - 1;
        let m = if digits.len() > 1 {
            format!("{}.{}", &digits[..1], &digits[1..])
        } else {
            digits.clone()
        };
        format!("{sign}{m}e{}{:02}", if e < 0 { "-" } else { "+" }, e.abs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn floats_like_python() {
        for (f, want) in [
            (1.0, "1.0"),
            (0.1, "0.1"),
            (1e16, "1e+16"),
            (1e15, "1000000000000000.0"),
            (0.0001, "0.0001"),
            (0.00001, "1e-05"),
            (-0.0, "-0.0"),
            (123.456, "123.456"),
            (1.5e-10, "1.5e-10"),
            (1.7976931348623157e308, "1.7976931348623157e+308"),
            (1763068800.1, "1763068800.1"),
        ] {
            assert_eq!(float_repr(f), want, "{f}");
        }
    }

    #[test]
    fn layout_like_python() {
        let v = json!({"a": [1, {"b": "é😀\u{7f}"}], "c": {}, "d": []});
        assert_eq!(
            dumps(&v, Style::Indent(2)),
            "{\n  \"a\": [\n    1,\n    {\n      \"b\": \"\\u00e9\\ud83d\\ude00\\u007f\"\n    }\n  ],\n  \"c\": {},\n  \"d\": []\n}"
        );
        assert_eq!(
            dumps(&json!({"a": 1, "b": [1, 2]}), Style::Default),
            "{\"a\": 1, \"b\": [1, 2]}"
        );
        assert_eq!(
            dumps(&json!({"a": 1, "b": [1, 2]}), Style::Compact),
            "{\"a\":1,\"b\":[1,2]}"
        );
    }
}
