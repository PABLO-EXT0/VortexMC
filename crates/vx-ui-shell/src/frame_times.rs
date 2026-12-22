//! Smoothness check: with `VORTEXMC_FRAME_TIMES=1` the launcher prints, every second, how long the UI thread kept a
//! small question waiting. Everything on screen is drawn on that thread, so the longest wait is the longest frame.
//!
//! `frames: worst 14.2 ms, 0 over 17 ms, 0 over 34 ms, busy 31%`
use std::sync::mpsc;
use std::time::{Duration, Instant};

const PAUSE: Duration = Duration::from_millis(2);

#[derive(Default)]
struct Second {
    worst: f64,
    late: u32,
    very_late: u32,
    waited: f64,
}

impl Second {
    fn add(&mut self, ms: f64) {
        self.worst = self.worst.max(ms);
        self.late += u32::from(ms > 17.0);
        self.very_late += u32::from(ms > 34.0);
        // A free thread answers in a fraction of a millisecond.
        if ms > 0.5 {
            self.waited += ms;
        }
    }

    fn line(&self, seconds: f64) -> String {
        format!(
            "frames: worst {:.1} ms, {} over 17 ms, {} over 34 ms, busy {:.0}%",
            self.worst,
            self.late,
            self.very_late,
            self.waited / seconds / 10.0
        )
    }
}

/// Starts the check when the environment asks for it. It ends with the event loop.
pub(crate) fn start_from_env() {
    if std::env::var_os("VORTEXMC_FRAME_TIMES").is_none() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("vx-frame-times".into())
        .spawn(watch);
}

fn watch() {
    let (answer, answers) = mpsc::channel();
    let (mut second, mut since) = (Second::default(), Instant::now());
    loop {
        let (asked, answer) = (Instant::now(), answer.clone());
        let sent = slint::invoke_from_event_loop(move || {
            let _ = answer.send(());
        });
        if sent.is_err() || answers.recv().is_err() {
            return;
        }
        second.add(asked.elapsed().as_secs_f64() * 1000.0);
        let passed = since.elapsed().as_secs_f64();
        if passed >= 1.0 {
            eprintln!("{}", second.line(passed));
            (second, since) = (Second::default(), Instant::now());
        }
        std::thread::sleep(PAUSE);
    }
}

#[cfg(test)]
mod tests {
    use super::Second;

    #[test]
    fn a_second_counts_its_late_frames() {
        let mut second = Second::default();
        for ms in [0.1, 12.0, 20.0, 40.0] {
            second.add(ms);
        }
        assert_eq!(
            second.line(1.0),
            "frames: worst 40.0 ms, 2 over 17 ms, 1 over 34 ms, busy 7%"
        );
    }
}
