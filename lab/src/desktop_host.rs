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

pub(crate) enum Event {
    Loading(String),
    Attached,
    Closed,
    Error(String),
    Message(Value),
}
pub(crate) struct View {
    pub focus: gpui::FocusHandle,
    pub geometry: Sender<[i32; 5]>,
    pub previous: [i32; 5],
    pub attached: bool,
    pub status: Option<String>,
    pub failed: bool,
    pub check: Option<(PathBuf, Option<String>)>,
    pub step: u8,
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
    for (file, content) in [
        ("manifest.json", include_str!("../sidebar/manifest.json")),
        ("tracking.json", include_str!("../sidebar/tracking.json")),
        ("gestures.js", include_str!("../sidebar/gestures.js")),
        ("worker.js", include_str!("../sidebar/worker.js")),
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
    geometry: Receiver<[i32; 5]>,
    window: u64,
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
            .arg("--start-fullscreen")
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        #[cfg(target_os = "linux")]
        {
            browser
                .arg("--ozone-platform=x11")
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
        let mut chrome = browser.spawn().context("Chromium could not be started")?;
        let mut command = Command::new(helper);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let result = (|| -> Result<()> {
            let mut viewport = command
                .arg(self.window.to_string())
                .arg(chrome.id().to_string())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .context("Opening the native viewport")?;
            let mut input = viewport.stdin.take().unwrap();
            let geometry = self.geometry;
            thread::spawn(move || {
                while let Ok([x, y, w, h, v]) = geometry.recv_blocking() {
                    if writeln!(input, "{x} {y} {w} {h} {v}").is_err() {
                        break;
                    }
                }
            });
            let output = viewport.stdout.take().unwrap();
            let (answer, response) = std::sync::mpsc::sync_channel(1);
            thread::spawn(move || {
                let mut line = String::new();
                let _ = BufReader::new(output).read_line(&mut line);
                let _ = answer.send(line);
            });
            let line = response
                .recv_timeout(Duration::from_secs(25))
                .unwrap_or_else(|_| "The native window did not respond.".into());
            if line.trim() != "ready" {
                let _ = viewport.kill();
                let _ = viewport.wait();
                #[cfg(target_os = "linux")]
                if chrome.try_wait()?.is_some() {
                    anyhow::bail!(
                        "Chromium exited before opening its window. Check display libraries and sandbox support. See the Ubuntu setup in the desktop guide."
                    );
                }
                anyhow::bail!("Could not embed the browser. {}", line.trim());
            }
            let _ = events.send_blocking(Event::Attached);
            ensure!(viewport.wait()?.success(), "Lost the Chromium viewport");
            Ok(())
        })();
        if result.is_err() {
            let _ = chrome.kill();
        }
        if result.is_ok() {
            let _ = events.try_send(Event::Closed);
        }
        let _ = chrome.wait();
        result
    }
}
fn handle(w: &gpui::Window) -> Result<u64> {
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
            let watchdog = events.clone();
            let (geometry, positions) = async_channel::unbounded();
            let bounds = Bounds::centered(None, size(px(1180.), px(780.)), cx);
            let task = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(580.), px(470.))),
                    ..Default::default()
                },
                move |window, cx| {
                    window.set_window_title("Cove Lab");
                    cx.new(|cx| Panel::desktop(window, cx, geometry, check))
                },
            );
            cx.spawn(async move |cx| {
                let window = match task.await {
                    Ok(w) => w,
                    Err(e) => {
                        eprintln!("Could not open GPUI window: {e}");
                        cx.update(|app| app.quit());
                        return;
                    }
                };
                let id = window
                    .update(cx, |_, w, _| handle(w))
                    .ok()
                    .and_then(Result::ok);
                crate::WINDOWS.with_borrow_mut(|wins| wins.insert(1, window));
                if let Some(id) = id {
                    thread::spawn(move || {
                        let notify = events.clone();
                        let launch = Launch {
                            base,
                            data,
                            links,
                            events,
                            commands,
                            geometry: positions,
                            window: id,
                        };
                        let status = match launch.run() {
                            Ok(()) => Event::Closed,
                            Err(e) => Event::Error(format!("{e:#}")),
                        };
                        let _ = notify.send_blocking(status);
                    });
                } else {
                    let _ = watchdog.try_send(Event::Error(
                        "No supported native window. Linux requires X11 or XWayland.".into(),
                    ));
                }
                while let Ok(event) = rx.recv().await {
                    match event {
                        Event::Message(m) => cx.update(|app| crate::deliver(m, app)),
                        other => {
                            let attached = matches!(other, Event::Attached);
                            if window
                                .update(cx, |panel, window, cx| {
                                    panel.desktop_event(other, window, cx)
                                })
                                .is_err()
                            {
                                break;
                            }
                            if attached {
                                let handle = window;
                                cx.spawn(async move |cx| {
                                    cx.background_executor()
                                        .timer(Duration::from_secs(20))
                                        .await;
                                    let _ = handle.update(cx, |p, w, cx| p.desktop_timeout(w, cx));
                                })
                                .detach();
                            }
                        }
                    }
                }
            })
            .detach();
        });
    Ok(())
}
