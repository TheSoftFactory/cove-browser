//! Compile the small native macOS credential-access menu in the app process.
use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=packaging/PasskeyAccess.m");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        _ => panic!("Unsupported Mac target"),
    };
    let object = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("PasskeyAccess.o");
    let status = Command::new("/usr/bin/xcrun")
        .args([
            "--sdk",
            "macosx",
            "clang",
            "-arch",
            arch,
            "-mmacosx-version-min=14.0",
            "-fobjc-arc",
            "-fblocks",
            "-Os",
            "-Wall",
            "-Werror",
            "-c",
            "packaging/PasskeyAccess.m",
            "-o",
        ])
        .arg(&object)
        .status()
        .expect("Apple command line tools required");
    assert!(
        status.success(),
        "Could not build the Mac passkey access menu"
    );
    println!("cargo:rustc-link-arg-bins={}", object.display());
    println!("cargo:rustc-link-lib=framework=AuthenticationServices");
    println!("cargo:rustc-link-lib=framework=Security");
    println!("cargo:rustc-link-lib=framework=AppKit");
}
