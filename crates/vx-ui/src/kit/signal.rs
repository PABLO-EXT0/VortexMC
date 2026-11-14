//! components/server_signal.js: bars for how quick a server answers.

const STEPS: [f64; 3] = [60.0, 120.0, 250.0];

/// 4 = fastest .. 1 = slowest, by the milliseconds under each step.
pub fn level(ms: f64) -> u8 {
    4 - STEPS.iter().take_while(|&&limit| ms >= limit).count() as u8
}

#[cfg(test)]
mod tests {
    #[test]
    fn levels() {
        let l = super::level;
        assert_eq!(
            [
                l(0.0),
                l(59.0),
                l(60.0),
                l(119.0),
                l(120.0),
                l(249.0),
                l(250.0),
                l(9e9)
            ],
            [4, 4, 3, 3, 2, 2, 1, 1]
        );
    }
}
