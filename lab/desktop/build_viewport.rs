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

    for header in ["win_frame.h", "x11_frame.h"] {
        println!(
            "cargo:rerun-if-changed={}",
            source.with_file_name(header).display()
        );
    }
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
        command.args([
            "/Feviewport.exe",
            "user32.lib",
            "gdi32.lib",
            "ole32.lib",
            "oleaut32.lib",
            "oleacc.lib",
            "uuid.lib",
        ]);
    } else {
        command.args(["-fno-exceptions", "-fno-rtti", "-o"]);
        if target == "windows" {
            command.args([
                "viewport.exe",
                "-static",
                "-luser32",
                "-lgdi32",
                "-lole32",
                "-loleaut32",
                "-loleacc",
                "-luuid",
            ]);
        } else {
            command.args(["viewport", "-lXRes", "-lX11", "-lXext"]);
            if env::var("HOST").ok() == env::var("TARGET").ok() {
                let result = std::process::Command::new("pkg-config")
                    .args(["--cflags", "--libs", "atspi-2", "gobject-2.0"])
                    .output()
                    .expect("pkg-config");
                assert!(
                    result.status.success(),
                    "Install the AT-SPI development package"
                );
                command.args(String::from_utf8(result.stdout).unwrap().split_whitespace());
            } else {
                command.args(["-latspi", "-lgobject-2.0", "-lglib-2.0"]);
            }
        }
    }
    let status = command.status().expect("start viewport compiler");
    assert!(status.success(), "viewport compilation failed ({status})");
}
