//! Forward native arguments without a command shell.
#![forbid(unsafe_code)]
use std::{env, process};

fn main() {
    let status = process::Command::new(env::var_os("COVE_BUILD_PYTHON").unwrap())
        .arg("-B")
        .arg(env::var_os("COVE_BUILD_SCRIPT").unwrap())
        .arg("--link")
        .args(env::args_os().skip(1))
        .status()
        .expect("run Windows link stage");
    process::exit(status.code().unwrap_or(1));
}
