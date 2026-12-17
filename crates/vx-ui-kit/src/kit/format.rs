//! components/format.js: numbers, sizes and dates for people. The JS goes through `Intl`; without ICU the grouping and
//! decimal separators come from a small table (same families as `i18n::format_number`), dates are English month names
//! for `en*` and day.month.year numerals elsewhere (logged in Decisions.md). The clock is injected: callers pass
//! the local civil time.

use vx_ui_base::i18n::{format_number, locale, t_with};

fn decimal_sep(loc: &str) -> &'static str {
    match loc.split(['-', '_']).next().unwrap_or("") {
        "en" | "ja" | "zh" | "ko" | "he" | "th" => ".",
        _ => ",",
    }
}

/// `formatNumber(n, { maximumFractionDigits })` for a fractional value (no trailing zeros, like Intl).
pub fn number_in(loc: &str, v: f64, max_frac: usize) -> String {
    let neg = v < 0.0;
    let scale = 10f64.powi(max_frac as i32);
    // Intl rounds half away from zero; `{:.n}` rounds half to even.
    let s = format!("{:.*}", max_frac, (v.abs() * scale).round() / scale);
    let (int, frac) = s.split_once('.').unwrap_or((&s, ""));
    let frac = frac.trim_end_matches('0');
    let mut out = format_number(int.parse().unwrap_or(0), loc);
    if !frac.is_empty() {
        out.push_str(decimal_sep(loc));
        out.push_str(frac);
    }
    if neg && out != "0" {
        out.insert(0, '-');
    }
    out
}

pub fn format_number_f(v: f64, max_frac: usize) -> String {
    number_in(&locale(), v, max_frac)
}

pub fn format_percent(share: f64) -> String {
    format!("{}%", number_in(&locale(), (share * 100.0).round(), 0))
}

/// `notation: 'compact'`: 1.2K, 3.4M, 5B (English letters; Intl localises them, this build does not).
pub fn format_compact(n: f64) -> String {
    let (div, suffix) = match n.abs() {
        a if a >= 1e12 => (1e12, "T"),
        a if a >= 1e9 => (1e9, "B"),
        a if a >= 1e6 => (1e6, "M"),
        a if a >= 1e3 => (1e3, "K"),
        _ => (1.0, ""),
    };
    format!("{}{suffix}", number_in(&locale(), n / div, 1))
}

const UNITS: [&str; 5] = ["byte", "kB", "MB", "GB", "TB"];

fn bytes_text(loc: &str, n: f64) -> String {
    let (mut v, mut u) = (n.max(0.0), 0);
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    let frac = if u == 0 || v >= 100.0 { 0 } else { 1 };
    let unit = if u == 0 { "byte" } else { UNITS[u] };
    format!("{} {unit}", number_in(loc, v, frac))
}

/// `exact: false` reads "at least 12 MB".
pub fn format_bytes(n: f64, exact: bool) -> String {
    let text = bytes_text(&locale(), if n.is_finite() { n } else { 0.0 });
    if exact {
        text
    } else {
        t_with("format.at_least", &[("size", &text)])
    }
}

/// Megabytes as a person says them: 512 MB, 2.5 GB.
pub fn format_memory(mb: f64) -> String {
    let (v, u) = if mb >= 1024.0 {
        (mb / 1024.0, "GB")
    } else {
        (mb, "MB")
    };
    format!("{} {u}", number_in(&locale(), v, 1))
}

/// Local civil time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Civil {
    pub y: i32,
    pub m: u32,
    pub d: u32,
    pub hh: u32,
    pub mm: u32,
}

