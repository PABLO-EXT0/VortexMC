//! health_rules/*: one small rule per concern. Each is a port of the Python module of the same name; the findings must
//! be identical (they were checked against the Python original before it was archived).

#![allow(clippy::type_complexity)]
use crate::base::*;
use crate::ranges::{is_release, matches, ps, show};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::sync::LazyLock;
use vx_core::security::risky_jvm_args;
use vx_game::launch::command::split_args;

pub const RULES_VERSION: &str = "1";
pub const HORIZON_RULES_VERSION: &str = "1";
const PLATFORM: [&str; 10] = [
    "minecraft",
    "java",
    "fabricloader",
    "fabric-loader",
    "quilt_loader",
    "quilt-loader",
    "forge",
    "neoforge",
    "fml",
    "javafml",
];

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn plural(n: usize) -> &'static str {
    if n != 1 {
        "s"
    } else {
        ""
    }
}

fn m_version(m: &Mod, acc: &[&str]) -> String {
    m.meta(acc)
        .map(|x| s(&x["version"]).to_string())
        .unwrap_or_default()
}

// ---------------------------------------------------------------- files
pub struct Files;
impl Rule for Files {
    fn id(&self) -> &'static str {
        "files"
    }
    fn run(&self, ctx: &Ctx) -> Vec<Value> {
        let Some(state) = ctx.files.as_ref().filter(|f| {
            vx_core::bridge::truthy(&f["installed"]) && vx_core::bridge::truthy(&f["problems"])
        }) else {
            return vec![];
        };
        let problems = state["problems"].as_array().cloned().unwrap_or_default();
        let (loader, other): (Vec<&Value>, Vec<&Value>) =
            problems.iter().partition(|p| p["kind"] == "loader");
        let mut out = vec![];
        if !loader.is_empty() {
            out.push(finding("files_loader", "red", "Loader files are missing",
                &format!("{} and {} more were made when the loader was installed and are gone. The game cannot start without them.", s(&loader[0]["name"]), loader.len() - 1),
                simple(&[], vec![json!({"type": "reinstall_loader", "label": "Reinstall the loader"})], "")));
        }
        if !other.is_empty() {
            let kind = |k: &str| match k {
                "client" => "the game",
                "library" => "libraries",
                "asset" => "sounds and textures",
                "natives" => "native libraries",
                _ => "loader files",
            };
            let kinds: BTreeSet<&str> = other.iter().map(|p| kind(s(&p["kind"]))).collect();
            let n = state["counts"]["problems"]
                .as_u64()
                .map(|x| x as usize)
                .unwrap_or(other.len());
            out.push(finding("files_damaged", "amber", &format!("{n} game file{} missing or damaged", plural(n)),
                &format!("Affected: {}. Launching downloads missing ones again (needs internet); Repair also checks every file's contents.", kinds.into_iter().collect::<Vec<_>>().join(", ")),
                simple(&[], vec![json!({"type": "repair", "label": "Repair game files"})], "")));
        }
        out
    }
}

// ---------------------------------------------------------------- mcloader
const LOADER_IDS: [(&str, &[&str]); 4] = [
    ("fabric", &["fabricloader", "fabric-loader"]),
    ("quilt", &["quilt_loader", "quilt-loader"]),
    ("forge", &["forge"]),
    ("neoforge", &["neoforge"]),
];

fn raw(
    rule_id: &str,
    severity: &str,
    title: &str,
    detail: &str,
    fix: Value,
    evidence: &str,
) -> Value {
    json!({"rule_id": rule_id, "severity": severity, "title": title, "detail": detail, "fix": fix, "evidence": evidence})
}

