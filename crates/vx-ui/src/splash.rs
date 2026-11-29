//! splash/timing.js and the status text of splash/splash.js: the splash leaves as soon as start-up is ready (8 s at
//! the latest), and shows the first start-up step still running.
//! startup.js's tracker lives here too. Pure logic with an injected clock; the window draws it.

pub const MIN_MS: u64 = 700;
pub const CAP_MS: u64 = 2000;
/// The window's splash: no minimum, so it never holds back a ready app; the cap is how long a slow backend may be
/// hidden behind it.
pub const START_MIN_MS: u64 = 0;
pub const START_CAP_MS: u64 = 8000;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Reason {
    Cap,
    Ready,
}

#[derive(Debug, PartialEq)]
pub struct Plan {
    pub wait: u64,
    pub reason: Reason,
}

pub fn reveal_plan(elapsed: u64, ready: bool, min: u64, cap: u64) -> Plan {
    if elapsed >= cap {
        return Plan {
            wait: 0,
            reason: Reason::Cap,
        };
    }
    if ready {
        return Plan {
            wait: min.saturating_sub(elapsed),
            reason: Reason::Ready,
        };
    }
    Plan {
        wait: cap - elapsed,
        reason: Reason::Cap,
    }
}

#[derive(Debug, PartialEq)]
pub struct Reveal {
    pub reason: Reason,
    pub elapsed: u64,
    pub ready: bool,
}

/// When may the splash leave? The caller asks `deadline()` for the next wake-up and calls `poll(now)` then.
pub struct Gate {
    start: u64,
    min: u64,
    cap: u64,
    ready: bool,
    done: bool,
    at: u64,
    reason: Reason,
}

impl Gate {
    pub fn new(now: u64, min: u64, cap: u64) -> Self {
        let mut g = Gate {
            start: now,
            min,
            cap,
            ready: false,
            done: false,
            at: now,
            reason: Reason::Cap,
        };
        g.plan(now);
        g
    }

    fn plan(&mut self, now: u64) {
        let p = reveal_plan(now - self.start, self.ready, self.min, self.cap);
        self.at = now + p.wait;
        self.reason = p.reason;
    }

    /// Everything worth preloading has arrived.
    pub fn ready(&mut self, now: u64) {
        if !self.done {
            self.ready = true;
            self.plan(now);
        }
    }

    pub fn cancel(&mut self) {
        self.done = true;
    }

    pub fn done(&self) -> bool {
        self.done
    }

    pub fn deadline(&self) -> Option<u64> {
        (!self.done).then_some(self.at)
    }

    pub fn poll(&mut self, now: u64) -> Option<Reveal> {
        if self.done || now < self.at {
            return None;
        }
        self.done = true;
        Some(Reveal {
            reason: self.reason,
            elapsed: now - self.start,
            ready: self.ready,
        })
    }
}

/// startup.js `createTracker`: which real steps are still running; the splash shows the first. A step counts as
/// finished whether it works or fails, so one slow or broken step never stalls the others.
pub struct Tracker {
    labels: Vec<(&'static str, String)>,
    done: Vec<&'static str>,
}

impl Tracker {
    pub fn new(labels: Vec<(&'static str, String)>) -> Self {
        Self {
            labels,
            done: Vec::new(),
        }
    }

    /// The status line now (`startup.almost_ready` once every step is done).
    pub fn status(&self) -> String {
        self.labels
            .iter()
            .find(|(id, _)| !self.done.contains(id))
            .map(|(_, l)| l.clone())
            .unwrap_or_else(|| crate::i18n::t("startup.almost_ready"))
    }

    pub fn finish(&mut self, id: &'static str) -> String {
        if !self.done.contains(&id) {
            self.done.push(id);
        }
        self.status()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_splash_leaves_as_soon_as_it_is_ready() {
        let mut g = Gate::new(0, START_MIN_MS, START_CAP_MS);
        g.ready(150);
        assert_eq!(g.poll(150).map(|r| r.elapsed), Some(150));
    }

    #[test]
    fn plan_matches_timing_js() {
        assert_eq!(
            reveal_plan(0, true, MIN_MS, CAP_MS),
            Plan {
                wait: 700,
                reason: Reason::Ready
            }
        );
        assert_eq!(
            reveal_plan(900, true, MIN_MS, CAP_MS),
            Plan {
                wait: 0,
                reason: Reason::Ready
            }
        );
        assert_eq!(
            reveal_plan(300, false, MIN_MS, CAP_MS),
            Plan {
                wait: 1700,
                reason: Reason::Cap
            }
        );
        assert_eq!(
            reveal_plan(2500, true, MIN_MS, CAP_MS),
            Plan {
                wait: 0,
                reason: Reason::Cap
            }
        );
    }

    #[test]
    fn gate_waits_for_ready_but_never_past_the_cap() {
        let mut g = Gate::new(1000, MIN_MS, CAP_MS);
        assert_eq!(g.deadline(), Some(3000));
        g.ready(1100);
        assert_eq!(g.deadline(), Some(1700));
        assert!(g.poll(1699).is_none());
        assert_eq!(
            g.poll(1700),
            Some(Reveal {
                reason: Reason::Ready,
                elapsed: 700,
                ready: true
            })
        );
        assert!(g.done() && g.poll(9999).is_none() && g.deadline().is_none());
        let mut slow = Gate::new(0, MIN_MS, CAP_MS);
        assert_eq!(slow.poll(2000).unwrap().reason, Reason::Cap);
        let mut c = Gate::new(0, MIN_MS, CAP_MS);
        c.cancel();
        c.ready(5);
        assert!(c.poll(5000).is_none());
    }

    #[test]
    fn tracker_shows_the_first_unfinished_step() {
        let mut t = Tracker::new(vec![
            ("profiles", "Loading profiles".into()),
            ("caches", "Warming caches".into()),
            ("home", "Opening Home".into()),
        ]);
        assert_eq!(t.status(), "Loading profiles");
        assert_eq!(t.finish("caches"), "Loading profiles");
        assert_eq!(t.finish("profiles"), "Opening Home");
        assert_eq!(t.finish("home"), "Almost ready");
    }
}
