//! test_horizon_native_build.py: the whole path with a fake compiler: mismatch, build, cache, cancel, failure,
//! launch.

mod hz;


// --- mismatches ---

// --- building ---

// --- launching ---

// --- bridge argument checks ---

// --- horizon-prepare's progress ---
#[cfg(unix)]
#[test]
fn prepare_progress_lines() {
    let d = tempfile::tempdir().unwrap();
    let program = d.path().join("prep");
    hz::script(&program, "#!/usr/bin/env python3\nimport json\nprint(json.dumps({\"message\": \"Reading\"}))\nprint(\"noise\")\nprint(\"[1,2]\")\nprint(json.dumps({\"fraction\": 0.5}))\nprint(json.dumps({\"fraction\": True}))\n");
    let t = vx_core::tasks::Task::detached("t", vx_core::events::EventBus::default());
    vx_horizon::prepare::run_preparer(
        &[program.to_string_lossy().into_owned()],
        d.path(),
        &vx_horizon::Span::whole(&t),
        (0.5, 1.0),
    )
    .unwrap();
    // `true` is not a fraction: the last progress stays at 0.75, and the message is the one line that had one
    assert_eq!(t.progress(), Some(0.75));
    assert_eq!(t.message(), "Reading");
    hz::script(&program, "#!/usr/bin/env python3\nimport json, sys\nprint(json.dumps({\"error\": \"pin mismatch\"}))\nsys.exit(1)\n");
    let e = vx_horizon::prepare::run_preparer(
        &[program.to_string_lossy().into_owned()],
        d.path(),
        &vx_horizon::Span::whole(&t),
        (0.0, 1.0),
    )
    .unwrap_err();
    assert!(e.message.contains("pin mismatch"));
}

