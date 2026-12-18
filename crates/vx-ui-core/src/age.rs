//! Relative ages shown in the UI. Every page formats through these two functions.

/// Rows, panels and details: "Just now", "12 min ago", "3 hr ago", "Yesterday", "3 days ago",
/// "1 week ago", "2 weeks ago".
pub fn relative_age(seconds: u64) -> String {
    let minutes = seconds / 60;
    let hours = minutes / 60;
    let days = hours / 24;
    if minutes == 0 {
        "Just now".into()
    } else if hours == 0 {
        format!("{minutes} min ago")
    } else if days == 0 {
        format!("{hours} hr ago")
    } else if days == 1 {
        "Yesterday".into()
    } else if days < 7 {
        format!("{days} days ago")
    } else {
        let weeks = days / 7;
        format!("{weeks} week{} ago", if weeks == 1 { "" } else { "s" })
    }
}

/// Cards with a tight meta line (Discover): "just now", "12m ago", "3h ago", "3d ago", "2w ago".
pub fn relative_age_compact(seconds: u64) -> String {
    match seconds {
        0..=59 => "just now".into(),
        60..=3_599 => format!("{}m ago", seconds / 60),
        3_600..=86_399 => format!("{}h ago", seconds / 3_600),
        86_400..=604_799 => format!("{}d ago", seconds / 86_400),
        _ => format!("{}w ago", seconds / 604_800),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_form_buckets() {
        assert_eq!(relative_age(59), "Just now");
        assert_eq!(relative_age(60), "1 min ago");
        assert_eq!(relative_age(3_599), "59 min ago");
        assert_eq!(relative_age(3_600), "1 hr ago");
        assert_eq!(relative_age(86_399), "23 hr ago");
        assert_eq!(relative_age(86_400), "Yesterday");
        assert_eq!(relative_age(3 * 86_400), "3 days ago");
        assert_eq!(relative_age(604_800), "1 week ago");
        assert_eq!(relative_age(1_209_600), "2 weeks ago");
    }

    #[test]
    fn compact_buckets() {
        assert_eq!(relative_age_compact(0), "just now");
        assert_eq!(relative_age_compact(7_200), "2h ago");
        assert_eq!(relative_age_compact(3 * 86_400), "3d ago");
        assert_eq!(relative_age_compact(14 * 86_400), "2w ago");
    }
}
