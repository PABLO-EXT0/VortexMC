//! Controller and view-model crate for the Notifications route.
//!
//! The header bell wiggles when a notification arrives. `Arrivals` decides that from the unread count of each
//! feed update: a count that rises is an arrival, and the first update (the load at startup) is not.

pub const ROUTE_ID: &str = "notifications";
pub const ROUTE_TITLE: &str = "Notifications";

/// Remembers the last unread count the feed reported.
#[derive(Debug, Default)]
pub struct Arrivals {
    last: Option<u64>,
}

impl Arrivals {
    /// Records `unread` and returns true when it is higher than the count seen before.
    pub fn observe(&mut self, unread: u64) -> bool {
        let arrived = self.last.is_some_and(|last| unread > last);
        self.last = Some(unread);
        arrived
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_load_is_not_an_arrival() {
        let mut a = Arrivals::default();
        assert!(!a.observe(3));
    }

    #[test]
    fn a_rising_count_is_an_arrival() {
        let mut a = Arrivals::default();
        a.observe(0);
        assert!(a.observe(1));
        assert!(a.observe(2));
    }

    #[test]
    fn falling_or_equal_counts_are_not_arrivals() {
        let mut a = Arrivals::default();
        a.observe(2);
        assert!(!a.observe(2));
        assert!(!a.observe(0));
        assert!(a.observe(1));
    }
}
