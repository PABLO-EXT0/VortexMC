//! Plain-language crash reasons: one line a player can act on, with an optional one-click fix.
//! The input is the crash report (or the console tail), the JVM's hs_err log, the exit code and the mods the report
//! blames. Rules run in priority order and the first one that matches wins. Pure logic: no files, no clocks.

use regex::Regex;
use serde_json::{json, Value};
use std::sync::LazyLock;

/// What the rules need to know about this instance and this computer.
pub struct ReasonCtx {
    /// the instance's -Xmx, in MB
    pub memory_mb: i64,
    /// the computer's RAM, in MB, when known
    pub system_mb: Option<i64>,
    /// the Java major version the instance runs, when known
    pub java_major: Option<i64>,
}

const GB: i64 = 1024;
/// The oldest and newest Java majors the set_java fix accepts (see fixes.rs).
const JAVA_RANGE: std::ops::RangeInclusive<i64> = 8..=40;

static CLASS_VERSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"class file version (\d+)\.").unwrap());
static REQUIRES_JAVA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:requires|needs) java (\d+)\b|java (\d+) or (?:newer|higher|later)").unwrap()
});

/// The reason for a crash, as `{line, kind, fix?}`, or None when no rule recognises it.
/// `text` is the crash report or console tail; `hs_err` is the JVM's crash log when one was written.
pub fn explain(
    text: &str,
    hs_err: Option<&str>,
    _exit_code: Option<i64>,
    culprits: &[String],
    ctx: &ReasonCtx,
) -> Option<Value> {
    let t = text.to_lowercase();
    let h = hs_err.unwrap_or("").to_lowercase();
    let who = culprits
        .first()
        .map(|c| capitalize(c))
        .unwrap_or_else(|| "A mod".into());
    wrong_java(&t, ctx)
        .or_else(|| out_of_memory(&t, &h, ctx))
        .or_else(|| cannot_reserve(&t, ctx))
        .or_else(|| mod_dependency(&t, &who))
        .or_else(|| mixin(&t, &who))
        .or_else(|| duplicate_mods(&t))
        .or_else(|| graphics_driver(&t, &h))
}

fn reason(line: String, kind: &str, fix: Option<Value>) -> Option<Value> {
    let mut v = json!({"line": line, "kind": kind});
    if let Some(f) = fix {
        v["fix"] = f;
    }
    Some(v)
}

fn wrong_java(t: &str, ctx: &ReasonCtx) -> Option<Value> {
    let needed = CLASS_VERSION
        .captures(t)
        .and_then(|c| c[1].parse::<i64>().ok())
        .map(|n| n - 44)
        .or_else(|| {
            REQUIRES_JAVA.captures(t).and_then(|c| {
                c.get(1)
                    .or_else(|| c.get(2))
                    .and_then(|m| m.as_str().parse::<i64>().ok())
            })
        })
        .filter(|n| *n >= 8)?;
    if ctx.java_major.is_some_and(|j| j >= needed) {
        // the instance already runs that Java, so the message would be wrong
        return None;
    }
    let fix = JAVA_RANGE.contains(&needed).then(
        || json!({"type": "set_java", "label": format!("Use Java {needed}"), "major": needed}),
    );
    reason(format!("This needs Java {needed}."), "java", fix)
}

fn out_of_memory(t: &str, h: &str, ctx: &ReasonCtx) -> Option<Value> {
    let hit = [
        "outofmemoryerror",
        "java heap space",
        "gc overhead limit exceeded",
    ]
    .iter()
    .any(|n| t.contains(n))
        || [
            "out of memory error",
            "insufficient memory for the java runtime",
        ]
        .iter()
        .any(|n| h.contains(n));
    if !hit {
        return None;
    }
    // about 1.5 times the current memory, in whole GB, never above 60% of the computer's RAM, at least 4 GB
    let want_mb = (ctx.memory_mb * 3 + 1) / 2;
    let mut gb = (want_mb + GB - 1) / GB;
    if let Some(sys) = ctx.system_mb.filter(|s| *s > 0) {
        gb = gb.min(sys * 6 / 10 / GB);
    }
    let gb = gb.max(4);
    if gb * GB <= ctx.memory_mb {
        return reason(
            "Out of memory. This computer has no spare memory to give the game.".into(),
            "out_of_memory",
            None,
        );
    }
    let fix =
        json!({"type": "set_memory", "label": format!("Raise memory to {gb} GB"), "mb": gb * GB});
    reason(
        format!("Out of memory. Raise memory to {gb} GB."),
        "out_of_memory",
        Some(fix),
    )
}

