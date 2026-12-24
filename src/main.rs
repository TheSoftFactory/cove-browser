#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(target_os = "macos")]
mod mac;

#[cfg(target_os = "macos")]
fn main() -> std::io::Result<()> {
    mac::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {
    if let Err(error) = cove::desktop_host::main() {
        #[cfg(windows)]
        let label = option_env!("COVE_WINDOWS_BUILD")
            .unwrap_or("Cove")
            .trim_end();
        #[cfg(not(windows))]
        let label = "Cove";
        eprintln!("{label}: {error}");
        std::process::exit(1);
    }
}
