//! GPUI owns the top-level window and the browser runs as an isolated child.
use crate::{desk, desktop_engine, model, panel::Panel, profile, updates, wire};
use anyhow::{Context as _, Result, ensure};
use async_channel::{Receiver, Sender};
use gpui::{App, AppContext, Bounds, WindowBounds, WindowOptions, px, size};
use interprocess::{
    TryClone,
    local_socket::{GenericNamespaced, ListenerOptions, Stream, prelude::*},
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::Duration,
};

include!(concat!(env!("OUT_DIR"), "/flags.rs"));
#[cfg(windows)]
const HELPER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/viewport.exe"));
#[cfg(target_os = "linux")]
const HELPER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/viewport"));
const ORIGIN: &str = "chrome-extension://opjciplnnhjcihlmfbhacgfiaelhilck/";
const SOCKET: &str = "COVE_DESKTOP_CHANNEL";
const TOKEN: &str = "COVE_DESKTOP_SESSION";

enum Event {
    Exited,
    Loading(String),
    Found {
        helper: PathBuf,
        browser: u32,
        child: u64,
    },
    Surface(u32, Surface),
    Error(String),
    Message(Value),
}
pub(crate) enum Surface {
    Attached,
    Frame(Value),
    Closed,
    Error(String),
    Local,
    MeasureTimeout,
}
pub(crate) enum Change {
    Layout([i32; 5]),
    Action(String, usize, String),
    CloseWindow,
}
pub(crate) struct View {
    pub focus: gpui::FocusHandle,
    pub geometry: Sender<Change>,
    pub previous: [i32; 5],
    pub attached: bool,
    pub timeout: bool,
    pub status: Option<String>,
    pub failed: bool,
    pub check: Option<(PathBuf, Option<String>)>,
    pub step: u8,
    pub root: PathBuf,
    pub bound: u64,
    pub pairing: String,
    pub local: bool,
    pub private: bool,
    pub inset: Option<i64>,
}
fn random_id() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| anyhow::anyhow!("No system randomness"))?;
    Ok(hex::encode(bytes))
}
fn relay() -> Result<()> {
    let channel = env::var(SOCKET)?;
    let token = env::var(TOKEN)?;
    ensure!(
        token.len() == 64 && token.bytes().all(|v| v.is_ascii_hexdigit()),
        "Invalid channel"
    );
    let mut stream = Stream::connect(channel.to_ns_name::<GenericNamespaced>()?)?;
    stream.write_all(token.as_bytes())?;
    let path = PathBuf::from(env::var_os("COVE_WORKSPACE").context("Missing workspace")?);
    desk::serve(path, stream).map_err(|e| anyhow::anyhow!("{e}"))
}
fn bridge(events: Sender<Event>, out: Receiver<Value>) -> Result<(String, String)> {
    let name = format!("cove-{}", random_id()?);
    let token = random_id()?;
    let auth = token.clone();
    let listener = ListenerOptions::new()
        .name(name.as_str().to_ns_name::<GenericNamespaced>()?)
        .create_sync()?;
    thread::spawn(move || {
        for incoming in listener.incoming() {
            let Ok(mut stream) = incoming else { break };
            let mut check = [0; 64];
            if stream.read_exact(&mut check).is_err() || check != auth.as_bytes() {
                continue;
            }
            let Ok(mut writer) = stream.try_clone() else {
                continue;
            };
            let (pending, rx) = async_channel::bounded::<()>(1);
            let queue = out.clone();
            let task = thread::spawn(move || {
                use futures::{FutureExt, executor::block_on, select};
                block_on(async move {
                    loop {
                        select! {
                            _=rx.recv().fuse()=>break,
                            value=queue.recv().fuse()=>{
                                let Ok(value)=value else{break};
                                if wire::send(&mut writer,&value).is_err(){break}
                            }
                        }
                    }
                })
            });
            while let Ok(m) = wire::read_workspace(&mut stream) {
                if events.send_blocking(Event::Message(m)).is_err() {
                    return;
                }
            }
            pending.close();
            let _ = task.join();
            // Never keep an old origin in the address field after loss of the bridge.
            let _ = events.send_blocking(Event::Loading("Reconnecting to the workspace…".into()));
        }
    });
    Ok((name, token))
}
fn install_host(data: &Path, exe: &Path) -> Result<PathBuf> {
    let hosts = profile::engine_dir(data, "NativeMessagingHosts")?;
    let path = hosts.join("org.cove.panel.json");
    profile::atomic(
        &path,
        &serde_json::to_vec(&json!({
            "name":"org.cove.panel","description":"Cove Lab workspace",
            "path":exe,"type":"stdio","allowed_origins":[ORIGIN]
        }))?,
    )?;
    #[cfg(windows)]
    {
        use winreg::{RegKey, enums::*};
        let key = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(r"Software\Chromium\NativeMessagingHosts\org.cove.panel")?
            .0;
        key.set_value("", &path.as_os_str())?;
    }
    let extension = profile::engine_dir(data, "CoveWorkspace")?;
    ensure!(
        !extension.to_string_lossy().contains(','),
        "Use a data location without commas"
    );
    let mut manifest: Value = serde_json::from_str(include_str!("../sidebar/manifest.json"))?;
    manifest["action"]["default_icon"] = json!("cove.png");
    profile::atomic(
        &extension.join("cove.png"),
        include_bytes!("../art/cove.png"),
    )?;
    profile::atomic(
        &extension.join("manifest.json"),
        &serde_json::to_vec(&manifest)?,
    )?;
    for (file, content) in [
        ("tracking.json", include_str!("../sidebar/tracking.json")),
        ("gestures.js", include_str!("../sidebar/gestures.js")),
        (
            "worker.js",
            concat!(
                include_str!("../sidebar/worker.js"),
                "\n",
                include_str!("../desktop/windows.js")
            ),
        ),
        ("window.js", include_str!("../desktop/window.js")),
        ("window.html", include_str!("../desktop/window.html")),
    ] {
        profile::atomic(&extension.join(file), content.as_bytes())?
    }
    let metadata = profile::engine_dir(&extension, "_metadata")?;
    profile::engine_dir(&metadata, "generated_indexed_rulesets")?;
    Ok(extension)
}

