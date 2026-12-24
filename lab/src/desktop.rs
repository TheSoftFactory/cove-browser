#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    if let Err(error) = cove_lab::desktop_host::main() {
        #[cfg(windows)]
        let label = option_env!("COVE_WINDOWS_BUILD")
            .unwrap_or("Cove Lab")
            .trim_end();
        #[cfg(not(windows))]
        let label = "Cove Lab";
        eprintln!("{label}: {error}");
        std::process::exit(1);
    }
}
