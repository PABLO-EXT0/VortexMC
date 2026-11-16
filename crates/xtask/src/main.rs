//! `cargo xtask build-ui [--stamp]`, `cargo xtask package [--app-only]`, `cargo xtask licenses`, `cargo xtask ledger check [--upto PHASE]`, `cargo xtask ledger report`,
//! `cargo xtask ledger mark --status S [--rust-path P] [--test T] ID...`.

mod licenses;
mod package;
mod uiledger;
mod uiram;
mod uishot;

use std::path::PathBuf;
use std::process::ExitCode;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = root().join("docs/rust-rewrite/ledger");
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["build-ui", rest @ ..] => {
            // the UI bundle (tools/build_ui.mjs, the port of tools/build_ui.py): `--stamp` prints the sources' hash
            let status = std::process::Command::new("node")
                .arg(root().join("tools/build_ui.mjs"))
                .args(rest)
                .current_dir(root())
                .status();
            match status {
                Ok(s) if s.success() => ExitCode::SUCCESS,
                Ok(_) => ExitCode::FAILURE,
                Err(e) => fail(&format!("could not run node: {e}")),
            }
        }
        ["package", rest @ ..] => finish(package::package(&root(), rest.contains(&"--app-only"), rest.contains(&"--native"))),
        ["licenses"] => finish(licenses::collect(&root())),
        ["ledger", "report", ..] => match vx_ledger::load(&dir) {
            Ok(l) => {
                print!("{}", vx_ledger::report(&l));
                ExitCode::SUCCESS
            }
            Err(e) => fail(&e),
        },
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
            let problems = vx_ledger::check(&l, vx_shell::registered_methods(), upto);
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
        ["uishot", rest @ ..] => uishot::run(&root(), rest),
        ["uiram", rest @ ..] => {
            let num = |name: &str, d: u64| flag(rest, name).and_then(|v| v.parse().ok()).unwrap_or(d);
            uiram::run(&root(), flag(rest, "--bin"), num("--secs", 12), num("--budget-mb", 120), num("--soak-minutes", 0))
        }
        _ => fail("usage: cargo xtask build-ui, package [--app-only] [--native], uiram, licenses, or ledger (check [--upto PHASE] | report | mark --status S [--rust-path P] [--test T] [--notes TEXT] ID...)"),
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
