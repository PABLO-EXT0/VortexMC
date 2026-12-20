//! health_rules/horizon.py and horizon_mods.py. Horizon runs a native game: Java mods do nothing there, native mods must
//! agree on one commit, and Horizon's own mods can be the wrong version, taken down, unsigned, duplicated, missing
//! from a pack or waiting for a build. No fix here can compile: the stale-build fix opens the Mods tab.

use crate::base::{finding, Ctx, Mod, Opts, Rule};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn s(v: &Value) -> String {
    vx_content::pystr(v)
}

fn plural(n: usize) -> &'static str {
    if n != 1 {
        "s"
    } else {
        ""
    }
}

/// Pinning mods by the commit they pin, in order; mods with `hooks` follow the others (horizon_build.groups).
fn groups(natives: &[Value]) -> Vec<(String, Vec<String>)> {
    let mut found: Vec<(String, Vec<String>)> = Vec::new();
    for m in natives.iter().filter(|m| m["hooks"].is_null()) {
        let c = s(&m["horizon"]);
        match found.iter_mut().find(|(k, _)| *k == c) {
            Some((_, ids)) => ids.push(s(&m["id"])),
            None => found.push((c, vec![s(&m["id"])])),
        }
    }
    found
}

fn mismatch_text(found: &[(String, Vec<String>)]) -> String {
    let sorted: BTreeMap<&String, &Vec<String>> = found.iter().map(|(c, i)| (c, i)).collect();
    sorted
        .into_iter()
        .map(|(c, ids)| {
            let mut ids = ids.clone();
            ids.sort();
            format!(
                "{} ({})",
                ids.join(", "),
                c.chars().take(7).collect::<String>()
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn opts<'a>(mods: &'a [&'a Mod], evidence: &'a str, fixes: Vec<Value>, key: &'a str) -> Opts<'a> {
    Opts {
        mods,
        evidence,
        fixes,
        key,
    }
}

pub struct HorizonRule;
impl Rule for HorizonRule {
    fn id(&self) -> &'static str {
        "horizon"
    }
    fn run(&self, ctx: &Ctx) -> Vec<Value> {
        if !ctx.horizon {
            return vec![];
        }
        let mut found = vec![];
        let jars: Vec<&Mod> = ctx
            .mods
            .iter()
            .filter(|m| m.error.is_none() || m.file.ends_with(".jar"))
            .collect();
        if !jars.is_empty() {
            let first: Vec<&Mod> = jars.iter().take(6).copied().collect();
            found.push(finding("horizon_java_mods", "amber", &format!("{} Java mod file{} in a Horizon instance", jars.len(), plural(jars.len())),
                "Horizon cannot load Fabric, Quilt, Forge or NeoForge mods. Horizon's own mods go on the Mods tab.", opts(&first, "heuristic", vec![], "")));
        }
        if !ctx.native_error.is_empty() {
            found.push(finding(
                "horizon_native_unreadable",
                "red",
                "A native mod cannot be read",
                &ctx.native_error,
                opts(&[], "declared", vec![], ""),
            ));
        }
        let pinned = groups(&ctx.native_mods);
        if pinned.len() > 1 && ctx.horizon_facts["status"]["state"] != "up_to_date" {
            let text = mismatch_text(&pinned);
            let mut ranked = pinned.clone();
            ranked.sort_by(|a, b| {
                (std::cmp::Reverse(a.1.len()), &a.0).cmp(&(std::cmp::Reverse(b.1.len()), &b.0))
            });
            let mut others: Vec<String> = ranked[1..]
                .iter()
                .flat_map(|(_, ids)| ids.clone())
                .collect();
            others.sort();
            let rows: BTreeMap<String, Value> = ctx.horizon_facts["rows"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|r| (s(&r["id"]), r["file"].clone()))
                .collect();
            let fixes = if others.iter().all(|m| rows.contains_key(m)) {
                vec![
                    json!({"type": "horizon_off", "label": format!("Keep {}, turn off {} other{}", ranked[0].1[0], others.len(), plural(others.len())),
                            "files": others.iter().map(|m| rows[m].clone()).collect::<Vec<_>>()}),
                ]
            } else {
                vec![]
            };
            let pinning: Vec<Mod> = ctx.horizon_facts["rows"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|r| r["kind"] == "native" && r["enabled"] == true && r["hooks"].is_null())
                .map(named)
                .collect();
            let refs: Vec<&Mod> = pinning.iter().collect();
            found.push(finding("horizon_native_commits", "red", "These native mods cannot build together",
                &format!("Every native mod must pin the same Horizon commit: {text}. Turn off all but one group on the Mods tab, or try building anyway there: it may work, but nobody has tested the mix."),
                opts(&refs, "declared", fixes, "")));
        }
        found
    }
}

fn named(row: &Value) -> Mod {
    let title = if vx_core::bridge::truthy(&row["name"]) {
        s(&row["name"])
    } else {
        s(&row["id"])
    };
    Mod {
        path: s(&row["file"]),
        file: String::new(),
        enabled: true,
        size: 0,
        mtime: 0.0,
        sha1: String::new(),
        variants: json!({}),
        error: None,
        entry: json!({"title": title}),
    }
}

fn off(rows: &[&Value], label: &str) -> Value {
    let label = if !label.is_empty() {
        label.to_string()
    } else if rows.len() == 1 {
        format!("Turn off {}", s(&rows[0]["name"]))
    } else {
        format!("Turn off {} mods", rows.len())
    };
    json!({"type": "horizon_off", "label": label, "files": rows.iter().map(|r| r["file"].clone()).collect::<Vec<_>>()})
}

pub struct HorizonMods;
impl Rule for HorizonMods {
    fn id(&self) -> &'static str {
        "horizon_mods"
    }
    fn run(&self, ctx: &Ctx) -> Vec<Value> {
        if !ctx.horizon || !vx_core::bridge::truthy(&ctx.horizon_facts) {
            return vec![];
        }
        let facts = &ctx.horizon_facts;
        let rows: Vec<&Value> = facts["rows"].as_array().into_iter().flatten().collect();
        let on: Vec<&Value> = rows
            .iter()
            .copied()
            .filter(|r| r["enabled"] == true)
            .collect();
        let mut found = vec![];
        for row in &on {
            let compat = &row["compat"];
            // a split pin is the commit rule's finding
            if compat["state"] != "ok"
                && !(row["kind"] == "native" && s(&compat["text"]).contains("other mods"))
            {
                let can_update = vx_core::bridge::truthy(&row["update"])
                    && !vx_core::bridge::truthy(&row["update"]["blocked"]);
                let mut fixes = vec![];
                if can_update {
                    fixes.push(json!({"type": "horizon_update", "label": format!("Update to {}", s(&row["update"]["version"])), "files": [row["file"]]}));
                }
                fixes.push(off(&[row], ""));
                let m = [named(row)];
                let refs: Vec<&Mod> = m.iter().collect();
                found.push(finding(
                    "horizon_mod_version",
                    "amber",
                    &format!("{} does not fit this game", s(&row["name"])),
                    &format!(
                        "{}. The game skips it or fails to start with it.",
                        s(&compat["text"])
                    ),
                    opts(&refs, "declared", fixes, ""),
                ));
            }
            if vx_core::bridge::truthy(&row["revoked"]) {
                let m = [named(row)];
                let refs: Vec<&Mod> = m.iter().collect();
                found.push(finding(
                    "horizon_mod_revoked",
                    "red",
                    &format!("{} was taken down", s(&row["name"])),
                    &format!(
                        "Horizon's registry took this file down: {}",
                        s(&row["revoked"])
                    ),
                    opts(&refs, "declared", vec![off(&[row], "")], ""),
                ));
            }
        }
        let unsigned: Vec<&Value> = on
            .iter()
            .copied()
            .filter(|r| {
                r["kind"] == "native"
                    && r["signature"] == "unsigned"
                    && !vx_core::bridge::truthy(&r["revoked"])
            })
            .collect();
        if !unsigned.is_empty() {
            let m: Vec<Mod> = unsigned.iter().take(6).map(|r| named(r)).collect();
            let refs: Vec<&Mod> = m.iter().collect();
            found.push(finding("horizon_unsigned_native", "amber", &format!("{} unsigned native mod{}", unsigned.len(), plural(unsigned.len())),
                "These mods compile into the game and run with your full access. Nothing vouches for them: they are not signed and did not come from Horizon's registry.",
                opts(&refs, "declared", vec![off(&unsigned, "")], "")));
        }
        let mut by_id: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
        for row in &rows {
            if vx_core::bridge::truthy(&row["id"])
                && (row["kind"] == "native" || row["kind"] == "content")
            {
                by_id.entry(s(&row["id"])).or_default().push(row);
            }
        }
        for (mod_id, same) in &by_id {
            if same.len() > 1 {
                let own = |r: &Value| {
                    let native = r["kind"] == "native";
                    s(&r["file"])
                        == format!(
                            "{}/{mod_id}.{}",
                            if native {
                                "horizon-native-mods"
                            } else {
                                "horizon-mods"
                            },
                            if native { "hnmod" } else { "hmod" }
                        )
                };
                let mut sorted = same.clone();
                sorted.sort_by(|a, b| (own(a), s(&a["version"])).cmp(&(own(b), s(&b["version"]))));
                let spare = &sorted[..sorted.len() - 1];
                let m: Vec<Mod> = same.iter().map(|r| named(r)).collect();
                let refs: Vec<&Mod> = m.iter().collect();
                let first = s(&spare[0]["file"]);
                found.push(finding("horizon_duplicate_id", "amber", &format!("{mod_id} is installed {} times", same.len()),
                    "Two files share one mod id, so one switch controls both and only one is used.",
                    opts(&refs, "declared", vec![json!({"type": "horizon_remove", "label": format!("Move {} to the trash", first.rsplit('/').next().unwrap_or("")),
                        "files": spare.iter().map(|r| r["file"].clone()).collect::<Vec<_>>()})], "")));
            }
        }
        let have: std::collections::HashSet<String> = rows.iter().map(|r| s(&r["id"])).collect();
        let mut missing: Vec<(String, String)> = facts["requires"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|q| q["on"] == true && !have.contains(&s(&q["id"])))
            .map(|q| (s(&q["id"]), s(&q["pack"])))
            .collect();
        missing.sort();
        missing.dedup();
        if !missing.is_empty() {
            let names = missing
                .iter()
                .take(6)
                .map(|(i, _)| i.clone())
                .collect::<Vec<_>>()
                .join(", ");
            found.push(finding("horizon_missing_dep", "amber", "A modpack's mods are missing", &format!("{} lists {names}, which is no longer installed.", missing[0].1),
                opts(&[], "declared", vec![json!({"type": "horizon_install", "label": format!("Install {} mod{}", missing.len(), plural(missing.len())),
                    "projects": missing.iter().take(20).map(|(i, _)| i.clone()).collect::<Vec<_>>()})], &names)));
        }
        let state = s(&facts["status"]["state"]);
        let text = match state.as_str() {
            "needs_rebuild" => "The mods turned on changed since the last build, so the modded game has to be prepared again.",
            "not_built" => "The native mods turned on have not been built into the game yet.",
            "failed" => "The last build failed, so there is no game for the mods turned on.",
            _ => "",
        };
        if !text.is_empty() {
            found.push(finding(
                "horizon_stale_build",
                "red",
                "The modded game needs preparing",
                text,
                opts(
                    &[],
                    "declared",
                    vec![json!({"type": "horizon_prepare", "label": "Open Mods to prepare"})],
                    &state,
                ),
            ));
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizon_native_commits_lists_both_clashing_mods_in_mods_involved() {
        let ctx = Ctx {
            horizon: true,
            native_mods: vec![
                json!({"id": "bridging", "horizon": "1111111aaa", "hooks": null}),
                json!({"id": "chop", "horizon": "2222222bbb", "hooks": null}),
            ],
            horizon_facts: json!({
                "status": {"state": "needs_rebuild"},
                "rows": [
                    {"id": "bridging", "name": "Bridging Mod", "file": "mods-native/bridging.hnmod", "kind": "native", "enabled": true, "hooks": null},
                    {"id": "chop", "name": "Chop", "file": "mods-native/chop.hnmod", "kind": "native", "enabled": true, "hooks": null},
                    {"id": "disabled", "name": "Disabled Mod", "file": "mods-native/disabled.hnmod", "kind": "native", "enabled": false, "hooks": null},
                    {"id": "hooked", "name": "Hooked Mod", "file": "mods-native/hooked.hnmod", "kind": "native", "enabled": true, "hooks": 1},
                    {"id": "jade", "name": "Jade", "file": "mods-content/jade.hmod", "kind": "content", "enabled": true}
                ]
            }),
            ..Default::default()
        };
        let findings = HorizonRule.run(&ctx);
        let commit_finding = findings
            .iter()
            .find(|f| f["rule_id"] == "horizon_native_commits")
            .expect("expected horizon_native_commits finding");
        let involved = commit_finding["mods_involved"]
            .as_array()
            .expect("mods_involved array");
        assert_eq!(involved.len(), 2);
        assert_eq!(
            involved[0],
            json!({"path": "mods-native/bridging.hnmod", "title": "Bridging Mod"})
        );
        assert_eq!(
            involved[1],
            json!({"path": "mods-native/chop.hnmod", "title": "Chop"})
        );
    }
}
