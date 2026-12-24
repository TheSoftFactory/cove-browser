#[path = "desktop/build_viewport.rs"]
mod build_viewport;

fn main() {
    build_viewport::build();
    if cfg!(windows) && std::env::var("TARGET").is_ok_and(|t| t.ends_with("windows-msvc")) {
        windows_resources();
    }
}

// Explorer and Task Manager read this version. GPUI loads icon resource 1.
fn windows_resources() {
    use std::{env, path::PathBuf};
    println!("cargo:rerun-if-changed=desktop/Cove.rc");
    println!("cargo:rerun-if-changed=packaging/Cove.ico");
    let version = env!("CARGO_PKG_VERSION");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let rc = out.join("Cove.rc");
    let res = out.join("Cove.res");
    let template = include_str!("desktop/Cove.rc")
        .replace("@VERSION@", version)
        .replace("@NUMBERS@", &version.replace('.', ","));
    std::fs::write(&rc, template).unwrap();
    std::fs::copy("packaging/Cove.ico", out.join("Cove.ico")).unwrap();
    let ok = cc::windows_registry::find(&env::var("TARGET").unwrap(), "rc.exe")
        .expect("Install the Windows SDK resource compiler")
        .current_dir(&out)
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg(rc)
        .status()
        .expect("run Windows resource compiler");
    assert!(ok.success(), "Windows app metadata compilation failed");
    println!("cargo:rustc-link-arg-bin=cove={}", res.display());
}
