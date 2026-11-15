//! components/palette_match.js: subsequence scoring for the command palette. 0 = no match; larger = better.

fn norm(s: &str) -> String {
    // palette_match.js: lower-case, NFKD, then drop the combining marks U+0300..U+036F. (Letters with no
    // decomposition, like "ł", stay as they are, in the JS too.)
    let n = icu_normalizer::DecomposingNormalizerBorrowed::new_nfkd();
    n.normalize(&s.to_lowercase())
        .chars()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .collect()
}

fn is_start(t: &[char], i: usize) -> bool {
    i == 0 || matches!(t[i - 1], c if c.is_whitespace() || "-_./·:".contains(c))
}

fn find(t: &[char], from: usize, c: char) -> Option<usize> {
    t.get(from..)?
        .iter()
        .position(|&x| x == c)
        .map(|p| p + from)
}

pub fn score(query: &str, text: &str) -> u32 {
    let q = norm(query).split_whitespace().collect::<Vec<_>>().join(" ");
    let t: Vec<char> = norm(text).chars().collect();
    let tl = t.len() as u32;
    if q.is_empty() {
        return 1;
    }
    let qc: Vec<char> = q.chars().collect();
    if t == qc {
        return 1000;
    }
    if t.starts_with(&qc) {
        return 800 - tl.min(100);
    }
    if let Some(at) = t.windows(qc.len()).position(|w| w == qc.as_slice()) {
        return (if is_start(&t, at) { 600 } else { 400 }) - (at as u32).min(100);
    }
    let (mut ti, mut s, mut run) = (0usize, 0u32, 0u32);
    for &c in qc.iter().filter(|&&c| c != ' ') {
        let Some(found) = find(&t, ti, c) else {
            return 0;
        };
        run = if found == ti { run + 1 } else { 0 };
        s += 10 + run * 6 + if is_start(&t, found) { 12 } else { 0 };
        ti = found + 1;
    }
    1.max(s.min(300).saturating_sub(ti as u32 / 4))
}

pub struct Item {
    pub group: String,
    pub label: String,
    pub keywords: String,
}

/// Indexes of `items` best first; empty query keeps order; ties keep order.
pub fn rank(items: &[Item], query: &str, limit: usize) -> Vec<usize> {
    if query.trim().is_empty() {
        return (0..items.len().min(limit)).collect();
    }
    let mut hits: Vec<(usize, f64)> = items
        .iter()
        .enumerate()
        .map(|(i, it)| {
            let s = (score(query, &it.label) as f64)
                .max(score(query, &it.keywords) as f64 * 0.8)
                .max(score(query, &format!("{} {}", it.group, it.label)) as f64 * 0.6);
            (i, s)
        })
        .filter(|x| x.1 > 0.0)
        .collect();
    hits.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap().then(a.0.cmp(&b.0)));
    hits.into_iter().take(limit).map(|x| x.0).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn accents_fold_like_nfkd() {
        assert!(score("zlutoucky", "Žluťoučký kůň") > 0);
        assert!(
            score("zolw", "Żółw") == 0,
            "ł has no decomposition: same as the JS"
        );
        assert!(score("lodz", "Łódź") == 0);
        assert!(score("odz", "Łódź") > 0);
        assert!(score("cafe", "Café") > 0 && score("ﬁle", "file") > 0);
    }

    use super::*;

    #[test]
    fn tiers() {
        assert_eq!(score("", "x"), 1);
        assert_eq!(score("Settings", "settings"), 1000);
        assert_eq!(score("set", "settings"), 800 - 8);
        assert_eq!(score("ting", "settings"), 400 - 3);
        assert_eq!(score("set", "open settings"), 600 - 5);
        assert_eq!(score("zzz", "settings"), 0);
        assert!(score("stg", "settings") > 0);
        assert_eq!(score("cafe", "Café"), 1000);
    }

    #[test]
    fn rank_orders_and_limits() {
        let it = |g: &str, l: &str| Item {
            group: g.into(),
            label: l.into(),
            keywords: String::new(),
        };
        let items = [it("Go", "Open mods"), it("Go", "Mods"), it("Go", "Home")];
        assert_eq!(rank(&items, "mods", 50), vec![1, 0]);
        assert_eq!(rank(&items, "", 2), vec![0, 1]);
        assert_eq!(rank(&items, "  ", 50), vec![0, 1, 2]);
    }
}