pub struct McLoader;
impl Rule for McLoader {
    fn id(&self) -> &'static str {
        "mcloader"
    }

    fn check_mod(
        &self,
        m: &Mod,
        mc: &str,
        loader: &str,
        lv: &str,
        accepted: &[&str],
    ) -> Vec<Value> {
        if let Some(_e) = &m.error {
            let sev = if loader == "forge" || loader == "neoforge" {
                "red"
            } else {
                "amber"
            };
            return vec![raw(
                "bad_jar",
                sev,
                &format!("{} is not a readable mod file", m.file),
                "The file is damaged or is not a .jar. The loader may stop when it reaches it.",
                json!("disable"),
                "heuristic",
            )];
        }
        if m.variants.as_object().is_none_or(|o| o.is_empty()) {
            if let Some(v) = ps(mc, false) {
                if loader == "forge"
                    && v.0[0] == 1
                    && v.0.iter().take(2).cloned().collect::<Vec<_>>() < vec![1, 13]
                {
                    return vec![];
                } // Forge before 1.13 uses mcmod.info, which is not read
            }
            return vec![raw("no_metadata", "blue", &format!("No mod information found in {}", m.file),
                "It may be a library, or built for a loader VortexMC does not read. Check it if the game does not list it.", Value::Null, "heuristic")];
        }
        let meta = m.meta(accepted);
        if meta.is_none_or(|x| !accepted.contains(&s(&x["loader"]))) {
            let mut names: Vec<String> = m.variants.as_object().unwrap().keys().cloned().collect();
            names.sort();
            let names = names
                .iter()
                .map(|x| loader_name(x))
                .collect::<Vec<_>>()
                .join(" and ");
            let mine = if loader.is_empty() {
                "plain Minecraft".to_string()
            } else {
                loader_name(loader)
            };
            return vec![raw("wrong_loader", "red", &format!("Built for {names}, but this instance uses {mine}"),
                &format!("The jar only contains {names} metadata, so {mine} will not load it (or stops with an error)."), json!("disable"), "declared")];
        }
        let meta = meta.unwrap();
        let mut out = vec![];
        for need in meta["needs"].as_array().into_iter().flatten() {
            if need["id"] == "minecraft"
                && is_release(&json!(mc))
                && matches(s(&meta["loader"]), &need["range"], &json!(mc)) == Some(false)
            {
                out.push(raw(
                    "wrong_mc",
                    "red",
                    &format!(
                        "Made for Minecraft {}, this instance is {mc}",
                        show(&need["range"])
                    ),
                    &format!(
                        "The mod declares it needs Minecraft {}.",
                        show(&need["range"])
                    ),
                    json!("wrong_mc"),
                    "declared",
                ));
            }
            let ids = LOADER_IDS
                .iter()
                .find(|(l, _)| *l == loader)
                .map(|(_, i)| *i)
                .unwrap_or(&[]);
            if ids.contains(&s(&need["id"]))
                && meta["loader"] == loader
                && !lv.is_empty()
                && matches(loader, &need["range"], &json!(lv)) == Some(false)
            {
                out.push(raw(
                    "old_loader",
                    "red",
                    &format!(
                        "Needs {} {}, this instance has {lv}",
                        loader_name(loader),
                        show(&need["range"])
                    ),
                    &format!(
                        "The mod declares it needs {} {}.",
                        loader_name(loader),
                        show(&need["range"])
                    ),
                    json!("old_loader"),
                    "declared",
                ));
            }
        }
        for bad in meta["incompat"].as_array().into_iter().flatten() {
            if bad["id"] == "minecraft"
                && bad["hard"] == true
                && is_release(&json!(mc))
                && matches(s(&meta["loader"]), &bad["range"], &json!(mc)) == Some(true)
            {
                out.push(raw(
                    "wrong_mc",
                    "red",
                    &format!("Declares it does not work with Minecraft {mc}"),
                    &format!("The mod lists Minecraft {} as broken.", show(&bad["range"])),
                    json!("wrong_mc"),
                    "declared",
                ));
            }
        }
        out
    }

    fn run(&self, ctx: &Ctx) -> Vec<Value> {
        let mut out = vec![];
        for m in ctx.enabled() {
            for r in ctx.per_mod.get(&m.path).into_iter().flatten() {
                if r["rule_id"] == "sides_server_only" {
                    continue;
                }
                let fixes = match s(&r["fix"]) {
                    "old_loader" => vec![
                        json!({"type": "update_loader", "label": format!("Update {}", loader_name(&ctx.loader)), "loader": ctx.loader}),
                        disable(&[m], ""),
                    ],
                    "wrong_mc" => {
                        let first = if vx_core::bridge::truthy(&m.entry["project_id"]) {
                            json!({"type": "update", "label": format!("Update {}", m.title()), "path": m.path})
                        } else {
                            json!({"type": "find", "label": "Find a matching version", "query": m.title()})
                        };
                        vec![first, disable(&[m], "")]
                    }
                    "disable" => vec![disable(&[m], "")],
                    _ => vec![],
                };
                out.push(finding(
                    s(&r["rule_id"]),
                    s(&r["severity"]),
                    s(&r["title"]),
                    s(&r["detail"]),
                    Opts {
                        mods: &[m],
                        evidence: s(&r["evidence"]),
                        fixes,
                        key: "",
                    },
                ));
            }
        }
        if ctx.loader.is_empty() && !ctx.horizon {
            let jars: Vec<&Mod> = ctx
                .enabled()
                .into_iter()
                .filter(|m| m.error.is_none())
                .collect();
            if !jars.is_empty() {
                out.push(finding("no_loader", "amber", &format!("{} mod file{} but no mod loader", jars.len(), plural(jars.len())),
                    "Plain Minecraft does not load mods. Choose Fabric, Quilt, Forge or NeoForge in the Mod loader card.", Opts { mods: &jars[..jars.len().min(6)], evidence: "declared", fixes: vec![], key: "" }));
            }
        }
        out
    }
}

// ---------------------------------------------------------------- sides
pub struct Sides;
impl Rule for Sides {
    fn id(&self) -> &'static str {
        "sides"
    }
    fn check_mod(&self, m: &Mod, _mc: &str, _l: &str, _lv: &str, accepted: &[&str]) -> Vec<Value> {
        let meta = if m.variants.as_object().is_some_and(|o| !o.is_empty()) {
            m.meta(accepted)
        } else {
            None
        };
        if meta.is_some_and(|x| x["side"] == "server") {
            return vec![raw("sides_server_only", "amber", &format!("{} is for servers only", m.title()),
                "The mod declares it runs on dedicated servers only, so it does nothing in the game you play here.", json!("disable"), "declared")];
        }
        vec![]
    }
    fn run(&self, ctx: &Ctx) -> Vec<Value> {
        let mut out = vec![];
        for m in ctx.enabled() {
            for r in ctx
                .per_mod
                .get(&m.path)
                .into_iter()
                .flatten()
                .filter(|r| r["rule_id"] == "sides_server_only")
            {
                out.push(finding(
                    s(&r["rule_id"]),
                    s(&r["severity"]),
                    s(&r["title"]),
                    s(&r["detail"]),
                    Opts {
                        mods: &[m],
                        evidence: s(&r["evidence"]),
                        fixes: vec![disable(&[m], "")],
                        key: "",
                    },
                ));
            }
        }
        out
    }
}

