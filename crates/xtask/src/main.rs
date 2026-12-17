//! `cargo xtask package [--app-only] [--profile NAME]`, `cargo xtask whatsnew [--check]`, `cargo xtask ledger check [--upto PHASE]`, `cargo xtask ledger report`,
//! `cargo xtask ledger mark --status S [--rust-path P] [--test T] ID...`.

// Everything except lint-size and uiram needs the `full` feature (vx-ledger, vx-shell, vx-core).
#[cfg(feature = "full")]
mod package;
#[cfg(feature = "full")]
mod uiledger;
mod uiram;
#[cfg(feature = "full")]
mod whatsnew;

use std::path::PathBuf;
use std::process::ExitCode;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(feature = "full")]
    let dir = root().join("docs/rust-rewrite/ledger");
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["lint-size"] => finish(lint_size(&root())),
        #[cfg(not(feature = "full"))]
        ["package" | "whatsnew" | "ledger" | "uiledger", ..] => {
            fail("this command needs the full xtask: run `cargo xtask` (default features), not --no-default-features")
        }
        #[cfg(feature = "full")]
        ["package", rest @ ..] => {
            let profile = rest
                .iter()
                .position(|a| *a == "--profile")
                .and_then(|i| rest.get(i + 1))
                .copied()
                .unwrap_or("release");
            finish(package::package(&root(), rest.contains(&"--app-only"), profile))
        }
        #[cfg(feature = "full")]
        ["whatsnew", rest @ ..] => finish(whatsnew::run(&root(), rest.contains(&"--check"))),
        #[cfg(feature = "full")]
        ["ledger", "report", ..] => match vx_ledger::load(&dir) {
            Ok(l) => {
                print!("{}", vx_ledger::report(&l));
                ExitCode::SUCCESS
            }
            Err(e) => fail(&e),
        },
        #[cfg(feature = "full")]
        ["ledger", "check", rest @ ..] => {
            let upto = flag(rest, "--upto");
            if let Some(p) = upto {
                if vx_ledger::phase_rank(p) >= vx_ledger::PHASES.len() {
                    return fail(&format!("unknown phase {p}"));
                }
            }
            let l = match vx_ledger::load(&dir) {
                Ok(l) => l,
                Err(e) => return fail(&e),
            };
            // the ledger lists what Python offered; additions of the native interface are not rows
            let ported: Vec<&str> = vx_shell::registered_methods()
                .iter()
                .copied()
                .filter(|m| !vx_shell::NATIVE_ONLY.contains(m))
                .collect();
            let problems = vx_ledger::check(&l, &ported, upto);
            for p in &problems {
                println!("{p}");
            }
            let scope = upto.map(|p| format!("phases up to {p}")).unwrap_or("all rows".into());
            if problems.is_empty() {
                println!("ledger check passed ({scope})");
                ExitCode::SUCCESS
            } else {
                println!("ledger check FAILED ({scope}): {} problems", problems.len());
                ExitCode::FAILURE
            }
        }
        #[cfg(feature = "full")]
        ["ledger", "mark", rest @ ..] => {
            let Some(status) = flag(rest, "--status") else {
                return fail("--status is required");
            };
            let mut ids = Vec::new();
            let mut skip = false;
            for (i, w) in rest.iter().enumerate() {
                if skip {
                    skip = false;
                    continue;
                }
                if w.starts_with("--") {
                    skip = i + 1 < rest.len();
                    continue;
                }
                ids.push(w.to_string());
            }
            let mut l = match vx_ledger::load(&dir) {
                Ok(l) => l,
                Err(e) => return fail(&e),
            };
            let n = vx_ledger::mark(&mut l, &ids, status, flag(rest, "--rust-path"), flag(rest, "--test"), flag(rest, "--notes"));
            if let Err(e) = vx_ledger::save(&dir, &l) {
                return fail(&e);
            }
            println!("marked {n} of {} ids {status}", ids.len());
            if n == ids.len() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        #[cfg(feature = "full")]
        ["uiledger", sub, rest @ ..] => {
            let udir = root().join("docs/native-ui/ledger");
            let mut l = match vx_ledger::load(&udir) {
                Ok(l) => l,
                Err(e) => return fail(&e),
            };
            match *sub {
                "report" => {
                    print!("{}", uiledger::report(&l));
                    ExitCode::SUCCESS
                }
                "check" => {
                    let upto = flag(rest, "--upto");
                    if upto.is_some_and(|p| !uiledger::PHASES.contains(&p)) {
                        return fail("unknown phase (U0..U10)");
                    }
                    let problems = uiledger::check(&l, &root(), upto);
                    for p in &problems {
                        println!("{p}");
                    }
                    if problems.is_empty() {
                        println!("uiledger check passed");
                        ExitCode::SUCCESS
                    } else {
                        println!("uiledger check FAILED: {} problems", problems.len());
                        ExitCode::FAILURE
                    }
                }
                "mark" => {
                    let Some(status) = flag(rest, "--status") else { return fail("--status is required") };
                    let flags = ["--status", "--rust-path", "--test", "--notes"];
                    let ids: Vec<String> = rest
                        .iter()
                        .enumerate()
                        .filter(|(i, w)| !w.starts_with("--") && !(*i > 0 && flags.contains(&rest[i - 1])))
                        .map(|(_, w)| w.to_string())
                        .collect();
                    let n = vx_ledger::mark(&mut l, &ids, status, flag(rest, "--rust-path"), flag(rest, "--test"), flag(rest, "--notes"));
                    if let Err(e) = vx_ledger::save(&udir, &l) {
                        return fail(&e);
                    }
                    println!("marked {n} of {} ids {status}", ids.len());
                    if n == ids.len() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
                }
                _ => fail("usage: cargo xtask uiledger report | check [--upto Un] | mark --status S [--rust-path P] [--test T] [--notes TEXT] ID..."),
            }
        }
        ["uiram", rest @ ..] => {
            let num = |name: &str, d: u64| flag(rest, name).and_then(|v| v.parse().ok()).unwrap_or(d);
            uiram::run(&root(), flag(rest, "--bin"), num("--secs", 12), num("--budget-mb", 120), num("--soak-minutes", 0))
        }
        _ => fail("usage: cargo xtask package [--app-only] [--profile NAME] [--native: ignored], uiram, whatsnew [--check], or ledger (check [--upto PHASE] | report | mark --status S [--rust-path P] [--test T] [--notes TEXT] ID...)"),
    }
}