fn cannot_reserve(t: &str, ctx: &ReasonCtx) -> Option<Value> {
    let hit = [
        "could not reserve enough space",
        "invalid maximum heap size",
    ]
    .iter()
    .any(|n| t.contains(n));
    if !hit {
        return None;
    }
    let cur = ctx.memory_mb;
    // two thirds of the current memory, in whole 512 MB steps, at least 1 GB
    let lower = ((cur * 2 / 3) / 512 * 512).max(GB);
    if lower >= cur {
        return reason(
            format!(
                "Not enough free memory for {}. Close other programs, then try again.",
                gb_text(cur)
            ),
            "not_enough_memory",
            None,
        );
    }
    let fix = json!({"type": "set_memory", "label": format!("Lower memory to {}", gb_text(lower)), "mb": lower});
    reason(
        format!(
            "Not enough free memory for {}. Lower memory to {}.",
            gb_text(cur),
            gb_text(lower)
        ),
        "not_enough_memory",
        Some(fix),
    )
}

fn mod_dependency(t: &str, who: &str) -> Option<Value> {
    let hit = [
        "incompatible mods found",
        "requires version",
        "missing or unsupported mandatory dependencies",
        "depends on",
    ]
    .iter()
    .any(|n| t.contains(n));
    hit.then(|| format!("{who} needs another mod or a different version."))
        .and_then(|l| reason(l, "mod_dependency", None))
}

fn mixin(t: &str, who: &str) -> Option<Value> {
    let hit = [
        "mixin apply failed",
        "mixinapplyerror",
        "invalidmixinexception",
    ]
    .iter()
    .any(|n| t.contains(n));
    hit.then(|| format!("{who} doesn't work with this Minecraft version."))
        .and_then(|l| reason(l, "mixin", None))
}

fn duplicate_mods(t: &str) -> Option<Value> {
    let hit = [
        "duplicate mod",
        "duplicatemodsfoundexception",
        "duplicate mods",
    ]
    .iter()
    .any(|n| t.contains(n));
    hit.then(|| {
        reason(
            "Two copies of the same mod are installed.".into(),
            "duplicate_mods",
            None,
        )
    })
    .flatten()
}

fn graphics_driver(t: &str, h: &str) -> Option<Value> {
    let in_report = [
        "pixel format not accelerated",
        "glfw error 65542",
        "wgl: the driver does not appear to support opengl",
    ]
    .iter()
    .any(|n| t.contains(n));
    let in_hs_err = h.contains("exception_access_violation")
        && ["atio6axx", "nvoglv", "ig9icd", "ig75icd"]
            .iter()
            .any(|d| h.contains(d));
    if !(in_report || in_hs_err) {
        return None;
    }
    reason(
        "The graphics driver crashed. Update your graphics driver.".into(),
        "graphics_driver",
        None,
    )
}