// ---------------------------------------------------------------- deps
pub struct Deps;

type Provided<'a> = Vec<(String, Vec<(&'a Mod, bool)>)>;

fn get<'a>(v: &Provided<'a>, k: &str) -> Option<Vec<(&'a Mod, bool)>> {
    v.iter().find(|(x, _)| x == k).map(|(_, y)| y.clone())
}

fn provided<'a>(mods: &[&'a Mod], acc: &[&str]) -> Vec<(String, Vec<(&'a Mod, bool)>)> {
    let mut out: Vec<(String, Vec<(&Mod, bool)>)> = vec![];
    for m in mods {
        let Some(meta) = m.meta(acc).filter(|_| m.error.is_none()) else {
            continue;
        };
        let own = s(&meta["id"]).to_string();
        let mut ids: Vec<String> = meta["ids"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|x| s(x).to_string())
            .collect();
        if own == "quilted_fabric_api" {
            ids.push("fabric-api".into());
            ids.push("fabric".into())
        }
        for mid in ids {
            let is_own = mid == own;
            match out.iter_mut().find(|(k, _)| *k == mid) {
                Some((_, v)) => v.push((m, is_own)),
                None => out.push((mid, vec![(m, is_own)])),
            }
        }
    }
    out
}

impl Rule for Deps {
    fn id(&self) -> &'static str {
        "deps"
    }
    fn run(&self, ctx: &Ctx) -> Vec<Value> {
        let acc = ctx.accepted();
        let enabled = ctx.enabled();
        let have = provided(&enabled, &acc);
        let off_mods: Vec<&Mod> = ctx.mods.iter().filter(|m| !m.enabled).collect();
        let off = provided(&off_mods, &acc);
        let mut missing: Vec<(String, Vec<(&Mod, Value)>)> = vec![];
        let mut wrong: Vec<((String, String), (&Mod, &Mod, Value))> = vec![];
        for m in &enabled {
            let Some(meta) = m.meta(&acc).filter(|x| acc.contains(&s(&x["loader"]))) else {
                continue;
            };
            for need in meta["needs"].as_array().into_iter().flatten() {
                let mid = s(&need["id"]);
                if PLATFORM.contains(&mid) || mid == "java" {
                    continue;
                }
                let Some(h) = get(&have, mid) else {
                    match missing.iter_mut().find(|(k, _)| k == mid) {
                        Some((_, v)) => v.push((m, need.clone())),
                        None => missing.push((mid.to_string(), vec![(m, need.clone())])),
                    }
                    continue;
                };
                let owners: Vec<&Mod> = h
                    .iter()
                    .filter(|(p, own)| *own && !m_version(p, &acc).is_empty())
                    .map(|(p, _)| *p)
                    .collect();
                if !owners.is_empty()
                    && !owners.iter().any(|p| {
                        matches(
                            s(&meta["loader"]),
                            &need["range"],
                            &json!(m_version(p, &acc)),
                        )
                        .is_none_or(|b| b)
                    })
                {
                    let key = (m.path.clone(), mid.to_string());
                    let val = (*m, owners[0], need.clone());
                    match wrong.iter_mut().find(|(k, _)| *k == key) {
                        Some((_, v)) => *v = val,
                        None => wrong.push((key, val)),
                    }
                }
            }
        }
        let mut out = vec![];
        for (mid, users) in &missing {
            let mods: Vec<&Mod> = users.iter().map(|(m, _)| *m).collect();
            let names = mods
                .iter()
                .take(3)
                .map(|m| m.title())
                .collect::<Vec<_>>()
                .join(", ")
                + if mods.len() > 3 { "…" } else { "" };
            let verb = if mods.len() == 1 { "needs" } else { "need" };
            let (mut detail, mut fixes) = (
                format!("{names} {verb} the mod \"{mid}\" and it is not installed."),
                vec![json!({"type": "find", "label": format!("Find {mid}"), "query": mid})],
            );
            if let Some(o) = get(&off, mid) {
                let provider = o[0].0;
                detail = format!("{names} {verb} {}, which is turned off.", provider.title());
                fixes = vec![enable(&[provider])];
            }
            out.push(finding(
                "missing_dependency",
                "red",
                &format!("Missing dependency: {mid}"),
                &detail,
                Opts {
                    mods: &mods,
                    evidence: "declared",
                    fixes,
                    key: mid,
                },
            ));
        }
        for ((_, mid), (m, provider, need)) in &wrong {
            let fixes = if vx_core::bridge::truthy(&provider.entry["project_id"]) {
                vec![
                    json!({"type": "update", "label": format!("Update {}", provider.title()), "path": provider.path}),
                ]
            } else {
                vec![json!({"type": "find", "label": format!("Find {mid}"), "query": mid})]
            };
            out.push(finding(
                "dependency_version",
                "red",
                &format!("{} needs {mid} {}", m.title(), show(&need["range"])),
                &format!(
                    "{} {} is installed, which is outside the range {} that {} declares.",
                    provider.title(),
                    m_version(provider, &acc),
                    show(&need["range"]),
                    m.title()
                ),
                Opts {
                    mods: &[m, provider],
                    evidence: "declared",
                    fixes,
                    key: mid,
                },
            ));
        }
        out
    }
}

