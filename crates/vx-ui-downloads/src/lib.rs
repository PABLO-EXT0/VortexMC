//! Controller and view-model crate for the Downloads route.
//!
//! The header's download icon reads two pure helpers from here: the ring fraction while transfers run, and the
//! names that count as downloads when a task finishes.

pub const ROUTE_ID: &str = "downloads";
pub const ROUTE_TITLE: &str = "Downloads";

/// Task names that are downloads (the same prefixes the notifications feed uses), so the header pulses for them.
pub fn is_download(name: &str) -> bool {
    [
        "Installing",
        "Adding",
        "Downloading",
        "Setting up",
        "Changing version",
        "Preparing Horizon",
        "Reinstalling",
    ]
    .iter()
    .any(|p| name.starts_with(p))
        || name
            .strip_prefix("Updating ")
            .is_some_and(|rest| !rest.starts_with("VortexMC"))
}

/// Header ring value for the running downloads: the mean progress (0..1), or -1 when none is running.
/// A running download without a known progress counts as 0. Out-of-range values are clamped.
pub fn ring_fraction(running: &[Option<f64>]) -> f32 {
    if running.is_empty() {
        return -1.0;
    }
    let sum: f64 = running
        .iter()
        .map(|p| p.unwrap_or(0.0).clamp(0.0, 1.0))
        .sum();
    (sum / running.len() as f64) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_names_match_the_notification_feed() {
        assert!(is_download("Downloading Paper 1.21"));
        assert!(is_download("Installing Sodium"));
        assert!(is_download("Updating Lithium"));
        assert!(!is_download("Updating VortexMC"));
        assert!(!is_download("Starting server"));
    }

    #[test]
    fn ring_is_hidden_without_transfers() {
        assert_eq!(ring_fraction(&[]), -1.0);
    }

    #[test]
    fn ring_is_the_mean_of_known_progress() {
        assert_eq!(ring_fraction(&[Some(0.5)]), 0.5);
        assert_eq!(ring_fraction(&[Some(0.25), Some(0.75)]), 0.5);
    }

    #[test]
    fn unknown_progress_counts_as_zero_and_values_are_clamped() {
        assert_eq!(ring_fraction(&[None]), 0.0);
        assert_eq!(ring_fraction(&[Some(1.0), None]), 0.5);
        assert_eq!(ring_fraction(&[Some(3.0)]), 1.0);
        assert_eq!(ring_fraction(&[Some(-2.0)]), 0.0);
    }
}
