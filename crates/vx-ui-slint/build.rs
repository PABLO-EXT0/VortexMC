//! Compiles the Slint shell.
fn main() {
    let mut config = slint_build::CompilerConfiguration::new();
    if std::env::var_os("CARGO_FEATURE_UICHECK").is_some() {
        config = config.with_debug_info(true);
    }
    slint_build::compile_with_config("ui/shell.slint", config).unwrap();
}