fn helper_path(data: &Path) -> Result<PathBuf> {
    use sha2::{Digest, Sha256};
    let filename = format!(
        "viewport-{}{}",
        hex::encode(Sha256::digest(HELPER)),
        env::consts::EXE_SUFFIX
    );
    let path = data.join(filename);
    if !path.try_exists()? {
        let mut tmp = tempfile::NamedTempFile::new_in(data)?;
        tmp.write_all(HELPER)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            tmp.as_file()
                .set_permissions(fs::Permissions::from_mode(0o700))?;
        }
        tmp.as_file().sync_all()?;
        tmp.persist_noclobber(&path)?;
    }
    ensure!(
        profile::read_limited(&path, HELPER.len())? == HELPER,
        "Viewport helper verification failed"
    );
    Ok(path)
}

struct Launch {
    base: PathBuf,
    data: PathBuf,
    links: Vec<String>,
    events: Sender<Event>,
    commands: Receiver<Value>,
}
impl Launch {
    fn run(self) -> Result<()> {
        let events = &self.events;
        let lock = fs::File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.data.join("desktop.lock"))?;
        fs2::FileExt::try_lock_exclusive(&lock)
            .context("This profile is already in use. Close the other Cove Lab window first.")?;
        let engine = desktop_engine::ensure(&self.base, |read, size| {
            let label = if read == size {
                "Installing the verified Chromium engine…".into()
            } else {
                format!(
                    "Preparing Chromium  ·  {} of {} MiB",
                    read / 1048576,
                    size / 1048576
                )
            };
            let _ = events.try_send(Event::Loading(label));
        })?;
        ensure!(!events.is_closed(), "Browser closed");
        let _ = events.send_blocking(Event::Loading("Opening Chromium…".into()));
        let exe = env::current_exe()?;
        let helper = helper_path(&self.data)?;
        let extension = install_host(&self.data, &exe)?;
        let (channel, token) = bridge(events.clone(), self.commands)?;
        let mut browser = Command::new(&engine);
        browser
            .current_dir(engine.parent().context("Missing engine folder")?)
            .env(SOCKET, channel)
            .env(TOKEN, token)
            .env_remove("COVE_LAB_IDENTITY")
            .env("COVE_WORKSPACE", self.data.join("CoveDesk"))
            .arg(format!("--user-data-dir={}", self.data.display()))
            .arg(format!("--load-extension={}", extension.display()))
            .args(BROWSER_FLAGS)
            .arg("--force-renderer-accessibility")
            .arg("--disable-background-mode")
            .arg("--lang=en-US")
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        #[cfg(target_os = "linux")]
        {
            browser
                .arg("--ozone-platform=x11")
                .arg("--window-position=-32000,-32000")
                .env("ACCESSIBILITY_ENABLED", "1")
                .env("NO_AT_BRIDGE", "0")
                .env("GNOME_ACCESSIBILITY", "1")
                .env_remove("CHROME_WRAPPER")
                .env_remove("CHROME_DEVEL_SANDBOX");
            for (name, _) in env::vars_os() {
                if name.to_string_lossy().starts_with("LD_") {
                    browser.env_remove(name);
                }
            }
        }
        if self.links.is_empty() {
            browser.arg("chrome://newtab/");
        } else {
            browser.args(self.links);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            browser.show_window(7);
        }
        let mut chrome = browser.spawn().context("Chromium could not be started")?;
        let result = (|| -> Result<()> {
            let mut watcher = process(&helper)
                .arg("watch")
                .arg(chrome.id().to_string())
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .spawn()?;
            let pipe = watcher.stdout.take().unwrap();
            let mut count = 0;
            for line in BufReader::new(pipe).lines() {
                let child = line?.trim().parse::<u64>()?;
                ensure!(child != 0, "Invalid browser frame");
                if events
                    .send_blocking(Event::Found {
                        child,
                        browser: chrome.id(),
                        helper: helper.clone(),
                    })
                    .is_err()
                {
                    break;
                }
                count += 1;
            }
            ensure!(watcher.wait()?.success(), "Lost the native window observer");
            ensure!(
                count > 0,
                "Chromium could not open a window. Check display and sandbox support."
            );
            Ok(())
        })();
        if result.is_err() {
            let _ = chrome.kill();
        }
        let exit = chrome.wait()?;
        result?;
        ensure!(exit.success(), "Chromium stopped ({exit})");
        let _ = events.send_blocking(Event::Exited);
        Ok(())
    }
}

