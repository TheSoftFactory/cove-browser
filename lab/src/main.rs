//! Launch an isolated full browser. Chromium and GPUI share the AppKit event loop.
mod migration;

#[cfg(test)]
use cove_lab::workspace;
use cove_lab::{desk, model, profile, security};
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
    // GPUI owns address suggestions. Avoid an idle WebUI renderer for the
    // hidden address bar. Keep Chromium’s omnibox and its navigation APIs.
    "--disable-features=OptimizationHints,MediaRouter,AutofillServerCommunication,ChromeWhatsNewUI,SpareRendererForSitePerProcess,Prerender2,WebUIOmniboxPopup",
    // Let Blink decide timer eligibility. The shorter grace period targets
    // pages hidden while loading. Limit strongly retained resources only.
    // Cache fewer empty PartitionAlloc spans. The foreground keeps more
    // room for reuse than a hidden renderer. This does not cap live allocations.
    // A slightly deeper decoded queue absorbs the opening bitrate burst of
    // high-resolution video. Keep Chromium in charge of low-delay playback.
    "--enable-features=IntensiveWakeUpThrottling:grace_period_seconds/15,MemoryCacheStrongReference:memory_cache_strong_ref_total_size_threshold/4194304/memory_cache_strong_ref_resource_size_threshold/1048576,PartitionAllocAdjustSizeWhenInForeground:background-ring-size/16/foreground-ring-size/128,PartitionAllocLargeEmptySlotSpanRing:ring-size/16,JointMediaOptimizer:MediaInitialBufferingSizeForHaveEnough/6",
    // Reduce lookahead for lazy images and frames on fast or unclassified
    // connections. Preserve eager content and the slow-network defaults.
    "--blink-settings=lazyLoadingImageMarginPx4G=480,lazyLoadingImageMarginPxUnknown=960,lazyLoadingFrameMarginPx4G=800,lazyLoadingFrameMarginPxUnknown=1600",
    // Let V8 choose collector parallelism. Allow its one low-activity
    // reduction pass to start sooner, including for initially hidden pages.
    // This is an isolate setting, not a deadline or a tab suspension policy.
    // Give short-lived scripts more time before feedback allocation and
    // optimized compilation. Keep loop tiering, WebAssembly and JIT enabled.
    "--js-flags=--optimize-for-size --memory-reducer-gc-count=1 --gc-memory-reducer-start-delay-ms=15000 --invocation-count-for-maglev=1500 --invocation-count-for-turbofan=6000 --invocation-count-for-feedback-allocation=24",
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
    Ok(())
}

