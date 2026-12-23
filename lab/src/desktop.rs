#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    if let Err(error) = cove_lab::desktop_host::main() {
        eprintln!("Cove Lab: {error}");
        std::process::exit(1);
    }
}
