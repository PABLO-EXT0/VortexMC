//! Embeds every locale file (assets/web/i18n) and compiles the Slint shell.
use std::fmt::Write;
use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("assets/web/i18n");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .expect("assets/web/i18n")
        .filter_map(|e| {
            e.ok()?
                .file_name()
                .to_str()?
                .strip_suffix(".json")
                .map(String::from)
        })
        .collect();
    names.sort();
    let mut out = String::from("pub static LOCALE_FILES: &[(&str, &str)] = &[\n");
    for n in &names {
        let p = dir.join(format!("{n}.json"));
        writeln!(
            out,
            "    ({n:?}, include_str!({:?})),",
            p.display().to_string()
        )
        .unwrap();
    }
    out.push_str("];\n");
    std::fs::write(
        PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("locales.rs"),
        out,
    )
    .unwrap();
    #[cfg(feature = "gui")]
    {
        let mut config = slint_build::CompilerConfiguration::new();
        if std::env::var_os("CARGO_FEATURE_UICHECK").is_some() {
            config = config.with_debug_info(true);
        }
        slint_build::compile_with_config("ui/shell.slint", config).unwrap();
    }
}
