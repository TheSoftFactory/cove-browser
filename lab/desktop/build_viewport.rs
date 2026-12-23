// Keep the native window handles and platform calls in a separate executable.
pub fn build() {
    use std::{env, path::PathBuf};

    let target = env::var("CARGO_CFG_TARGET_OS").unwrap();
    if !matches!(target.as_str(), "windows" | "linux") {
        return;
    }
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let source = if manifest.join("viewport.cpp").is_file() {
        manifest.join("viewport.cpp")
    } else {
        manifest.join("desktop/viewport.cpp")
    };
    println!("cargo:rerun-if-changed={}", source.display());

    let compiler = cc::Build::new()
        .cpp(true)
        .std("c++17")
        .static_crt(true)
        .debug(false)
        .get_compiler();
    let mut command = compiler.to_command();
    command
        .current_dir(env::var_os("OUT_DIR").unwrap())
        .arg(source);
    if compiler.is_like_msvc() {
        command.args(["/Feviewport.exe", "user32.lib"]);
    } else {
        command.args(["-fno-exceptions", "-fno-rtti", "-o"]);
        if target == "windows" {
            command.args(["viewport.exe", "-static", "-luser32"]);
        } else {
            command.args(["viewport", "-lXRes", "-lX11"]);
        }
    }
    let status = command.status().expect("start viewport compiler");
    assert!(status.success(), "viewport compilation failed ({status})");
}
