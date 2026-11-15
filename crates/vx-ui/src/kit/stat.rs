//! components/stat.js: the stat tile and its odometer. Each digit is a column 0-9 that rolls to its value; columns are
//! reused from the right so a number that gains a digit rolls the old digits instead of rebuilding them. Screen readers
//! get the formatted value once (never the columns). Reduced motion: the digits just change.

#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    /// A digit column showing this digit (offset = digit * row height).
    Digit(u8),
    Char(char),
}

/// Cells for `text`: digits roll, everything else is set directly.
pub fn cells(text: &str) -> Vec<Cell> {
    text.chars()
        .map(|c| {
            c.to_digit(10)
                .map_or(Cell::Char(c), |d| Cell::Digit(d as u8))
        })
        .collect()
}

/// The initial state: all digits at zero, then rolled to the value once on screen.
pub fn zeros(text: &str) -> Vec<Cell> {
    text.chars()
        .map(|c| {
            if c.is_ascii_digit() {
                Cell::Digit(0)
            } else {
                Cell::Char(c)
            }
        })
        .collect()
}

/// For each new cell: the index of the old column it reuses (aligned to the right), if any and of the same kind.
pub fn reuse(old: &[Cell], new: &[Cell]) -> Vec<Option<usize>> {
    let keep = old.len().min(new.len());
    let shift = new.len() - keep;
    (0..new.len())
        .map(|i| {
            if i < shift {
                return None;
            }
            let o = old.len() - keep + (i - shift);
            match (&old[o], &new[i]) {
                (Cell::Digit(_), Cell::Digit(_)) => Some(o),
                (Cell::Char(a), Cell::Char(b)) if a == b => Some(o),
                _ => None,
            }
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Delta {
    pub up: bool,
    pub down: bool,
    pub icon: Option<&'static str>,
    pub text: String,
}

pub fn delta(delta: Option<f64>, text: &str) -> Option<Delta> {
    let d = delta?;
    Some(Delta {
        up: d > 0.0,
        down: d < 0.0,
        icon: if d > 0.0 {
            Some("trending-up")
        } else if d < 0.0 {
            Some("trending-down")
        } else {
            None
        },
        text: text.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_roll_and_separators_stay() {
        assert_eq!(
            cells("1,204"),
            vec![
                Cell::Digit(1),
                Cell::Char(','),
                Cell::Digit(2),
                Cell::Digit(0),
                Cell::Digit(4)
            ]
        );
        assert_eq!(
            zeros("1,204"),
            vec![
                Cell::Digit(0),
                Cell::Char(','),
                Cell::Digit(0),
                Cell::Digit(0),
                Cell::Digit(0)
            ]
        );
        assert_eq!(cells("12 MB").last(), Some(&Cell::Char('B')));
    }

    #[test]
    fn columns_are_reused_from_the_right() {
        let old = cells("999");
        let new = cells("1,000");
        // new: 1 , 0 0 0  -> the last three reuse the old three; the first two are new
        assert_eq!(
            reuse(&old, &new),
            vec![None, None, Some(0), Some(1), Some(2)]
        );
        let shrunk = reuse(&cells("1,000"), &cells("999"));
        assert_eq!(shrunk, vec![Some(2), Some(3), Some(4)]);
        // a separator that moved is not reused as a digit
        assert_eq!(reuse(&cells("1,0"), &cells("10")), vec![None, Some(2)]);
        assert_eq!(reuse(&[], &cells("5")), vec![None]);
    }

    #[test]
    fn same_separator_is_kept() {
        assert_eq!(
            reuse(&cells("1,000"), &cells("2,000")),
            vec![Some(0), Some(1), Some(2), Some(3), Some(4)]
        );
    }

    #[test]
    fn delta_trend() {
        assert_eq!(delta(Some(2.0), "+2").unwrap().icon, Some("trending-up"));
        assert_eq!(delta(Some(-1.0), "-1").unwrap().icon, Some("trending-down"));
        let z = delta(Some(0.0), "same").unwrap();
        assert!(z.icon.is_none() && !z.up && !z.down);
        assert!(delta(None, "").is_none());
    }
}