/// Memory in words a player reads: "4 GB", "1.5 GB", "512 MB".
fn gb_text(mb: i64) -> String {
    if mb >= GB && mb % GB == 0 {
        format!("{} GB", mb / GB)
    } else if mb >= GB {
        format!("{:.1} GB", mb as f64 / GB as f64)
    } else {
        format!("{mb} MB")
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(first) => first.to_uppercase().chain(c).collect(),
        None => "A mod".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(memory_mb: i64, system_mb: Option<i64>, java_major: Option<i64>) -> ReasonCtx {
        ReasonCtx {
            memory_mb,
            system_mb,
            java_major,
        }
    }

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn line(v: &Option<Value>) -> &str {
        v.as_ref().unwrap()["line"].as_str().unwrap()
    }

    #[test]
    fn class_version_needs_newer_java_with_fix() {
        let log = "---- Minecraft Crash Report ----\n\
            Caused by: java.lang.UnsupportedClassVersionError: com/example/Mod has been compiled by a more recent version of the Java Runtime (class file version 65.0), this version of the Java Runtime only recognizes class file versions up to 61.0";
        let r = explain(log, None, Some(1), &[], &ctx(4096, Some(16384), Some(17)));
        let r = r.unwrap();
        assert_eq!(r["line"], "This needs Java 21.");
        assert_eq!(r["kind"], "java");
        assert_eq!(r["fix"]["type"], "set_java");
        assert_eq!(r["fix"]["major"], 21);
        assert_eq!(r["fix"]["label"], "Use Java 21");
    }

    #[test]
    fn class_version_is_skipped_when_instance_already_runs_that_java() {
        let log = "UnsupportedClassVersionError (class file version 65.0)";
        assert!(explain(log, None, None, &[], &ctx(4096, None, Some(21))).is_none());
        // an older Java than needed still triggers
        let r = explain(log, None, None, &[], &ctx(4096, None, Some(17)));
        assert_eq!(line(&r), "This needs Java 21.");
    }

    #[test]
    fn requires_java_patterns() {
        let a = explain(
            "Mod X requires Java 17 to run",
            None,
            None,
            &[],
            &ctx(4096, None, None),
        );
        assert_eq!(line(&a), "This needs Java 17.");
        let b = explain(
            "Requires Java 21 or newer",
            None,
            None,
            &[],
            &ctx(4096, None, None),
        );
        assert_eq!(line(&b), "This needs Java 21.");
        // a value outside the Java range gets the line but no fix
        let c = explain("requires java 60", None, None, &[], &ctx(4096, None, None));
        assert_eq!(line(&c), "This needs Java 60.");
        assert!(c.unwrap().get("fix").is_none());
    }

    #[test]
    fn java_wins_over_memory() {
        let log = "OutOfMemoryError: Java heap space (class file version 65.0)";
        let r = explain(log, None, None, &[], &ctx(4096, Some(16384), None));
        assert_eq!(r.unwrap()["kind"], "java");
    }

    #[test]
    fn out_of_memory_raises_memory_to_next_gb() {
        let log = "[Render thread/ERROR]: Failed to load\njava.lang.OutOfMemoryError: Java heap space\n\tat net.minecraft.client.Minecraft.run";
        let r = explain(log, None, Some(1), &[], &ctx(4096, Some(16384), None)).unwrap();
        assert_eq!(r["line"], "Out of memory. Raise memory to 6 GB.");
        assert_eq!(r["kind"], "out_of_memory");
        assert_eq!(r["fix"]["type"], "set_memory");
        assert_eq!(r["fix"]["mb"], 6144);
    }

    #[test]
    fn out_of_memory_capped_by_system_ram() {
        // 1.5 x 4096 = 6 GB, but 60% of 8 GB is 4 GB, which is the current memory: nothing to raise to
        let r = explain(
            "GC overhead limit exceeded",
            None,
            None,
            &[],
            &ctx(4096, Some(8192), None),
        )
        .unwrap();
        assert_eq!(
            r["line"],
            "Out of memory. This computer has no spare memory to give the game."
        );
        assert!(r.get("fix").is_none());
        // 60% of 12 GB is 7.2 GB: the 6 GB target still fits
        let r = explain(
            "GC overhead limit exceeded",
            None,
            None,
            &[],
            &ctx(4096, Some(12288), None),
        )
        .unwrap();
        assert_eq!(r["fix"]["mb"], 6144);
        // a smaller computer still never drops the suggestion below the 4 GB floor
        let r = explain(
            "OutOfMemoryError",
            None,
            None,
            &[],
            &ctx(2048, Some(6144), None),
        )
        .unwrap();
        assert_eq!(r["line"], "Out of memory. Raise memory to 4 GB.");
        assert_eq!(r["fix"]["mb"], 4096);
    }

    #[test]
    fn out_of_memory_from_hs_err() {
        let hs = "# There is insufficient memory for the Java Runtime Environment to continue.\n# Native memory allocation (mmap) failed";
        let r = explain("", Some(hs), Some(134), &[], &ctx(8192, Some(32768), None)).unwrap();
        assert_eq!(r["kind"], "out_of_memory");
        assert_eq!(r["line"], "Out of memory. Raise memory to 12 GB.");
        let hs2 = "# A fatal error has been detected by the Java Runtime Environment:\n# Out of Memory Error (allocation.cpp:44)";
        assert!(explain("", Some(hs2), None, &[], &ctx(8192, Some(32768), None)).is_some());
    }

    #[test]
    fn cannot_reserve_lowers_memory() {
        let log = "Error occurred during initialization of VM\nCould not reserve enough space for 8388608KB object heap";
        let r = explain(log, None, Some(1), &[], &ctx(8192, Some(16384), None)).unwrap();
        assert_eq!(
            r["line"],
            "Not enough free memory for 8 GB. Lower memory to 5 GB."
        );
        assert_eq!(r["kind"], "not_enough_memory");
        assert_eq!(r["fix"]["type"], "set_memory");
        assert_eq!(r["fix"]["mb"], 5120);
        assert_eq!(r["fix"]["label"], "Lower memory to 5 GB");
    }

    #[test]
    fn cannot_reserve_with_small_memory_has_no_fix() {
        let r = explain(
            "Invalid maximum heap size: -Xmx512m",
            None,
            None,
            &[],
            &ctx(1024, None, None),
        )
        .unwrap();
        assert_eq!(
            r["line"],
            "Not enough free memory for 1 GB. Close other programs, then try again."
        );
        assert!(r.get("fix").is_none());
    }

    #[test]
    fn gb_text_reads_naturally() {
        assert_eq!(gb_text(4096), "4 GB");
        assert_eq!(gb_text(1536), "1.5 GB");
        assert_eq!(gb_text(512), "512 MB");
    }

    #[test]
    fn incompatible_mods_name_the_first_culprit() {
        let log =
            "A potential solution has been determined:\n\tUpdate sodium\nIncompatible mods found!";
        let r = explain(
            log,
            None,
            None,
            &names(&["sodium", "lithium"]),
            &ctx(4096, None, None),
        )
        .unwrap();
        assert_eq!(
            r["line"],
            "Sodium needs another mod or a different version."
        );
        assert_eq!(r["kind"], "mod_dependency");
        assert!(r.get("fix").is_none());
    }

    #[test]
    fn missing_dependency_without_culprit_says_a_mod() {
        let log = "Mod 'Iris' (iris) requires version 1.6 of mod fabric-api, which is missing";
        let r = explain(log, None, None, &[], &ctx(4096, None, None));
        assert_eq!(line(&r), "A mod needs another mod or a different version.");
    }

    #[test]
    fn mixin_failure_names_the_mod() {
        let log = "org.spongepowered.asm.mixin.transformer.throwables.MixinApplyError: Mixin apply failed optifine.mixins.json:render.MixinWorld from mod optifine";
        let r = explain(
            log,
            None,
            None,
            &names(&["optifine"]),
            &ctx(4096, None, None),
        )
        .unwrap();
        assert_eq!(
            r["line"],
            "Optifine doesn't work with this Minecraft version."
        );
        assert_eq!(r["kind"], "mixin");
        let bare = explain(
            "InvalidMixinException: boom",
            None,
            None,
            &[],
            &ctx(4096, None, None),
        );
        assert_eq!(
            line(&bare),
            "A mod doesn't work with this Minecraft version."
        );
    }

    #[test]
    fn duplicate_mods_have_no_fix() {
        let log = "net.fabricmc.loader.impl.FormattedException: Duplicate mod ID found: sodium";
        let r = explain(log, None, None, &[], &ctx(4096, None, None)).unwrap();
        assert_eq!(r["line"], "Two copies of the same mod are installed.");
        assert_eq!(r["kind"], "duplicate_mods");
        assert!(r.get("fix").is_none());
        let forge = explain(
            "DuplicateModsFoundException",
            None,
            None,
            &[],
            &ctx(4096, None, None),
        );
        assert_eq!(forge.unwrap()["kind"], "duplicate_mods");
        let lower = explain(
            "Found duplicate mods in the mods folder",
            None,
            None,
            &[],
            &ctx(4096, None, None),
        );
        assert_eq!(lower.unwrap()["kind"], "duplicate_mods");
    }

    #[test]
    fn graphics_driver_from_report_and_hs_err() {
        let log = "org.lwjgl.LWJGLException: Pixel format not accelerated";
        let r = explain(log, None, None, &[], &ctx(4096, None, None)).unwrap();
        assert_eq!(
            r["line"],
            "The graphics driver crashed. Update your graphics driver."
        );
        assert_eq!(r["kind"], "graphics_driver");
        let glfw = "GLFW error 65542: WGL: The driver does not appear to support OpenGL";
        assert!(explain(glfw, None, None, &[], &ctx(4096, None, None)).is_some());
        let hs = "# EXCEPTION_ACCESS_VIOLATION (0xc0000005)\n# Problematic frame:\n# C  [atio6axx.dll+0x1a2b3c]";
        let r = explain("", Some(hs), None, &[], &ctx(4096, None, None)).unwrap();
        assert_eq!(r["kind"], "graphics_driver");
        // an access violation in game code is not a driver problem
        let other = "# EXCEPTION_ACCESS_VIOLATION\n# C  [libjvm.so+0x1234]";
        assert!(explain("", Some(other), None, &[], &ctx(4096, None, None)).is_none());
    }

    #[test]
    fn unknown_crash_has_no_reason() {
        let log = "java.lang.NullPointerException: Cannot invoke \"String.length()\" because \"name\" is null";
        assert!(explain(log, None, Some(1), &[], &ctx(4096, Some(16384), Some(21))).is_none());
        assert!(explain("", None, Some(1), &[], &ctx(4096, None, None)).is_none());
    }

    #[test]
    fn realistic_report_with_several_clues_uses_priority_order() {
        // a Fabric report: a mod needs a newer Java and the heap is also too small; Java comes first
        let log = "---- Minecraft Crash Report ----\nDescription: Mod loading error\n\
            java.lang.UnsupportedClassVersionError: Failed to load class (class file version 66.0)\n\
            Incompatible mods found\n\tMissing or unsupported mandatory dependencies";
        let r = explain(
            log,
            None,
            Some(1),
            &names(&["lithium"]),
            &ctx(2048, Some(8192), Some(17)),
        )
        .unwrap();
        assert_eq!(r["kind"], "java");
        assert_eq!(r["line"], "This needs Java 22.");
    }
}
