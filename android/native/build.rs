use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    // All Android-specific edits are applied to a generated copy.
    let desktop = PathBuf::from("../../crates/vx-ui-slint");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for name in ["ui", "assets"] {
        let source = desktop.join(name);
        println!("cargo:rerun-if-changed={}", source.display());
        let dest = out.join(name);
        if dest.exists() {
            fs::remove_dir_all(&dest).unwrap();
        }
        assert!(Command::new("cp")
            .arg("-R")
            .arg(source)
            .arg(dest)
            .status()
            .unwrap()
            .success());
    }
    println!("cargo:rerun-if-changed=adapt.py");
    println!("cargo:rerun-if-changed=discover.py");
    println!("cargo:rerun-if-changed=mobile.py");
    println!("cargo:rerun-if-changed=player.slint");
    println!("cargo:rerun-if-changed=library_ui.py");
    assert!(Command::new("python3")
        .arg("adapt.py")
        .arg(out.join("ui"))
        .status()
        .unwrap()
        .success());
    let config = slint_build::CompilerConfiguration::new()
        .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles);
    slint_build::compile_with_config(out.join("ui/app.slint"), config).unwrap();
}