// ---------------------------------------------------------------- duplicates
pub struct Duplicates;
impl Rule for Duplicates {
    fn id(&self) -> &'static str {
        "duplicates"
    }
    fn run(&self, ctx: &Ctx) -> Vec<Value> {
        let acc = ctx.accepted();
        let mut groups: Vec<(String, Vec<&Mod>)> = vec![];
        for m in ctx.enabled() {
            if let Some(meta) = m.meta(&acc).filter(|_| m.error.is_none()) {
                let id = s(&meta["id"]).to_string();
                match groups.iter_mut().find(|(k, _)| *k == id) {
                    Some((_, g)) => g.push(m),
                    None => groups.push((id, vec![m])),
                }
            }
        }
        let mut out = vec![];
        for (mid, group) in groups {
            if group.len() < 2 {
                continue;
            }
            let mut ordered = group.clone();
            let key = |m: &Mod| {
                let v = ps(&m_version(m, &acc), false);
                (v.is_some(), v.map(|x| x.0).unwrap_or_default(), m.mtime)
            };
            ordered.sort_by(|a, b| {
                let (x, y) = (key(a), key(b));
                y.0.cmp(&x.0)
                    .then(y.1.cmp(&x.1))
                    .then(y.2.partial_cmp(&x.2).unwrap())
            });
            let names = ordered
                .iter()
                .take(3)
                .map(|m| {
                    format!("{} {}", m.title(), m_version(m, &acc))
                        .trim()
                        .to_string()
                })
                .collect::<Vec<_>>()
                .join(" and ");
            let same = group
                .iter()
                .map(|m| m.sha1.as_str())
                .collect::<BTreeSet<_>>()
                .len()
                == 1;
            let why = if same {
                "These are identical files."
            } else {
                "They are different versions of one mod."
            };
            let fixes: Vec<Value> = ordered[1..]
                .iter()
                .rev()
                .map(|m| {
                    disable(
                        &[m],
                        &format!("Turn off {}", m.file)
                            .chars()
                            .take(60)
                            .collect::<String>(),
                    )
                })
                .take(3)
                .collect();
            out.push(finding("duplicate", "red", &format!("{names} are the same mod"),
                &format!("Both use the mod id \"{mid}\". {why} The loader refuses to start with the same id twice."), Opts { mods: &group, evidence: "declared", fixes, key: &mid }));
        }
        out
    }
}

// ---------------------------------------------------------------- conflicts
pub struct Conflicts;
fn pair(rule: &str, sev: &str, a: &Mod, b: &Mod, detail: &str) -> Value {
    finding(
        rule,
        sev,
        &format!("{} does not work with {}", a.title(), b.title()),
        detail,
        Opts {
            mods: &[a, b],
            evidence: "declared",
            fixes: vec![disable(&[a], ""), disable(&[b], "")],
            key: "",
        },
    )
}
impl Rule for Conflicts {
    fn id(&self) -> &'static str {
        "conflicts"
    }
    fn run(&self, ctx: &Ctx) -> Vec<Value> {
        let acc = ctx.accepted();
        let enabled = ctx.enabled();
        let mut out: Vec<Value> = vec![];
        let add = |p: Value, out: &mut Vec<Value>| {
            if !out.iter().any(|x| x["id"] == p["id"]) {
                out.push(p)
            }
        };
        for a in &enabled {
            let Some(meta) = a
                .meta(&acc)
                .filter(|x| a.error.is_none() && acc.contains(&s(&x["loader"])))
            else {
                continue;
            };
            for bad in meta["incompat"].as_array().into_iter().flatten() {
                let bid = s(&bad["id"]);
                if [
                    "minecraft",
                    "java",
                    "fabricloader",
                    "fabric-loader",
                    "quilt_loader",
                    "quilt-loader",
                    "forge",
                    "neoforge",
                ]
                .contains(&bid)
                {
                    continue;
                }
                for b in &enabled {
                    let Some(bm) = b.meta(&acc) else { continue };
                    if std::ptr::eq(*a, *b)
                        || !bm["ids"]
                            .as_array()
                            .is_some_and(|ids| ids.iter().any(|i| i == bid))
                    {
                        continue;
                    }
                    if bad["range"] != "*"
                        && (bm["id"] != bad["id"]
                            || matches(s(&meta["loader"]), &bad["range"], &bm["version"])
                                != Some(true))
                    {
                        continue;
                    }
                    let hard = bad["hard"] == true;
                    let span = if bad["range"] == "*" {
                        String::new()
                    } else {
                        format!(" {}", show(&bad["range"]))
                    };
                    let verb = if hard { "breaks" } else { "may conflict with" };
                    let p = pair(
                        "declared_conflict",
                        if hard { "red" } else { "amber" },
                        a,
                        b,
                        &format!("{} declares that it {verb} {}{span}.", a.title(), b.title()),
                    );
                    add(p, &mut out);
                }
            }
        }
        let by_project: Vec<(&str, &Mod)> = enabled
            .iter()
            .filter(|m| vx_core::bridge::truthy(&m.entry["project_id"]))
            .map(|m| (s(&m.entry["project_id"]), *m))
            .collect();
        for a in &enabled {
            for pid in ctx
                .remote
                .get(s(&a.entry["version_id"]))
                .into_iter()
                .flatten()
            {
                if let Some((_, b)) = by_project.iter().rev().find(|(p, _)| p == pid) {
                    if !std::ptr::eq(*a, *b) {
                        add(
                            pair(
                                "modrinth_incompatible",
                                "red",
                                a,
                                b,
                                &format!(
                                    "Modrinth lists {} as incompatible with this version of {}.",
                                    b.title(),
                                    a.title()
                                ),
                            ),
                            &mut out,
                        );
                    }
                }
            }
        }
        out
    }
}

