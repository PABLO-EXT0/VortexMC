//! services/health_ranges.py: version numbers and version ranges, the way mods write them. Every answer is
//! Some(true), Some(false) or None ("cannot tell": say nothing, a wrong alarm costs more trust than a missed one).

use regex::Regex;
use serde_json::Value;
use std::cmp::Ordering;
use std::sync::LazyLock;

/// (numbers, pre-release parts: empty = a release)
pub type Version = (Vec<u64>, Vec<String>);
const OPS: [&str; 7] = [">=", "<=", ">", "<", "=", "^", "~"];
static INTERVAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([\[(])\s*([^\[\]()]*?)\s*([\])])").unwrap());
static PRE_SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.\-_]").unwrap());
static WILD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(^|\.)[xX*](\.|$)").unwrap());

fn num_parts(parts: &[&str]) -> Option<Vec<u64>> {
    parts
        .iter()
        .map(|p| {
            (!p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) && p.len() < 10)
                .then(|| p.parse().unwrap())
        })
        .collect()
}

/// 1.21.1 -> ((1,21,1), ()); 1.21-pre1 -> ((1,21), ("pre1")). Anything not shaped like a version: None.
pub fn parse(text: &Value, maven: bool) -> Option<Version> {
    let t = text.as_str()?.trim().trim_start_matches(['v', 'V']);
    let t = t.split('+').next().unwrap_or("");
    let (core, pre) = match t.split_once('-') {
        Some((c, p)) => (c, p),
        None => (t, ""),
    };
    if core.is_empty() {
        return None;
    }
    let nums = num_parts(&core.split('.').collect::<Vec<_>>())?;
    if maven
        && !pre.is_empty()
        && pre
            .split('.')
            .next()
            .is_some_and(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    {
        if let Some(tail) = num_parts(&pre.split('.').collect::<Vec<_>>()) {
            return Some(([nums, tail].concat(), vec![]));
        }
    }
    let pre_parts: Vec<String> = if pre.is_empty() {
        vec![]
    } else {
        PRE_SPLIT
            .split(pre)
            .filter(|p| !p.is_empty())
            .map(String::from)
            .collect()
    };
    Some((nums, pre_parts))
}

pub fn ps(s: &str, maven: bool) -> Option<Version> {
    parse(&Value::String(s.into()), maven)
}

/// -1, 0 or 1. Missing numbers count as zero; a pre-release sorts before its release.
pub fn compare(a: &Version, b: &Version) -> i32 {
    let n = a.0.len().max(b.0.len());
    let pad = |v: &Vec<u64>| {
        let mut x = v.clone();
        x.resize(n, 0);
        x
    };
    let (x, y) = (pad(&a.0), pad(&b.0));
    if x != y {
        return if x < y { -1 } else { 1 };
    }
    if a.1 == b.1 {
        return 0;
    }
    if a.1.is_empty() {
        return 1;
    }
    if b.1.is_empty() {
        return -1;
    }
    match cmp_pre(&a.1, &b.1) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

/// Orders two pre-release part lists the way semver does: digits and letters are compared chunk by chunk, numbers
/// by value (so "pre2" < "pre10"), a number before a word, and a shorter list before a longer one that starts alike.
fn cmp_pre(a: &[String], b: &[String]) -> Ordering {
    let (x, y) = (chunks(a), chunks(b));
    for (p, q) in x.iter().zip(y.iter()) {
        let ord = cmp_chunk(p, q);
        if ord != Ordering::Equal {
            return ord;
        }
    }
    x.len().cmp(&y.len())
}

/// Splits "pre10b" into ["pre", "10", "b"]; parts are already split on `.`, `-` and `_`.
fn chunks(parts: &[String]) -> Vec<&str> {
    let mut out = Vec::new();
    for part in parts {
        let mut start = 0;
        let mut prev_digit: Option<bool> = None;
        for (i, c) in part.char_indices() {
            let d = c.is_ascii_digit();
            if prev_digit.is_some_and(|pd| pd != d) {
                out.push(&part[start..i]);
                start = i;
            }
            prev_digit = Some(d);
        }
        if start < part.len() {
            out.push(&part[start..]);
        }
    }
    out
}

fn cmp_chunk(x: &str, y: &str) -> Ordering {
    let (nx, ny) = (
        x.starts_with(|c: char| c.is_ascii_digit()),
        y.starts_with(|c: char| c.is_ascii_digit()),
    );
    match (nx, ny) {
        (true, true) => {
            let (xt, yt) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
            xt.len().cmp(&yt.len()).then_with(|| xt.cmp(yt))
        }
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => x.cmp(y),
    }
}

/// A plain release number (1.21.1, 26.3). Snapshots and pre-releases are not judged against ranges.
pub fn is_release(text: &Value) -> bool {
    parse(text, false).is_some_and(|v| v.1.is_empty())
}

fn one(pred: &str, version: &Version) -> Option<bool> {
    let pred = pred.trim();
    if pred.is_empty() || pred == "*" {
        return Some(true);
    }
    let op = OPS
        .iter()
        .find(|o| pred.starts_with(**o))
        .copied()
        .unwrap_or("");
    let body = pred[op.len()..].trim().trim_end_matches('-');
    if op.is_empty() && WILD.is_match(body) {
        let head: Vec<&str> = body
            .split('.')
            .filter(|p| !["x", "X", "*"].contains(p))
            .collect();
        let low = if head.is_empty() {
            (vec![0], vec![])
        } else {
            ps(&head.join("."), false)?
        };
        let high = (!head.is_empty()).then(|| {
            let mut h = low.0.clone();
            *h.last_mut().unwrap() += 1;
            (h, vec![])
        });
        return Some(compare(version, &low) >= 0 && high.is_none_or(|h| compare(version, &h) < 0));
    }
    let target = ps(body, false)?;
    let c = compare(version, &target);
    Some(match op {
        "" | "=" => c == 0,
        ">=" => c >= 0,
        ">" => c > 0,
        "<=" => c <= 0,
        "<" => c < 0,
        _ => {
            let keep = if op == "^" { 1 } else { 2 };
            let mut nums = target.0.clone();
            if nums.len() < keep {
                nums.resize(keep, 0)
            }
            let mut high: Vec<u64> = nums[..keep - 1].to_vec();
            high.push(nums[keep - 1] + 1);
            c >= 0 && compare(version, &(high, vec![])) < 0
        }
    })
}

/// Does `version` satisfy a Fabric/Quilt range (a string, or a list of strings where any may match)?
pub fn semver_match(spec: &Value, version: &Value) -> Option<bool> {
    let v = parse(version, false)?;
    let options: Vec<&Value> = match spec {
        Value::Array(a) => a.iter().collect(),
        o => vec![o],
    };
    let mut seen_unknown = false;
    for option in options {
        let s = option.as_str()?;
        let mut answers: Vec<Option<bool>> = s.split_whitespace().map(|p| one(p, &v)).collect();
        if answers.is_empty() {
            answers.push(Some(true))
        }
        if answers.contains(&None) {
            seen_unknown = true
        } else if answers.iter().all(|a| *a == Some(true)) {
            return Some(true);
        }
    }
    if seen_unknown {
        None
    } else {
        Some(false)
    }
}

/// Forge and NeoForge ranges (Maven intervals).
pub fn maven_match(spec: &Value, version: &Value) -> Option<bool> {
    let v = parse(version, true)?;
    let text = match spec {
        Value::String(s) => s.clone(),
        Value::Array(a) => a
            .iter()
            .map(|x| x.as_str().unwrap_or(""))
            .collect::<Vec<_>>()
            .join(","),
        _ => String::new(),
    };
    let text = text.trim();
    if text.is_empty() || text == "*" {
        return Some(true);
    }
    let found: Vec<_> = INTERVAL.captures_iter(text).collect();
    if found.is_empty() {
        // a bare version is a soft "at least this"
        return ps(text, true).map(|low| compare(&v, &low) >= 0);
    }
    for m in found {
        let (open, body, close) = (&m[1], &m[2], &m[3]);
        let (lo, comma, hi) = match body.split_once(',') {
            Some((l, h)) => (l, true, h),
            None => (body, false, ""),
        };
        let low = if lo.trim().is_empty() {
            None
        } else {
            ps(lo, true)
        };
        let high = if hi.trim().is_empty() {
            None
        } else {
            ps(hi, true)
        };
        if (!lo.trim().is_empty() && low.is_none()) || (!hi.trim().is_empty() && high.is_none()) {
            return None;
        }
        if !comma {
            if low.as_ref().is_some_and(|l| compare(&v, l) == 0) {
                return Some(true);
            }
            continue;
        }
        let mut ok = true;
        if let Some(l) = &low {
            ok &= compare(&v, l) > 0 || (open == "[" && compare(&v, l) == 0)
        }
        if let Some(h) = &high {
            ok &= compare(&v, h) < 0 || (close == "]" && compare(&v, h) == 0)
        }
        if ok {
            return Some(true);
        }
    }
    Some(false)
}

/// Range check in the style of the mod's own loader.
pub fn matches(loader: &str, spec: &Value, version: &Value) -> Option<bool> {
    if loader == "forge" || loader == "neoforge" {
        maven_match(spec, version)
    } else {
        semver_match(spec, version)
    }
}

/// A range for people: the text as written, a list joined with 'or'.
pub fn show(spec: &Value) -> String {
    match spec {
        Value::Array(a) => a.iter().map(crate::pys).collect::<Vec<_>>().join(" or "),
        o => crate::pys(o),
    }
}

#[cfg(test)]
mod prerelease_order_tests {
    use super::*;

    fn cmp_str(a: &str, b: &str) -> i32 {
        compare(&ps(a, false).unwrap(), &ps(b, false).unwrap())
    }

    #[test]
    fn numbered_pre_releases_compare_by_value() {
        assert_eq!(cmp_str("1.0-pre2", "1.0-pre10"), -1);
        assert_eq!(cmp_str("1.0-pre10", "1.0-pre2"), 1);
        assert_eq!(cmp_str("1.0-pre2", "1.0-pre2"), 0);
    }

    #[test]
    fn pre_releases_order_before_their_release() {
        assert_eq!(cmp_str("1.0-beta3", "1.0"), -1);
        assert_eq!(cmp_str("1.0-rc1", "1.0"), -1);
        assert_eq!(cmp_str("1.0-alpha.9", "1.0-beta.1"), -1);
        assert_eq!(cmp_str("1.0-beta3", "1.0-rc1"), -1);
        assert_eq!(cmp_str("1.0-rc1", "1.0-beta3"), 1);
    }
}
