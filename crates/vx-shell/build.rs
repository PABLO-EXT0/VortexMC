//! Generates the bridge signature table (names, positional args, defaults) from the Feature Ledger, so the shim
//! defines exactly the methods Python exposed and argument handling matches Python's.

use std::fmt::Write;

fn py_literal_to_json(lit: &str) -> String {
    let t = lit.trim();
    match t {
        "None" => "null".into(),
        "True" => "true".into(),
        "False" => "false".into(),
        "()" | "[]" => "[]".into(),
        "{}" => "{}".into(),
        _ if t.parse::<f64>().is_ok() => t.into(),
        _ if (t.starts_with('\'') && t.ends_with('\''))
            || (t.starts_with('"') && t.ends_with('"')) =>
        {
            serde_json::to_string(&t[1..t.len() - 1]).unwrap()
        }
        _ => panic!("unsupported default literal in the ledger: {t}"),
    }
}

fn main() {
    let ledger = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/rust-rewrite/ledger/api.json");
    println!("cargo:rerun-if-changed={}", ledger.display());
    let rows: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(&ledger).unwrap()).unwrap();
    let mut out = String::from("pub static SIGNATURES: &[Sig] = &[\n");
    for r in rows {
        let name = r["id"]
            .as_str()
            .unwrap()
            .trim_start_matches("api/")
            .split('#')
            .next()
            .unwrap()
            .to_string();
        let sig = &r["signature"];
        let args: Vec<String> = sig["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let defaults = sig["defaults"].as_object().unwrap();
        let mut d = String::new();
        for a in &args {
            match defaults.get(a) {
                Some(v) => {
                    write!(d, "Some({:?}), ", py_literal_to_json(v.as_str().unwrap())).unwrap()
                }
                None => d.push_str("None, "),
            }
        }
        writeln!(
            out,
            "    Sig {{ name: {name:?}, class: {:?}, args: &{args:?}, defaults: &[{d}] }},",
            sig["class"].as_str().unwrap()
        )
        .unwrap();
    }
    out.push_str("];\n");
    let rustc = std::process::Command::new(std::env::var("RUSTC").unwrap_or("rustc".into()))
        .arg("--version")
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .split_whitespace()
                .nth(1)
                .unwrap_or("")
                .to_string()
        })
        .unwrap_or_default();
    writeln!(out, "pub const RUSTC_VERSION: &str = {rustc:?};").unwrap();
    std::fs::write(
        std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("signatures.rs"),
        out,
    )
    .unwrap();
}