// ---------------------------------------------------------------- mixed
pub struct Mixed;
impl Rule for Mixed {
    fn id(&self) -> &'static str {
        "mixed"
    }
    fn run(&self, ctx: &Ctx) -> Vec<Value> {
        if ctx.loader.is_empty() {
            return vec![];
        }
        let acc = ctx.accepted();
        let (mut mine, mut foreign): (Vec<&Mod>, Vec<(String, Vec<&Mod>)>) = (vec![], vec![]);
        for m in ctx.enabled() {
            let vars = match m.variants.as_object() {
                Some(o) if m.error.is_none() && !o.is_empty() => o,
                _ => continue,
            };
            if vars.keys().any(|k| acc.contains(&k.as_str())) {
                mine.push(m)
            } else {
                let mut keys: Vec<&String> = vars.keys().collect();
                keys.sort();
                let k = keys[0].clone();
                match foreign.iter_mut().find(|(x, _)| *x == k) {
                    Some((_, g)) => g.push(m),
                    None => foreign.push((k, vec![m])),
                }
            }
        }
        if foreign.is_empty() {
            return vec![];
        }
        let mut families: BTreeSet<String> = foreign.iter().map(|(k, _)| k.clone()).collect();
        families.insert(ctx.loader.clone());
        if families.len() < 2 || !(!mine.is_empty() || foreign.len() > 1) {
            return vec![];
        }
        let mut biggest = &foreign[0];
        for f in &foreign {
            if f.1.len() > biggest.1.len() {
                biggest = f
            }
        }
        let other: Vec<&Mod> = foreign
            .iter()
            .flat_map(|(_, g)| g.iter().copied())
            .collect();
        let names = families
            .iter()
            .map(|x| loader_name(x))
            .collect::<Vec<_>>()
            .join(", ");
        let mut fixes = vec![disable(
            &other,
            &format!(
                "Turn off {} mod{} for other loaders",
                other.len(),
                plural(other.len())
            ),
        )];
        if biggest.1.len() > mine.len() {
            fixes.push(json!({"type": "switch_loader", "label": format!("Switch this instance to {}", loader_name(&biggest.0)), "loader": biggest.0}));
        }
        let mut fk: Vec<String> = foreign.iter().map(|(k, _)| k.clone()).collect();
        fk.sort();
        vec![finding(
            "mixed_loaders",
            "red",
            &format!("Mods for different loaders are mixed ({names})"),
            &format!(
                "{} mod{} fit {}; {} are built only for {}.",
                mine.len(),
                plural(mine.len()),
                loader_name(&ctx.loader),
                other.len(),
                fk.iter()
                    .map(|x| loader_name(x))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Opts {
                mods: &other[..other.len().min(8)],
                evidence: "declared",
                fixes,
                key: "mixed",
            },
        )]
    }
}

// ---------------------------------------------------------------- java
/// The Java major version Minecraft `mc` asks for. Version JSON first, then a table; None if unsure (snapshots).
pub fn required_java(mc: &str, meta: Option<&Value>) -> Option<i64> {
    if let Some(st) = meta
        .and_then(|m| m["javaVersion"]["majorVersion"].as_i64())
        .filter(|n| (6..=99).contains(n))
    {
        return Some(st);
    }
    let v = ps(mc, false)?;
    if !v.1.is_empty() {
        return None;
    }
    let n = &v.0;
    if n[0] >= 26 {
        return Some(25);
    }
    if n[0] != 1 {
        return None;
    }
    let (minor, patch) = (
        n.get(1).copied().unwrap_or(0),
        n.get(2).copied().unwrap_or(0),
    );
    Some(if minor <= 16 {
        8
    } else if minor == 17 {
        16
    } else if minor < 20 || (minor == 20 && patch < 5) {
        17
    } else {
        21
    })
}

