//! Launch an isolated full browser. Chromium connects the GPUI process over native messaging.
mod panel;
mod wire;

use directories::BaseDirs;
use serde_json::json;
use std::{
    env, fs, io,
    os::unix::{
        fs::{DirBuilderExt, PermissionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::Command,
};
use url::Url;

const ORIGIN: &str = "chrome-extension://opjciplnnhjcihlmfbhacgfiaelhilck/";
const BROWSER_FLAGS: &[&str] = &[
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-background-networking",
    "--disable-sync",
    "--disable-breakpad",
    "--disable-crash-reporter",
    "--disable-domain-reliability",
    "--disable-features=OptimizationHints,MediaRouter,AutofillServerCommunication,ChromeWhatsNewUI",
];

fn input(arg: &str) -> io::Result<String> {
    let url = Url::parse(arg).map_err(|_| io::Error::other("Expected an HTTP(S) address"))?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || !url.has_host()
    {
        return Err(io::Error::other(
            "Expected an HTTP(S) address without credentials",
        ));
    }
    Ok(url.into())
}

fn install_host(data: &Path, exe: &Path) -> io::Result<()> {
    let hosts = data.join("NativeMessagingHosts");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&hosts)?;
    if data.symlink_metadata()?.file_type().is_symlink()
        || hosts.symlink_metadata()?.file_type().is_symlink()
    {
        return Err(io::Error::other("Refusing linked lab directories"));
    }
    fs::set_permissions(data, fs::Permissions::from_mode(0o700))?;
    let host = json!({"name":"org.cove.panel","description":"Cove GPUI sidebar","path":exe,
        "type":"stdio","allowed_origins":[ORIGIN]});
    let tmp = hosts.join(format!("{}.tmp", std::process::id()));
    let mut f = fs::File::create_new(&tmp)?;
    serde_json::to_writer(&mut f, &host)?;
    fs::rename(tmp, hosts.join("org.cove.panel.json"))
}

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == ORIGIN) {
        panel::run();
        return Ok(());
    }
    let links = args
        .iter()
        .map(|s| input(s))
        .collect::<io::Result<Vec<_>>>()?;
    let exe = env::current_exe()?;
    let contents = exe
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| io::Error::other("App bundle unavailable"))?;
    let browser = contents.join("Helpers/Chromium.app/Contents/MacOS/Chromium");
    let bridge = contents.join("Resources/sidebar");
    if !browser.is_file()
        || !bridge.join("manifest.json").is_file()
        || bridge.as_os_str().as_encoded_bytes().contains(&b',')
    {
        return Err(io::Error::other(
            "Use the packaged app at a path without commas",
        ));
    }
    let base = if let Some(path) = env::var_os("COVE_LAB_ROOT") {
        PathBuf::from(path)
    } else {
        BaseDirs::new()
            .ok_or_else(|| io::Error::other("No application data folder"))?
            .data_local_dir()
            .to_owned()
    };
    if !base.is_absolute() {
        return Err(io::Error::other("Expected an absolute data directory"));
    }
    let data = base.join("CoveChromiumLab");
    install_host(&data, &exe)?;
    let mut launch = Command::new(browser);
    launch
        .arg(format!("--user-data-dir={}", data.display()))
        .arg(format!("--load-extension={}", bridge.display()))
        .args(BROWSER_FLAGS);
    if !links.is_empty() {
        launch.args(links);
    }
    Err(launch.exec())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn web_links_only() {
        for bad in [
            "--no-sandbox",
            "file:///tmp/a",
            "data:,test",
            "javascript:1",
            "chrome://settings",
            "https://u:p@a.test/",
            "-p",
            "about:blank",
        ] {
            assert!(input(bad).is_err());
        }
        assert_eq!(
            input("https://example.org").unwrap(),
            "https://example.org/"
        );
        assert!(input("http://127.0.0.1:9000/").is_ok());
    }
    #[test]
    fn keep_browser_isolation() {
        for arg in BROWSER_FLAGS {
            assert!(
                !arg.contains("no-sandbox")
                    && !arg.contains("disable-web-security")
                    && !arg.contains("remote-debugging")
                    && !arg.contains("ignore-certificate")
            );
        }
    }
}
