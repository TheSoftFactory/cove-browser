fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    cxx_build::bridge("src/lib.rs")
        .std("c++17")
        .compile("cove-bridge");
    println!("cargo:rerun-if-changed=src/lib.rs");
}
