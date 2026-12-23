mod build_viewport;

fn main() {
    build_viewport::build();
    // Use the same launch configuration as the Mac integration.
    println!("cargo:rerun-if-changed=../src/main.rs");
    let launcher = std::fs::read_to_string("../src/main.rs").unwrap();
    let flags = launcher
        .split_once("const BROWSER_FLAGS:")
        .unwrap()
        .1
        .split_once("];")
        .unwrap()
        .0;
    std::fs::write(
        std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("flags.rs"),
        format!("const BROWSER_FLAGS:{flags}];"),
    )
    .unwrap();
}
