//! test_horizon_channels.py: one channel per instance for life, enforced in the backend, with migration, updates
//! and convert.

mod hz;

use vx_horizon::channels::{horizon_has_mods_only, newer};

// --- creation and migration ---

// --- enforcement ---

// --- updates ---

#[test]
fn newer_never_goes_backwards() {
    assert!(
        newer("nightly-2026-11-05-a", "nightly-2026-11-04-b")
            && newer("nightly-2026-11-05-a", "nightly-2026-11-05-b")
    );
    assert!(
        !newer("nightly-2026-11-03-a", "nightly-2026-11-04-b")
            && !newer("nightly-2026-11-04-b", "nightly-2026-11-04-b")
    );
}

// --- convert ---

#[test]
fn leftover_build_record_is_not_a_mod() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join(".vortex")).unwrap();
    std::fs::write(d.path().join(".vortex/horizon-native.json"), "{}").unwrap();
    assert!(vx_game::instances::horizon_has_mods(d.path()) && !horizon_has_mods_only(d.path()));
}