pub struct Java;
impl Rule for Java {
    fn id(&self) -> &'static str {
        "java"
    }
    fn run(&self, ctx: &Ctx) -> Vec<Value> {
        let mut out = vec![];
        let (need, mine) = (ctx.java_required, ctx.java_info.as_ref());
        let clear = json!({"type": "clear_java", "label": "Let VortexMC choose the Java"});
        if ctx.java_failed {
            let p: String = s(&ctx.instance["java_path"]).chars().take(120).collect();
            return vec![finding(
                "java_broken",
                "red",
                "The Java set for this instance does not run",
                &format!("VortexMC tried to start {p} and it failed."),
                simple(&[], vec![clear], ""),
            )];
        }
        if let (Some(m), Some(n)) = (mine, need) {
            let major = m["major"].as_i64().unwrap_or(0);
            if major < n {
                out.push(finding("java_old", "red", &format!("Java {major} is too old: Minecraft {} needs Java {n}", ctx.mc),
                    &format!("The version's own data asks for Java {n} or newer; this instance is set to Java {major}."),
                    simple(&[], vec![json!({"type": "set_java", "label": format!("Use Java {n}"), "major": n}), clear.clone()], "")));
            } else if n <= 8 && 8 < major {
                out.push(finding("java_new", "amber", &format!("Java {major} may be too new for Minecraft {}", ctx.mc),
                    &format!("Versions that ask for Java {n} often fail to start on newer Java, especially with Forge."),
                    Opts { mods: &[], evidence: "heuristic", fixes: vec![json!({"type": "set_java", "label": format!("Use Java {n}"), "major": n}), clear.clone()], key: "" }));
            }
        }
        if let Some(m) = mine.filter(|m| m["arch"] == "x86") {
            let _ = m;
            let mem = ctx.memory_mb();
            out.push(finding(
                "java_32bit",
                if mem > 1536 { "red" } else { "amber" },
                "This Java is 32-bit",
                &format!(
                    "32-bit Java cannot use more than about 1.5 GB of memory{}",
                    if mem > 1536 {
                        format!(", and this instance asks for {mem} MB.")
                    } else {
                        ".".into()
                    }
                ),
                Opts {
                    mods: &[],
                    evidence: "heuristic",
                    fixes: vec![clear.clone()],
                    key: "",
                },
            ));
        }
        if let Some(jm) = ctx.java_major() {
            let acc = ctx.accepted();
            for m in ctx.enabled() {
                let Some(meta) = m
                    .meta(&acc)
                    .filter(|x| x["loader"] == "fabric" || x["loader"] == "quilt")
                else {
                    continue;
                };
                for n in meta["needs"].as_array().into_iter().flatten() {
                    if n["id"] == "java"
                        && matches(s(&meta["loader"]), &n["range"], &json!(jm.to_string()))
                            == Some(false)
                    {
                        let fit = (jm.max(8)..31).find(|k| {
                            matches(s(&meta["loader"]), &n["range"], &json!(k.to_string()))
                                == Some(true)
                        });
                        out.push(finding("java_mod", "red", &format!("{} needs Java {}, this instance uses Java {jm}", m.title(), show(&n["range"])),
                            &format!("The mod declares it needs Java {}.", show(&n["range"])),
                            simple(&[m], fit.map(|f| vec![json!({"type": "set_java", "label": format!("Use Java {f}"), "major": f})]).unwrap_or_default(), "java")));
                    }
                }
            }
        }
        out
    }
}

// ---------------------------------------------------------------- ram
const STEP: i64 = 512;

/// A sensible -Xmx in MB: more for newer versions and bigger mod lists, never above 75% of the computer's RAM.
pub fn recommend_memory(mc: &str, mod_count: i64, system_mb: Option<i64>) -> i64 {
    let v = ps(mc, false);
    let modern = v.is_some_and(|v| v.0[0] >= 26 || (v.0[0] == 1 && v.0.len() > 1 && v.0[1] >= 17));
    let mut want = (if modern { 2048 } else { 1536 }) + 35 * mod_count;
    want = want.clamp(2048, 8192);
    if let Some(sys) = system_mb.filter(|s| *s != 0) {
        want = want.min((sys as f64 * 0.75) as i64)
    }
    (((want + STEP - 1) / STEP) * STEP).max(1024)
}

pub struct Ram;
impl Rule for Ram {
    fn id(&self) -> &'static str {
        "ram"
    }
    fn run(&self, ctx: &Ctx) -> Vec<Value> {
        let mem = ctx.memory_mb();
        let count = ctx.enabled().iter().filter(|m| m.error.is_none()).count();
        let mut out = vec![];
        let rec = recommend_memory(&ctx.mc, count as i64, ctx.system_mb);
        if (mem as f64) < rec as f64 * 0.65 && mem < rec - STEP {
            let title = if count > 0 {
                format!("{mem} MB of memory is low for {count} mod{}", plural(count))
            } else {
                format!("{mem} MB of memory is low for Minecraft {}", ctx.mc)
            };
            out.push(finding("ram_low", "amber", &title, &format!("About {rec} MB is a safer start for this setup. Too little memory causes stutter and out-of-memory crashes."),
                Opts { mods: &[], evidence: "heuristic", fixes: vec![json!({"type": "set_memory", "label": format!("Use {rec} MB"), "mb": rec})], key: "" }));
        }
        if let Some(sys) = ctx.system_mb.filter(|s| *s != 0) {
            if mem as f64 > sys as f64 * 0.85 {
                let safe = 2048.max(((sys as f64 * 0.6) as i64) / STEP * STEP);
                out.push(finding("ram_high", "amber", &format!("{mem} MB is more than this computer comfortably has"),
                    &format!("This computer has about {sys} MB. Giving the game almost all of it makes everything slow."),
                    Opts { mods: &[], evidence: "heuristic", fixes: vec![json!({"type": "set_memory", "label": format!("Use {safe} MB"), "mb": safe})], key: "" }));
            }
        }
        out
    }
}