/// Unix seconds plus the zone offset in seconds to local civil time (days-from-civil algorithm).
pub fn civil_from_unix(secs: i64, offset: i64) -> Civil {
    let s = secs + offset;
    let days = s.div_euclid(86400);
    let rem = s.rem_euclid(86400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = (yoe + era * 400 + i64::from(m <= 2)) as i32;
    Civil {
        y,
        m,
        d,
        hh: (rem / 3600) as u32,
        mm: (rem % 3600 / 60) as u32,
    }
}

fn day_number(c: Civil) -> i64 {
    let y = i64::from(c.y) - i64::from(c.m <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if c.m > 2 { c.m - 3 } else { c.m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + i64::from(c.d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub fn format_date_in(loc: &str, c: Civil) -> String {
    if loc.starts_with("en") {
        format!("{} {}, {}", MONTHS[(c.m as usize - 1) % 12], c.d, c.y)
    } else {
        format!("{:02}.{:02}.{}", c.d, c.m, c.y)
    }
}

pub fn format_time(c: Civil) -> String {
    format!("{:02}:{:02}", c.hh, c.mm)
}

/// "Today, 14:05", "Yesterday", "Mar 12, 2026". `lower` for the middle of a sentence. 0 seconds = never.
pub fn format_when(seconds: i64, now: i64, offset: i64, lower: bool) -> String {
    let form = if lower { "mid" } else { "start" };
    if seconds == 0 {
        return vx_ui_base::i18n::t(&format!("format.never_{form}"));
    }
    let (d, n) = (
        civil_from_unix(seconds, offset),
        civil_from_unix(now, offset),
    );
    match day_number(n) - day_number(d) {
        0 => t_with(
            &format!("format.today_{form}"),
            &[("time", &format_time(d))],
        ),
        1 => vx_ui_base::i18n::t(&format!("format.yesterday_{form}")),
        _ => format_date_in(&locale(), d),
    }
}

/// "just now", "5 min. ago", "3 hr. ago", "2 days ago"; older than 30 days the date; 0 gives "".
pub fn time_ago(seconds: i64, now: i64, offset: i64) -> String {
    if seconds == 0 {
        return String::new();
    }
    let s = (now - seconds).max(0);
    let rel = |n: i64, unit: &str| {
        if locale().starts_with("en") {
            let plural = if unit == "day" && n != 1 {
                "days"
            } else {
                unit
            };
            format!("{n} {plural} ago")
        } else {
            format!("-{n} {unit}")
        }
    };
    match s {
        0..=59 => vx_ui_base::i18n::t("format.just_now"),
        60..=3599 => rel(s / 60, "min."),
        3600..=86_399 => rel(s / 3600, "hr."),
        86_400..=2_591_999 => rel(s / 86_400, "day"),
        _ => format_date_in(&locale(), civil_from_unix(seconds, offset)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_scale_and_digits() {
        assert_eq!(bytes_text("en", 0.0), "0 byte");
        assert_eq!(bytes_text("en", 1023.0), "1,023 byte");
        assert_eq!(bytes_text("en", 1536.0), "1.5 kB");
        assert_eq!(bytes_text("en", 12.0 * 1048576.0), "12 MB");
        assert_eq!(bytes_text("en", 150.0 * 1048576.0), "150 MB");
        assert_eq!(bytes_text("en", 2.25 * 1073741824.0), "2.3 GB");
        assert_eq!(bytes_text("de", 1536.0), "1,5 kB");
        assert_eq!(bytes_text("en", -5.0), "0 byte");
        assert_eq!(bytes_text("en", 5.0 * 1024f64.powi(5)), "5,120 TB");
    }

    #[test]
    fn at_least_wraps_the_size() {
        vx_ui_base::i18n::set_locale("en");
        assert_eq!(format_bytes(12.0 * 1048576.0, false), "at least 12 MB");
        assert_eq!(format_bytes(f64::NAN, true), "0 byte");
    }

    #[test]
    fn memory_switches_to_gb_at_1024() {
        vx_ui_base::i18n::set_locale("en");
        assert_eq!(format_memory(512.0), "512 MB");
        assert_eq!(format_memory(2560.0), "2.5 GB");
        assert_eq!(format_memory(1024.0), "1 GB");
    }

    #[test]
    fn number_trims_zeros_and_groups() {
        assert_eq!(number_in("en", 1234567.891, 1), "1,234,567.9");
        assert_eq!(number_in("en", 2.0, 2), "2");
        assert_eq!(number_in("fr", 1234.5, 1), "1\u{a0}234,5");
        assert_eq!(number_in("en", -0.04, 1), "0");
    }

    #[test]
    fn compact_and_percent() {
        vx_ui_base::i18n::set_locale("en");
        assert_eq!(format_compact(950.0), "950");
        assert_eq!(format_compact(1234.0), "1.2K");
        assert_eq!(format_compact(3_400_000.0), "3.4M");
        assert_eq!(format_percent(0.456), "46%");
    }

    #[test]
    fn civil_roundtrip_known_dates() {
        let c = civil_from_unix(1_773_320_700, 0); // 2026-03-12 12:45:00 UTC
        assert_eq!((c.y, c.m, c.d, c.hh, c.mm), (2026, 3, 12, 13, 5));
        let c = civil_from_unix(0, 3600);
        assert_eq!((c.y, c.m, c.d, c.hh), (1970, 1, 1, 1));
        let c = civil_from_unix(951_782_400, 0); // 2000-02-29
        assert_eq!((c.y, c.m, c.d), (2000, 2, 29));
        assert_eq!(day_number(civil_from_unix(86400 * 365, 0)), 365);
    }

    #[test]
    fn when_today_yesterday_date_never() {
        vx_ui_base::i18n::set_locale("en");
        let now = 1_773_320_700;
        assert_eq!(format_when(0, now, 0, false), "Never");
        assert_eq!(format_when(0, now, 0, true), "never");
        assert_eq!(format_when(now - 600, now, 0, false), "Today, 12:55");
        assert_eq!(format_when(now - 600, now, 0, true), "today, 12:55");
        assert_eq!(format_when(now - 86400, now, 0, false), "Yesterday");
        assert_eq!(format_when(now - 86400 * 5, now, 0, false), "Mar 7, 2026");
        // the same instant is a different day in another zone
        assert_eq!(
            format_when(now - 3600, now, 12 * 3600, false),
            "Today, 00:05"
        );
        assert_eq!(
            format_when(now - 13 * 3600, now, 12 * 3600, false),
            "Yesterday"
        );
    }

    #[test]
    fn time_ago_buckets() {
        vx_ui_base::i18n::set_locale("en");
        let now = 10_000_000;
        assert_eq!(time_ago(0, now, 0), "");
        assert_eq!(time_ago(now - 30, now, 0), "just now");
        assert_eq!(time_ago(now + 30, now, 0), "just now");
        assert_eq!(time_ago(now - 300, now, 0), "5 min. ago");
        assert_eq!(time_ago(now - 3 * 3600, now, 0), "3 hr. ago");
        assert_eq!(time_ago(now - 2 * 86400, now, 0), "2 days ago");
        assert_eq!(time_ago(now - 86400, now, 0), "1 day ago");
        assert!(time_ago(now - 40 * 86400, now, 0).contains(", 1970"));
    }
}
