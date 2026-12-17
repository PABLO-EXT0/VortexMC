//! The skeletons of the overlay hosts (U1): toasts, tooltips, dialogs, screen-reader announcements and focus
//! return. These are the state machines of components/toast.js, tooltip.js, dialog.js and live.js with an injected
//! clock; the widgets that draw them arrive in U2. Rules kept from the webview UI: at most 4 toasts (the oldest
//! leaves), the same message again counts up on the one showing, a toast's clock stops while hovered or focused
//! (never below 800 ms left), Undo toasts live 10 s and Ctrl+Z runs the newest, tooltips wait 450 ms and are warm for
//! 600 ms after one hides, Esc closes the top dialog and focus returns to the opener when the last one closes.

pub const MAX_TOASTS: usize = 4;
pub const UNDO_MS: u64 = 10_000;
pub const MIN_LEFT_MS: u64 = 800;
pub const SWIPE_PX: f64 = 72.0;
pub const TIP_DELAY_MS: u64 = 450;
pub const WARM_MS: u64 = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Info,
    Success,
    Warning,
    Error,
}

impl Kind {
    pub fn icon(self) -> &'static str {
        match self {
            Kind::Info => "info",
            Kind::Success => "circle-check",
            Kind::Error => "circle-x",
            Kind::Warning => "triangle-alert",
        }
    }

    fn default_ms(self, undo: bool) -> u64 {
        match (self, undo) {
            (Kind::Error, _) => 7000,
            (_, true) => UNDO_MS,
            (Kind::Info, _) => 3500,
            (Kind::Success, _) => 3000,
            (Kind::Warning, _) => 5000,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Toast {
    pub id: u64,
    pub kind: Kind,
    pub message: String,
    pub ms: u64,
    pub undo_label: Option<String>,
    /// "x3": how many times the same message came in while this one showed (1 = once).
    pub times: u32,
    left: u64,
    since: u64,
    held: u32,
}

#[derive(Debug, PartialEq)]
pub enum ToastEvent {
    /// A new toast; announce it (errors urgently).
    Shown {
        id: u64,
        urgent: bool,
    },
    /// The same message again: the count went up and the clock restarted.
    Repeated {
        id: u64,
        times: u32,
    },
    Dismissed {
        id: u64,
    },
}

#[derive(Default)]
pub struct Toasts {
    list: Vec<Toast>,
    seq: u64,
}

impl Toasts {
    pub fn list(&self) -> &[Toast] {
        &self.list
    }

    /// `show(message, kind, ms, action)`. `undo`: the label of an Undo button (never merged with another toast).
    pub fn show(
        &mut self,
        now: u64,
        kind: Kind,
        message: &str,
        undo: Option<&str>,
    ) -> Vec<ToastEvent> {
        let mut ev = Vec::new();
        if undo.is_none() {
            if let Some(t) = self
                .list
                .iter_mut()
                .find(|t| t.kind == kind && t.message == message && t.undo_label.is_none())
            {
                t.times += 1;
                t.left = t.ms;
                t.since = now;
                ev.push(ToastEvent::Repeated {
                    id: t.id,
                    times: t.times,
                });
                return ev;
            }
        }
        self.seq += 1;
        let ms = kind.default_ms(undo.is_some());
        self.list.push(Toast {
            id: self.seq,
            kind,
            message: message.into(),
            ms,
            undo_label: undo.map(String::from),
            times: 1,
            left: ms,
            since: now,
            held: 0,
        });
        ev.push(ToastEvent::Shown {
            id: self.seq,
            urgent: kind == Kind::Error,
        });
        while self.list.len() > MAX_TOASTS {
            let old = self.list.remove(0); // the oldest leaves properly, and takes its Undo with it
            ev.push(ToastEvent::Dismissed { id: old.id });
        }
        ev
    }

    pub fn dismiss(&mut self, id: u64) -> bool {
        let n = self.list.len();
        self.list.retain(|t| t.id != id);
        self.list.len() != n
    }

    /// Pointer or focus entered the toast: the clock stops, with at least 800 ms left when it resumes.
    pub fn hold(&mut self, now: u64, id: u64) {
        if let Some(t) = self.list.iter_mut().find(|t| t.id == id) {
            t.held += 1;
            if t.held == 1 {
                t.left = t.left.saturating_sub(now - t.since).max(MIN_LEFT_MS);
            }
        }
    }

    pub fn resume(&mut self, now: u64, id: u64) {
        if let Some(t) = self.list.iter_mut().find(|t| t.id == id) {
            t.held = t.held.saturating_sub(1);
            if t.held == 0 {
                t.since = now;
            }
        }
    }

    /// Dismiss every toast whose time is up. Returns their ids.
    pub fn tick(&mut self, now: u64) -> Vec<u64> {
        let gone: Vec<u64> = self
            .list
            .iter()
            .filter(|t| t.held == 0 && now >= t.since + t.left)
            .map(|t| t.id)
            .collect();
        self.list.retain(|t| !gone.contains(&t.id));
        gone
    }

    /// The earliest moment a running (not held) toast expires.
    pub fn deadline(&self) -> Option<u64> {
        self.list
            .iter()
            .filter(|t| t.held == 0)
            .map(|t| t.since + t.left)
            .min()
    }

    /// Ctrl+Z: the newest Undo still showing. Returns its id (the caller runs its action); false when there is none.
    pub fn undo_last(&mut self) -> Option<u64> {
        let id = self.list.iter().rev().find(|t| t.undo_label.is_some())?.id;
        self.dismiss(id);
        Some(id)
    }

    /// A drag sideways this far dismisses; a shorter one springs back.
    pub fn swipe_dismisses(dx: f64) -> bool {
        dx.abs() >= SWIPE_PX
    }
}

/// tooltip.js: one at a time, shown after `--tip-delay`, warm for a moment after one hides.
#[derive(Default)]
pub struct Tooltips {
    shown: Option<u64>,
    pending: Option<(u64, u64)>,
    warm_until: u64,
}

impl Tooltips {
    /// Pointer over / keyboard focus on tooltip `id`. Returns when to call `tick` (now when warm).
    pub fn enter(&mut self, now: u64, id: u64) -> u64 {
        if self.shown == Some(id) {
            return now;
        }
        let at = if now < self.warm_until {
            now
        } else {
            now + TIP_DELAY_MS
        };
        self.pending = Some((id, at));
        at
    }

    pub fn leave(&mut self, now: u64, id: u64) {
        if self.pending.is_some_and(|(p, _)| p == id) {
            self.pending = None;
        }
        if self.shown == Some(id) {
            self.shown = None;
            self.warm_until = now + WARM_MS;
        }
    }

    /// Scroll, pointer down and Esc hide too.
    pub fn hide(&mut self, now: u64) {
        if let Some(id) = self.shown {
            self.leave(now, id);
        }
        self.pending = None;
    }

    /// The tooltip to show now, if its wait is over (the previous one is hidden by this).
    pub fn tick(&mut self, now: u64) -> Option<u64> {
        let (id, at) = self.pending?;
        if now < at {
            return None;
        }
        self.pending = None;
        self.shown = Some(id);
        Some(id)
    }

    pub fn shown(&self) -> Option<u64> {
        self.shown
    }

    pub fn is_warm(&self, now: u64) -> bool {
        now < self.warm_until
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Modal,
    Wide,
    Drawer,
    Sheet,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Dialog {
    pub id: u64,
    pub title: String,
    pub shape: Shape,
    /// The control that opened it; focus goes back there when the last dialog closes.
    pub opener: Option<u64>,
    pub closing: bool,
}

#[derive(Default)]
pub struct Dialogs {
    stack: Vec<Dialog>,
    seq: u64,
}

impl Dialogs {
    pub fn open(&mut self, title: &str, shape: Shape, opener: Option<u64>) -> u64 {
        self.seq += 1;
        self.stack.push(Dialog {
            id: self.seq,
            title: title.into(),
            shape,
            opener,
            closing: false,
        });
        self.seq
    }

    pub fn top(&self) -> Option<&Dialog> {
        self.stack.last()
    }

    pub fn any_open(&self) -> bool {
        !self.stack.is_empty()
    }

    /// Esc, the Close button or an action: a second request while closing is ignored. Returns true if this started the close.
    pub fn request_close(&mut self, id: u64) -> bool {
        match self.stack.iter_mut().find(|d| d.id == id) {
            Some(d) if !d.closing => {
                d.closing = true;
                true
            }
            _ => false,
        }
    }

    /// Esc: close the top dialog.
    pub fn escape(&mut self) -> Option<u64> {
        let id = self.top()?.id;
        self.request_close(id).then_some(id)
    }

    /// The exit finished. Returns the control to focus when this was the last dialog (and its opener still exists).
    pub fn closed(&mut self, id: u64) -> Option<u64> {
        let at = self.stack.iter().position(|d| d.id == id)?;
        let d = self.stack.remove(at);
        if self.stack.is_empty() {
            d.opener
        } else {
            None
        }
    }
}

/// live.js: two regions, polite and assertive; each message replaces the last. The shell speaks it through the
/// toolkit's accessibility tree.
#[derive(Default, Debug, PartialEq)]
pub struct Announcer {
    pub polite: String,
    pub assertive: String,
}

impl Announcer {
    pub fn announce(&mut self, text: &str, urgent: bool) {
        if text.is_empty() {
            return;
        }
        let r = if urgent {
            &mut self.assertive
        } else {
            &mut self.polite
        };
        *r = text.into();
    }
}

/// Wrap Tab inside a container of `n` focusable items: the index to focus next, or None for "let it move on".
pub fn tab_wrap(n: usize, current: Option<usize>, shift: bool) -> Option<usize> {
    if n == 0 {
        return None; // nothing to focus: the key is swallowed by the caller (preventDefault)
    }
    match (shift, current) {
        (true, None) | (true, Some(0)) => Some(n - 1),
        (false, Some(i)) if i + 1 == n => Some(0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toasts_repeat_cap_and_expire() {
        let mut t = Toasts::default();
        assert_eq!(
            t.show(0, Kind::Info, "Saved", None),
            [ToastEvent::Shown {
                id: 1,
                urgent: false
            }]
        );
        assert_eq!(
            t.show(1000, Kind::Info, "Saved", None),
            [ToastEvent::Repeated { id: 1, times: 2 }]
        );
        assert_eq!(t.list()[0].times, 2);
        assert!(
            t.tick(4499).is_empty(),
            "the repeat restarted the 3.5 s clock at 1000"
        );
        assert_eq!(t.tick(4500), [1]);
        assert_eq!(
            t.show(0, Kind::Error, "x", None),
            [ToastEvent::Shown {
                id: 2,
                urgent: true
            }]
        );
        for i in 0..4 {
            t.show(0, Kind::Success, &format!("m{i}"), None);
        }
        assert_eq!(t.list().len(), MAX_TOASTS);
        assert_eq!(
            t.list()[0].message,
            "m0",
            "the oldest (the error) left first"
        );
    }

    #[test]
    fn hold_stops_the_clock_with_a_floor() {
        let mut t = Toasts::default();
        t.show(0, Kind::Warning, "w", None); // 5000 ms
        t.hold(4900, 1);
        assert!(t.tick(60_000).is_empty(), "held: never expires");
        t.resume(60_000, 1);
        assert!(
            t.tick(60_799).is_empty() && t.tick(60_800) == [1],
            "at least 800 ms left after a hold"
        );
        let mut t = Toasts::default();
        t.show(0, Kind::Info, "a", None);
        t.hold(1000, 1);
        t.hold(1100, 1); // pointer and focus at once
        t.resume(2000, 1);
        assert!(t.tick(100_000).is_empty(), "still held by the other");
        t.resume(2000, 1);
        assert_eq!(t.tick(2000 + 2500), [1], "3500 - 1000 left");
    }

    #[test]
    fn undo_toasts() {
        let mut t = Toasts::default();
        t.show(0, Kind::Info, "Deleted", Some("Undo"));
        t.show(0, Kind::Info, "Deleted", Some("Undo")); // an action toast never merges
        t.show(0, Kind::Info, "plain", None);
        assert_eq!(t.list().len(), 3);
        assert_eq!(t.list()[0].ms, UNDO_MS);
        assert_eq!(t.undo_last(), Some(2));
        assert_eq!(t.undo_last(), Some(1));
        assert_eq!(t.undo_last(), None);
        assert!(Toasts::swipe_dismisses(-80.0) && !Toasts::swipe_dismisses(71.9));
        assert_eq!(Kind::Error.icon(), "circle-x");
        assert!(
            crate::icons::has(Kind::Warning.icon())
                && crate::icons::has(Kind::Info.icon())
                && crate::icons::has(Kind::Success.icon())
        );
    }

    #[test]
    fn tooltips_wait_then_warm() {
        let mut t = Tooltips::default();
        assert_eq!(t.enter(0, 1), 450);
        assert_eq!(t.tick(449), None);
        assert_eq!(t.tick(450), Some(1));
        t.leave(1000, 1);
        assert!(t.is_warm(1599) && !t.is_warm(1600));
        assert_eq!(t.enter(1200, 2), 1200, "the next one shows at once");
        assert_eq!(t.tick(1200), Some(2));
        t.enter(5000, 3); // moving to another while one shows
        t.leave(5100, 3);
        assert_eq!(t.tick(9999), None, "left before the wait ended");
        t.hide(6000);
        assert_eq!(t.shown(), None);
    }

    #[test]
    fn dialogs_stack_escape_and_focus_return() {
        let mut d = Dialogs::default();
        let a = d.open("A", Shape::Modal, Some(7));
        let b = d.open("B", Shape::Drawer, Some(8));
        assert_eq!(d.escape(), Some(b));
        assert_eq!(d.escape(), None, "a second Esc while closing is ignored");
        assert_eq!(
            d.closed(b),
            None,
            "another dialog is still open: no focus move yet"
        );
        assert_eq!(d.top().unwrap().id, a);
        assert!(d.request_close(a));
        assert_eq!(d.closed(a), Some(7));
        assert!(!d.any_open());
        assert_eq!(d.closed(99), None);
    }

    #[test]
    fn announcer_and_tab_wrap() {
        let mut a = Announcer::default();
        a.announce("one", false);
        a.announce("two", false);
        a.announce("bad", true);
        a.announce("", true);
        assert_eq!((a.polite.as_str(), a.assertive.as_str()), ("two", "bad"));
        assert_eq!(tab_wrap(3, Some(2), false), Some(0));
        assert_eq!(tab_wrap(3, Some(0), true), Some(2));
        assert_eq!(tab_wrap(3, None, true), Some(2));
        assert_eq!(tab_wrap(3, Some(1), false), None);
        assert_eq!(tab_wrap(0, None, false), None);
    }
}