// ---------------------------------------------------------------- jvmargs
static GC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^-XX:\+Use(G1|Z|Shenandoah|Parallel|Serial|ConcMarkSweep)GC$").unwrap()
});
static SIZE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-Xm[sx](\d+)([kKmMgG]?)$").unwrap());
const TAKES_VALUE: [&str; 10] = [
    "-cp",
    "-classpath",
    "--class-path",
    "--add-modules",
    "--add-opens",
    "--add-exports",
    "--add-reads",
    "--module-path",
    "-p",
    "--limit-modules",
];

fn mb(arg: &str) -> Option<f64> {
    let c = SIZE.captures(arg)?;
    let n: f64 = c[1].parse().ok()?;
    Some(
        n * match c[2].to_lowercase().as_str() {
            "" => 1.0 / (1024.0 * 1024.0),
            "k" => 1.0 / 1024.0,
            "m" => 1.0,
            _ => 1024.0,
        },
    )
}

fn remove(args: &[String]) -> Value {
    json!({"type": "remove_jvm_args", "label": format!("Remove {}", if args.len() == 1 { "it".to_string() } else { format!("these {}", args.len()) }), "tokens": args})
}

pub struct JvmArgs;
impl Rule for JvmArgs {
    fn id(&self) -> &'static str {
        "jvmargs"
    }
    fn run(&self, ctx: &Ctx) -> Vec<Value> {
        let text = s(&ctx.instance["jvm_args"]);
        if text.trim().is_empty() {
            return vec![];
        }
        let args = match split_args(text) {
            Ok(a) => a,
            Err(e) => {
                return vec![finding(
                    "jvm_invalid",
                    "red",
                    "The JVM arguments cannot be read",
                    &e.message,
                    simple(&[], vec![], ""),
                )]
            }
        };
        let mut out = vec![];
        let values: BTreeSet<&String> = args
            .iter()
            .zip(args.iter().skip(1))
            .filter(|(a, _)| {
                TAKES_VALUE.contains(&a.as_str())
                    || a.as_str() == "--patch-module"
                    || a.as_str() == "--upgrade-module-path"
            })
            .map(|(_, b)| b)
            .collect();
        let stray: Vec<String> = args
            .iter()
            .filter(|a| !a.starts_with(['-', '@']) && !values.contains(a))
            .cloned()
            .collect();
        if !stray.is_empty() {
            let first: String = stray[0].chars().take(40).collect();
            out.push(finding("jvm_stray", "red", &format!("\"{first}\" in the JVM arguments is not an option"),
                "Java treats the first word without a dash as the program to run, so the game cannot start. Options start with a dash, like -Xmx4G.", simple(&[], vec![remove(&stray)], &stray.join(","))));
        }
        if args.iter().any(|a| a == "-jar") {
            out.push(finding(
                "jvm_jar",
                "red",
                "-jar in the JVM arguments stops the game from starting",
                "VortexMC starts the game by its class path; -jar replaces that.",
                simple(&[], vec![remove(&["-jar".to_string()])], "jar"),
            ));
        }
        let gcs: Vec<&String> = args.iter().filter(|a| GC.is_match(a)).collect();
        let kinds: BTreeSet<String> = gcs
            .iter()
            .map(|a| GC.captures(a).unwrap()[1].to_string())
            .collect();
        if kinds.len() > 1 {
            out.push(finding(
                "jvm_gc",
                "red",
                "Two garbage collectors are selected",
                "Java refuses to start when more than one -XX:+Use...GC option is given.",
                simple(
                    &[],
                    vec![remove(
                        &gcs[1..].iter().map(|x| x.to_string()).collect::<Vec<_>>(),
                    )],
                    "gc",
                ),
            ));
        }
        let xms = args.iter().find(|a| a.starts_with("-Xms"));
        let xmx = args.iter().find(|a| a.starts_with("-Xmx"));
        if let Some(x) = xms {
            if mb(x).is_some_and(|v| v != 0.0 && v > ctx.memory_mb() as f64) {
                out.push(finding(
                    "jvm_xms",
                    "red",
                    "-Xms is larger than the memory limit",
                    &format!(
                        "{x} is above the instance's memory ({} MB), and Java refuses to start.",
                        ctx.memory_mb()
                    ),
                    simple(&[], vec![remove(std::slice::from_ref(x))], "xms"),
                ));
            }
        }
        if let Some(x) = xmx {
            out.push(finding("jvm_xmx", "blue", "-Xmx in the JVM arguments is ignored", "VortexMC uses the Memory setting for the maximum heap, so this option has no effect.", simple(&[], vec![remove(std::slice::from_ref(x))], "xmx")));
        }
        let cms: Vec<String> = args
            .iter()
            .filter(|a| *a == "-XX:+UseConcMarkSweepGC")
            .cloned()
            .collect();
        if let (false, Some(jm)) = (cms.is_empty(), ctx.java_major().filter(|j| *j != 0)) {
            if jm >= 14 {
                out.push(finding(
                    "jvm_cms",
                    "amber",
                    "The CMS garbage collector was removed from Java 14 and later",
                    &format!("Java {jm} ignores or rejects this option."),
                    Opts {
                        mods: &[],
                        evidence: "heuristic",
                        fixes: vec![remove(&cms)],
                        key: "cms",
                    },
                ));
            }
        }
        let risky = risky_jvm_args(args.iter().map(String::as_str));
        for level in ["red", "amber"] {
            let hits: Vec<&Value> = risky.iter().filter(|r| r["level"] == level).collect();
            if !hits.is_empty() {
                let names = hits
                    .iter()
                    .take(4)
                    .map(|r| format!("{} ({})", s(&r["arg"]), s(&r["reason"])))
                    .collect::<Vec<_>>()
                    .join("; ");
                out.push(finding(
                    "jvm_risky",
                    level,
                    &format!(
                        "{} JVM argument{} run code or change security",
                        hits.len(),
                        plural(hits.len())
                    ),
                    &format!("Check these are yours: {names}. Imported packs can add them."),
                    Opts {
                        mods: &[],
                        evidence: "heuristic",
                        fixes: vec![remove(
                            &hits
                                .iter()
                                .map(|r| s(&r["arg"]).to_string())
                                .collect::<Vec<_>>(),
                        )],
                        key: level,
                    },
                ));
            }
        }
        out
    }
}

