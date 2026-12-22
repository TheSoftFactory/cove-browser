//! Launch an isolated full browser. Chromium and GPUI share the AppKit event loop.

mod desk;
#[rustfmt::skip]
#[allow(clippy::collapsible_if, reason = "Shared modules must compile with the preview’s 2021 edition")]
#[path = "../../src/import.rs"]
mod import;
#[rustfmt::skip]
#[allow(clippy::collapsible_if, reason = "Shared modules must compile with the preview’s 2021 edition")]
#[path = "../../src/model.rs"]
mod model;
#[rustfmt::skip]
#[allow(clippy::collapsible_if, reason = "Shared modules must compile with the preview’s 2021 edition")]
#[path = "../../src/profile.rs"]
#[allow(dead_code)]
mod profile;
#[rustfmt::skip]
#[allow(clippy::collapsible_if, reason = "Shared modules must compile with the preview’s 2021 edition")]
#[path = "../../src/security.rs"]
#[allow(dead_code)]
mod security;
mod wire;
#[rustfmt::skip]
#[allow(clippy::collapsible_if, reason = "Shared modules must compile with the preview’s 2021 edition")]
#[path = "../../src/workspace.rs"]
mod workspace;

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

const ORIGIN: &str = "chrome-extension://opjciplnnhjcihlmfbhacgfiaelhilck/";
const BROWSER_FLAGS: &[&str] = &[
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-background-networking",
    "--disable-sync",
    "--disable-breakpad",
    "--disable-crash-reporter",
    "--disable-domain-reliability",
    "--disable-features=OptimizationHints,MediaRouter,AutofillServerCommunication,ChromeWhatsNewUI,SpareRendererForSitePerProcess,Prerender2",
    "--js-flags=--optimize-for-size",
];

fn input(arg: &str) -> io::Result<String> {
    model::web(arg).ok_or_else(|| io::Error::other("Expected a web address without credentials"))
}

// The session file is atomically replaced by the workspace process. Do not take
// its lock or open the running profile's browser databases to route an address.
fn destination(session: &model::Session, url: &str, source: &str) -> u64 {
    if security::transient(url) {
        // An external callback has no trustworthy originating profile.
        return 0;
    }
    let (_, space) = session.route(url, source, true);
    session.profile_for(space)
}

fn route_links(data: &Path, links: &[String], source: &str) -> io::Result<u64> {
    let path = data.join("CoveDesk/session.json");
    if links.is_empty() || !path.try_exists()? {
        return Ok(0);
    }
    let session: model::Session =
        serde_json::from_slice(&profile::read_limited(&path, 64 * 1024 * 1024)?)?;
    if !session.validate() {
        return Err(io::Error::other("Invalid workspace"));
    }
    let first = destination(&session, &links[0], source);
    for link in &links[1..] {
        if destination(&session, link, source) != first {
            return Err(io::Error::other(
                "Open links for separate profiles individually",
            ));
        }
    }
    Ok(first)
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
    fs::rename(tmp, hosts.join("org.cove.panel.json"))?;
    let desk = json!({"name":"org.cove.desk","description":"Cove workspace","path":exe.with_file_name("cove-desk"),
        "type":"stdio","allowed_origins":[ORIGIN]});
    profile::atomic(
        &hosts.join("org.cove.desk.json"),
        &serde_json::to_vec(&desk)?,
    )
}

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == ORIGIN) {
        if env::current_exe()?
            .file_name()
            .is_some_and(|n| n == "cove-desk")
        {
            let root = env::var_os("COVE_WORKSPACE")
                .ok_or_else(|| io::Error::other("Missing lab directory"))?;
            return desk::serve(root.into()).map_err(|e| io::Error::other(e.to_string()));
        }
        let path = env::var_os("COVE_PANEL_SOCKET")
            .ok_or_else(|| io::Error::other("Missing native socket"))?;
        for _ in 0..160 {
            if let Ok(mut panel) = std::os::unix::net::UnixStream::connect(&path) {
                let mut o = panel.try_clone()?;
                std::thread::spawn(move || {
                    let _ = io::copy(&mut io::stdin().lock(), &mut o);
                    let _ = o.shutdown(std::net::Shutdown::Both);
                });
                let mut out = io::stdout().lock();
                use io::{Read, Write};
                let mut buffer = [0; 8192];
                loop {
                    let n = panel.read(&mut buffer)?;
                    if n == 0 {
                        return Ok(());
                    }
                    out.write_all(&buffer[..n])?;
                    out.flush()?;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        return Err(io::Error::other("Sidebar unavailable"));
    }
    let source = args.first().and_then(|s| s.strip_prefix("--from="));
    let links = args
        .iter()
        .skip(usize::from(source.is_some()))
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
    let mut data = base.join("CoveChromiumLab2");
    let identity = if let Ok(id) = env::var("COVE_LAB_IDENTITY") {
        id.parse::<u64>()
            .map_err(|_| io::Error::other("Invalid identity"))?
    } else {
        route_links(&data, &links, source.unwrap_or_default())?
    };
    if identity != 0 {
        data = data.join(format!("Isolated-{identity}"));
    }
    install_host(&data, &exe)?;
    let mut launch = Command::new(browser);
    launch
        .env_remove("COVE_LAB_IDENTITY")
        .env("COVE_WORKSPACE", data.join("CoveDesk"))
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
    fn launcher_obeys_rules_without_routing_callbacks() {
        let mut s = model::Session::default();
        let work = s.spaces[1].clone();
        s.rules.push(workspace::Rule {
            pattern: "example.org".into(),
            kind: "host".into(),
            source: "Mail".into(),
            target: workspace::Destination::Space,
            enabled: true,
            space: work.id,
        });
        assert_ne!(work.profile, 0);
        assert_eq!(
            destination(&s, "https://example.org/", "Mail"),
            work.profile
        );
        assert_eq!(destination(&s, "https://example.org/", "Browser"), 0);
        assert_eq!(
            destination(&s, "https://example.org/?code=a&state=b", "Mail"),
            0
        );
        assert_eq!(
            input("http://example.org/").unwrap(),
            "https://example.org/"
        );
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