fn process(helper: &Path) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(helper);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}
struct Embed {
    id: u32,
    parent: u64,
    browser: u32,
    child: u64,
    helper: PathBuf,
    events: Sender<Event>,
    changes: Receiver<Change>,
    trace: Option<PathBuf>,
}
impl Embed {
    fn run(self) -> Result<()> {
        let mut command = process(&self.helper);
        if let Some(trace) = &self.trace {
            command.stderr(fs::File::create(trace)?);
        }
        let mut viewport = command
            .arg(self.parent.to_string())
            .arg(self.browser.to_string())
            .arg(self.child.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut input = viewport.stdin.take().unwrap();
        thread::spawn(move || {
            while let Ok(change) = self.changes.recv_blocking() {
                let result = match change {
                    Change::Layout([x, y, w, h, v]) => writeln!(input, "{x} {y} {w} {h} {v}"),
                    Change::CloseWindow => writeln!(input, "@closeWindow 0 "),
                    Change::Action(op, index, text) => {
                        writeln!(input, "@{op} {index} {}", hex::encode(text))
                    }
                };
                if result.is_err() {
                    break;
                }
            }
        });
        let mut output = BufReader::new(viewport.stdout.take().unwrap());
        let mut line = String::new();
        loop {
            line.clear();
            if output.by_ref().take(1024 * 1024).read_line(&mut line)? == 0 {
                break;
            }
            ensure!(line.ends_with('\n'), "Invalid native response");
            let status = if line.trim() == "ready" {
                Surface::Attached
            } else if line.starts_with("error ") {
                let _ = viewport.wait();
                anyhow::bail!("Could not embed the browser. {}", line.trim())
            } else {
                Surface::Frame(serde_json::from_str(&line)?)
            };
            if self
                .events
                .send_blocking(Event::Surface(self.id, status))
                .is_err()
            {
                break;
            }
        }
        ensure!(viewport.wait()?.success(), "Lost the browser viewport");
        Ok(())
    }
}
type Work = (gpui::WindowHandle<Panel>, Receiver<Change>);
async fn open_surface(
    cx: &mut gpui::AsyncApp,
    id: u32,
    root: PathBuf,
    check: Option<(PathBuf, Option<String>)>,
) -> Result<Work> {
    let (geometry, positions) = async_channel::unbounded();
    let mut bounds = cx.update(|cx| Bounds::centered(None, size(px(1180.), px(780.)), cx));
    let offset = px((id.saturating_sub(1) % 5) as f32 * 18.);
    bounds.origin.x += offset;
    bounds.origin.y += offset;
    let handle = cx
        .open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(580.), px(470.))),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("Cove Lab");
                cx.new(|cx| Panel::desktop(window, cx, id, geometry, root, check))
            },
        )
        .await?;
    crate::WINDOWS.with_borrow_mut(|wins| wins.insert(id, handle));
    Ok((handle, positions))
}
pub(crate) fn handle(w: &gpui::Window) -> Result<u64> {
    match HasWindowHandle::window_handle(w)
        .map_err(|_| anyhow::anyhow!("Window is not ready"))?
        .as_raw()
    {
        RawWindowHandle::Win32(v) => Ok(v.hwnd.get() as u64),
        RawWindowHandle::Xcb(v) => Ok(v.window.get() as u64),
        #[cfg(target_os = "linux")]
        RawWindowHandle::Xlib(v) => Ok(v.window),
        _ => anyhow::bail!("An X11 or XWayland session is required"),
    }
}
pub fn main() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    if args.first().is_some_and(|s| s == ORIGIN) {
        return relay();
    }
    let custom = env::var_os("COVE_LAB_ROOT");
    let root = custom
        .as_ref()
        .map(PathBuf::from)
        .or_else(|| directories::BaseDirs::new().map(|d| d.data_local_dir().to_path_buf()))
        .context("No data directory")?;
    let base = root.join("CoveLabDesktop");
    profile::private_dir(&base)?;
    let identity = env::var("COVE_LAB_IDENTITY").map_or(Ok(0), |s| s.parse::<u64>())?;
    if identity == 0
        && let Err(e) = updates::startup(&base, &args)
    {
        eprintln!("Install skipped: {e}")
    }
    let data = if identity == 0 {
        base.clone()
    } else {
        profile::engine_dir(&base, &format!("Isolated-{identity}"))?
    };
    let mut links = args
        .iter()
        .map(|s| model::web(s).context("Expected an HTTP or HTTPS address"))
        .collect::<Result<Vec<_>>>()?;
    let probe = custom.is_some()
        && env::var_os("COVE_TEST_DESKTOP").is_some()
        && links.len() == 1
        && links[0].starts_with("http://127.0.0.1:");
    let check = probe.then(|| {
        let from_home = if env::var_os("COVE_TEST_HOME").is_some() {
            links.pop()
        } else {
            None
        };
        (base.join("result.txt"), from_home)
    });
    #[cfg(target_os = "linux")]
    let app = gpui_platform::linux(gpui::WindowingModes::X11);
    #[cfg(windows)]
    let app = gpui_platform::application();
    app.with_quit_mode(gpui::QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            let (tx, commands) = async_channel::bounded(128);
            crate::TX.with(|t| {
                let _ = t.set(tx);
            });
            let (events, rx) = async_channel::bounded(64);
            cx.spawn(async move |cx| {
                let mut next = 1;
                let root = data.clone();
                let Ok(first) = open_surface(cx, 1, root.clone(), check).await else {
                    cx.update(|a| a.quit());
                    return;
                };
                let mut vacant = Some(first);
                let notify = events.clone();
                thread::spawn(move || {
                    let launch = Launch {
                        base,
                        data,
                        links,
                        events: notify.clone(),
                        commands,
                    };
                    if let Err(e) = launch.run() {
                        let _ = notify.send_blocking(Event::Error(format!("{e:#}")));
                    }
                });
                let mut native = std::collections::HashMap::<u32, u64>::new();
                while let Ok(event) = rx.recv().await {
                    match event {
                        Event::Exited => {
                            cx.update(|app| app.quit());
                            break;
                        }
                        Event::Message(m) => cx.update(|app| crate::deliver(m, app)),
                        Event::Found {
                            helper,
                            browser,
                            child,
                        } => {
                            if native.values().any(|v| *v == child) {
                                continue;
                            }
                            let task = if let Some(work) = vacant.take() {
                                Ok(work)
                            } else {
                                open_surface(cx, next, root.clone(), None).await
                            };
                            let Ok((window, changes)) = task else {
                                continue;
                            };
                            let id = next;
                            next += 1;
                            let Ok(Ok(parent)) = window.update(cx, |_, w, _| handle(w)) else {
                                continue;
                            };
                            native.insert(id, child);
                            let deadline = events.clone();
                            cx.spawn(async move |cx| {
                                cx.background_executor()
                                    .timer(Duration::from_secs(15))
                                    .await;
                                let _ = deadline
                                    .send(Event::Surface(id, Surface::MeasureTimeout))
                                    .await;
                            })
                            .detach();
                            let trace = probe.then(|| root.join(format!("native-{id}.trace")));
                            let tx = events.clone();
                            thread::spawn(move || {
                                let embed = Embed {
                                    id,
                                    parent,
                                    browser,
                                    child,
                                    helper,
                                    events: tx.clone(),
                                    changes,
                                    trace,
                                };
                                let status = match embed.run() {
                                    Ok(()) => Surface::Closed,
                                    Err(e) => Surface::Error(format!("{e:#}")),
                                };
                                let _ = tx.send_blocking(Event::Surface(id, status));
                            });
                        }
                        Event::Surface(id, change) => {
                            let closing = matches!(change, Surface::Closed);
                            if probe && (closing || matches!(change, Surface::Error(_))) {
                                eprintln!("Native surface {id} closed={closing}");
                            }
                            if matches!(change, Surface::Attached) {
                                let tx = events.clone();
                                cx.spawn(async move |cx| {
                                    cx.background_executor()
                                        .timer(Duration::from_millis(1800))
                                        .await;
                                    let _ = tx.send(Event::Surface(id, Surface::Local)).await;
                                })
                                .detach();
                            }
                            if let Some(window) =
                                crate::WINDOWS.with_borrow(|w| w.get(&id).copied())
                            {
                                let _ = window
                                    .update(cx, |panel, w, cx| panel.desktop_event(change, w, cx));
                            }
                            if closing {
                                native.remove(&id);
                                crate::WINDOWS.with_borrow_mut(|w| w.remove(&id));
                                crate::take_menu_action(id);
                                crate::take_panel_damage(id);
                                crate::MODES.with_borrow_mut(|m| m.remove(&id));
                            }
                        }
                        other => {
                            let (s, failure) = match other {
                                Event::Loading(s) => (s, false),
                                Event::Error(s) => (s, true),
                                _ => unreachable!(),
                            };
                            let handles: Vec<_> =
                                crate::WINDOWS.with_borrow(|w| w.values().copied().collect());
                            for h in handles {
                                let _ = h.update(cx, |p, w, cx| {
                                    if failure {
                                        p.desktop_event(Surface::Error(s.clone()), w, cx);
                                    } else {
                                        p.desktop_loading(s.clone(), cx);
                                    }
                                });
                            }
                        }
                    }
                }
            })
            .detach();
        });
    Ok(())
}
