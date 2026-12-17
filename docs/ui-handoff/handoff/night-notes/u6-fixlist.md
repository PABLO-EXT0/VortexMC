night-u6 state (blocked Haiku agent): uncommitted edits. motion.rs cut to spring code; new figure.rs (Job, Figure, tests) moved out of lib.rs.
Needed: lib.rs add `pub mod figure;` and `pub use figure::{Figure, Job};`. browser.slint and preview.slint use invalid `if ...: X {} else: Y {}`; rewrite as two negated ifs. Inventory and mockup recheck not done.