// Chromium writes indexed network rules inside unpacked extensions. Keep
// that cache out of the signed application. Restore executable content
// from the launcher on every start, independent of the browser profile.
fn workspace_extension(data: &Path) -> io::Result<PathBuf> {
    if data.as_os_str().as_encoded_bytes().contains(&b',') {
        return Err(io::Error::other("Use a data directory without commas"));
    }
    let dir = profile::engine_dir(data, "CoveWorkspace")?;
    profile::private_dir(&dir)?;
    let sources: [(&str, &[u8]); 4] = [
        ("gestures.js", include_bytes!("../sidebar/gestures.js")),
        ("worker.js", include_bytes!("../sidebar/worker.js")),
        ("tracking.json", include_bytes!("../sidebar/tracking.json")),
        ("manifest.json", include_bytes!("../sidebar/manifest.json")),
    ];
    for (name, bytes) in sources {
        let path = dir.join(name);
        if profile::read_limited(&path, bytes.len()).as_deref().ok() != Some(bytes) {
            profile::atomic(&path, bytes)?;
        }
    }
    let metadata = profile::engine_dir(&dir, "_metadata")?;
    profile::engine_dir(&metadata, "generated_indexed_rulesets")?;
    Ok(dir)
}

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "--migrate-webkit") {
        return migration::run(&args[1..]);
    }
    if args.first().is_some_and(|arg| arg == ORIGIN) {
        let root = env::var_os("COVE_WORKSPACE")
            .ok_or_else(|| io::Error::other("Missing lab directory"))?;
        let path = env::var_os("COVE_PANEL_SOCKET")
            .ok_or_else(|| io::Error::other("Missing native socket"))?;
        for _ in 0..160 {
            if let Ok(panel) = std::os::unix::net::UnixStream::connect(&path) {
                return desk::serve(root.into(), panel)
                    .map_err(|e| io::Error::other(e.to_string()));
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
    if !browser.is_file() {
        return Err(io::Error::other("Use the packaged app"));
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
    let mut data = base.join("CoveChromiumLab3");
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
    if identity == 0
        && let Err(e) = cove_lab::updates::startup(&data, &args)
    {
        eprintln!("Could not install Cove Lab update: {e}");
        launch.env("COVE_UPDATE_FAILED", "1");
    } else {
        launch.env_remove("COVE_UPDATE_FAILED");
    }
    let bridge = workspace_extension(&data)?;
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
    fn chromium_indexes_only_a_private_copy_of_the_workspace() {
        let root = tempfile::tempdir().unwrap();
        let path = workspace_extension(root.path()).unwrap();
        assert!(path.starts_with(root.path()));
        let script = path.join("worker.js");
        fs::write(&script, "changed").unwrap();
        workspace_extension(root.path()).unwrap();
        assert_eq!(
            fs::read(script).unwrap(),
            include_bytes!("../sidebar/worker.js")
        );
        let other = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(root.path(), other.path().join("CoveWorkspace")).unwrap();
        assert!(workspace_extension(other.path()).is_err());
    }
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
    fn performance_settings_do_not_suspend_or_merge_pages() {
        let features = BROWSER_FLAGS
            .iter()
            .find_map(|s| s.strip_prefix("--disable-features="))
            .unwrap();
        assert!(features.split(',').any(|f| f == "WebUIOmniboxPopup"));
        assert!(
            !features
                .split(',')
                .any(|f| matches!(f, "SitePerProcess" | "IsolateOrigins"))
        );
        let v8: Vec<_> = BROWSER_FLAGS
            .iter()
            .filter_map(|s| s.strip_prefix("--js-flags="))
            .collect();
        assert_eq!(
            v8,
            [
                "--optimize-for-size --memory-reducer-gc-count=1 --gc-memory-reducer-start-delay-ms=15000 --invocation-count-for-maglev=1500 --invocation-count-for-turbofan=6000 --invocation-count-for-feedback-allocation=24"
            ]
        );
        let enabled: Vec<_> = BROWSER_FLAGS
            .iter()
            .filter_map(|s| s.strip_prefix("--enable-features="))
            .flat_map(|s| s.split(','))
            .collect();
        assert_eq!(
            enabled,
            [
                "IntensiveWakeUpThrottling:grace_period_seconds/15",
                "MemoryCacheStrongReference:memory_cache_strong_ref_total_size_threshold/4194304/memory_cache_strong_ref_resource_size_threshold/1048576",
                "PartitionAllocAdjustSizeWhenInForeground:background-ring-size/16/foreground-ring-size/128",
                "PartitionAllocLargeEmptySlotSpanRing:ring-size/16",
                "JointMediaOptimizer:MediaInitialBufferingSizeForHaveEnough/6"
            ]
        );
        let blink: Vec<_> = BROWSER_FLAGS
            .iter()
            .filter_map(|s| s.strip_prefix("--blink-settings="))
            .flat_map(|s| s.split(','))
            .collect();
        assert_eq!(
            blink,
            [
                "lazyLoadingImageMarginPx4G=480",
                "lazyLoadingImageMarginPxUnknown=960",
                "lazyLoadingFrameMarginPx4G=800",
                "lazyLoadingFrameMarginPxUnknown=1600",
            ]
        );
        for arg in BROWSER_FLAGS {
            assert!(
                !arg.contains("site-isolation")
                    && !arg.contains("renderer-process-limit")
                    && !arg.contains("single-process")
                    && !arg.contains("Freeze")
                    && !arg.contains("Discard")
                    && !arg.contains("ForegroundTimers")
                    && !arg.contains("disable-background-timer-throttling")
                    && !arg.contains("disable-renderer-backgrounding")
                    && !arg.contains("disable-gpu")
                    && !arg.contains("disable-accelerated")
                    && !arg.contains("ignore-gpu-blocklist")
                    && !arg.contains("unsafe-webgpu")
            );
        }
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
