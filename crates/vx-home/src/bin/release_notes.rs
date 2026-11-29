//! CI tool (packaging/release_notes.py): print the CHANGELOG.md section of the current version, for the release body and
//! update.json notes.
//!
//!     vx-release-notes --version [CHANGELOG]     just the version
//!     vx-release-notes [CHANGELOG]               the notes, or exit 1 when the version has no section
//!
//! A release needs a `## [<version>] - <date>` section with at least one line, so a bump without notes fails in CI
//! before anything is built.

const MAX_NOTES: usize = 4000; // make-update keeps the first 4000 characters as well

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let version = vx_core::release_info::VERSION;
    if args.first().is_some_and(|a| a == "--version") {
        println!("{version}");
        return;
    }
    let path = args.first().map(String::as_str).unwrap_or("CHANGELOG.md");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("{path}: {e}");
        std::process::exit(1)
    });
    let notes = vx_home::changelog::section(&text, version);
    if notes.is_empty() {
        eprintln!("{path} has no '## [{version}] - <date>' section with notes. Add one in the same commit as the version bump.");
        std::process::exit(1);
    }
    println!("{}", notes.chars().take(MAX_NOTES).collect::<String>());
}