fn flag<'a>(args: &[&'a str], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| *a == name)
        .and_then(|i| args.get(i + 1).copied())
}

fn finish(r: Result<(), String>) -> ExitCode {
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(&e),
    }
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("{msg}");
    ExitCode::FAILURE
}

fn lint_size(root: &std::path::Path) -> Result<(), String> {
    let mut failures = Vec::new();
    // The U0 guard covers the new native UI and its shell. Backend modules have older, larger files
    // and are explicitly outside this task's edit scope.
    let crates = root.join("crates");
    let mut scan_roots = Vec::new();
    for entry in std::fs::read_dir(&crates).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if path.is_dir() && (name == "vx-shell" || name.starts_with("vx-ui-")) {
            scan_roots.push(path);
        }
    }
    let mut totals = std::collections::BTreeMap::<std::path::PathBuf, usize>::new();
    for (ext, cap) in [("rs", 800usize), ("slint", 500usize)] {
        for root in &scan_roots {
            let mut dirs = vec![root.clone()];
            while let Some(dir) = dirs.pop() {
                for entry in
                    std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?
                {
                    let path = entry.map_err(|e| e.to_string())?.path();
                    if path.is_dir() {
                        dirs.push(path);
                    } else if path.extension().and_then(|e| e.to_str()) == Some(ext) {
                        let text = std::fs::read_to_string(&path)
                            .map_err(|e| format!("{}: {e}", path.display()))?;
                        let count = text.lines().count();
                        *totals.entry(root.clone()).or_default() += count;
                        if count > cap {
                            failures
                                .push(format!("{}: {count} lines exceeds {cap}", path.display()));
                        }
                    }
                }
            }
        }
    }
    for (root, total) in &totals {
        // vx-shell and vx-ui-slint hold the whole Slint UI; owner decision 2026-12-17, see handoff decisions.md
        if matches!(
            root.file_name().and_then(|n| n.to_str()),
            Some("vx-shell" | "vx-ui-slint")
        ) {
            continue;
        }
        if *total > 4000 {
            failures.push(format!(
                "{}: {total} lines exceeds the 4000-line crate cap",
                root.display()
            ));
        }
    }
    if failures.is_empty() {
        println!("source size caps passed");
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}