// ---------------------------------------------------------------- crashes
pub struct Crashes;
impl Rule for Crashes {
    fn id(&self) -> &'static str {
        "crashes"
    }
    fn run(&self, ctx: &Ctx) -> Vec<Value> {
        let mut streak: Vec<&Value> = vec![];
        for e in &ctx.crashes {
            if vx_core::bridge::truthy(&e["ok"]) {
                streak.clear()
            } else {
                streak.push(e)
            }
        }
        let Some(last) = streak.last().copied() else {
            return vec![];
        };
        let same = streak
            .iter()
            .filter(|c| c["signature"] == last["signature"])
            .count();
        let acc = ctx.accepted();
        let mut byid: Vec<(String, &Mod)> = vec![];
        for m in ctx.enabled() {
            for mid in m
                .meta(&acc)
                .and_then(|x| x["ids"].as_array())
                .into_iter()
                .flatten()
            {
                if !byid.iter().any(|(k, _)| k == s(mid)) {
                    byid.push((s(mid).to_string(), m))
                }
            }
        }
        let culprits: Vec<&Mod> = last["culprits"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| byid.iter().find(|(k, _)| k == s(c)).map(|(_, m)| *m))
            .take(4)
            .collect();
        let fixes = if culprits.is_empty() {
            vec![json!({"type": "repair", "label": "Check the game files"})]
        } else {
            vec![disable(&culprits, "")]
        };
        let summary = if vx_core::bridge::truthy(&last["summary"]) {
            s(&last["summary"]).to_string()
        } else {
            "the game stopped with an error".into()
        };
        let sig = s(&last["signature"]);
        if same >= 2 || streak.len() >= 3 {
            let title = format!(
                "The game crashed {} times in a row{}",
                if same >= 2 { same } else { streak.len() },
                if same >= 2 { " the same way" } else { "" }
            );
            return vec![finding(
                "repeat_crash",
                "amber",
                &title,
                &format!("Latest: {summary}."),
                Opts {
                    mods: &culprits,
                    evidence: "heuristic",
                    fixes,
                    key: sig,
                },
            )];
        }
        let short: String = summary.chars().take(200).collect();
        vec![finding(
            "last_crash",
            "blue",
            "The last launch crashed",
            &format!("{short}."),
            Opts {
                mods: &culprits,
                evidence: "heuristic",
                fixes,
                key: sig,
            },
        )]
    }
}

pub fn rules() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(Files),
        Box::new(McLoader),
        Box::new(Sides),
        Box::new(Deps),
        Box::new(Duplicates),
        Box::new(Conflicts),
        Box::new(Mixed),
        Box::new(Java),
        Box::new(Ram),
        Box::new(JvmArgs),
        Box::new(Crashes),
    ]
}

/// Raw per-jar findings the engine caches (mcloader and sides).
pub fn per_mod_check(m: &Mod, mc: &str, loader: &str, lv: &str, accepted: &[&str]) -> Vec<Value> {
    let mut out = McLoader.check_mod(m, mc, loader, lv, accepted);
    out.extend(Sides.check_mod(m, mc, loader, lv, accepted));
    out
}

/// Every finding, worst first. A rule that fails is logged and skipped: one bad rule never hides the others.
/// health_rules.HORIZON_RULES
pub fn horizon_rules() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(crate::horizon_rules::HorizonRule),
        Box::new(crate::horizon_rules::HorizonMods),
        Box::new(Crashes),
    ]
}

pub fn run_all(ctx: &Ctx) -> Vec<Value> {
    let mut found: Vec<Value> = vec![];
    for rule in if ctx.horizon {
        horizon_rules()
    } else {
        rules()
    } {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| rule.run(ctx))) {
            Ok(f) => found.extend(f),
            Err(_) => tracing::error!("Health rule {} failed", rule.id()),
        }
    }
    let mut seen = BTreeSet::new();
    let mut unique: Vec<Value> = found
        .into_iter()
        .filter(|f| seen.insert(s(&f["id"]).to_string()))
        .collect();
    unique.sort_by(|a, b| {
        (rank(s(&a["severity"])), s(&a["rule_id"]), s(&a["title"])).cmp(&(
            rank(s(&b["severity"])),
            s(&b["rule_id"]),
            s(&b["title"]),
        ))
    });
    unique
}
