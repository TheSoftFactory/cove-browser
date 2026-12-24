#[cfg(target_os = "macos")]
use crate::wire;
#[cfg(target_os = "macos")]
use gpui::{App, TitlebarOptions, WindowBounds, WindowHandle, WindowOptions};
use gpui::{Bounds, Context, FontWeight, Window, div, point, prelude::*, px, rgb, size};
#[cfg(target_os = "macos")]
use std::thread;

use serde_json::{Value, json};
use std::{cell::Cell, rc::Rc};
#[path = "controls.rs"]
mod controls;

const INK: u32 = 0x272641;
const ACCENT: u32 = 0x534a9d;
const MUTED: u32 = 0x595973;
const HOVER: u32 = 0xeae9f5;
const THEMES: [(u32, u32); 6] = [
    (0xc9d0f5, 0xf4d5dd),
    (0xb7dcf0, 0xcde8df),
    (0xf7d5bc, 0xf3bec7),
    (0xc6e0c6, 0xf1e9c2),
    (0xf2c5dc, 0xead9fc),
    (0xd8dfe7, 0xe7e4dc),
];

fn num(v: &Value) -> u64 {
    v.as_u64().unwrap_or_default()
}
fn name(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn label(t: &Value) -> String {
    let s = ["name", "title", "site", "url"]
        .iter()
        .map(|key| name(&t[key]))
        .find(|s| !s.is_empty())
        .unwrap_or("New tab");
    clean(s)
}
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .take(180)
        .collect()
}

#[derive(Default)]
struct Form {
    prompt: String,
    fields: Vec<(String, String)>,
    active: usize,
    selected: bool,
    cursor: Option<usize>,
    anchor: Option<usize>,
    choice: usize,
    undo: Vec<controls::Edit>,
    redo: Vec<controls::Edit>,
    marked: String,
    dragging: bool,
    msg: Value,
    return_to: String,
}
#[derive(Default)]
pub(crate) struct Panel {
    id: u32,
    width: i32,
    footer: i32,
    pub(crate) time: [String; 3],
    win: u64,
    key_window: bool,
    frame: [i32; 4],
    data: Rc<Value>,
    page: String,
    selected: u64,
    form: Option<Form>,
    notice: String,
    route: Form,
    pub(crate) caret: Rc<Cell<[i32; 2]>>,
    route_focus: Option<usize>,
    route_result: String,
    confirm: Option<(String, Value)>,
    peers: Value,
    secret: String,
    expanded: bool,
    board: Value,
    sketch: controls::Sketch,
    browser: Value,
    icons: crate::extensions::Icons,
    icon_labels: Vec<String>,
    pub(crate) toolbar_action: Option<Value>,
    drag: Option<u64>,
    #[cfg(not(target_os = "macos"))]
    desktop: Option<crate::desktop_host::View>,
}
impl Panel {
    #[cfg(target_os = "macos")]
    fn launch_status(&self) -> Option<String> {
        None
    }
    pub(crate) fn repaint(&self, cx: &mut Context<Self>) {
        crate::changed(self.id);
        cx.notify()
    }
    fn send(&self, mut m: Value) {
        if self.win == 0 {
            return;
        }
        m["win"] = json!(self.win);
        crate::TX.with(|tx| {
            if let Some(tx) = tx.get() {
                let _ = tx.try_send(m);
            }
        });
    }
    pub(crate) fn toolbar_state(&mut self, state: Value, cx: &mut Context<Self>) {
        if self.browser == state {
            return;
        }
        let labels: Vec<_> = list(&state["actions"])
            .iter()
            .map(|v| crate::extensions::label(name(v)))
            .collect();
        if labels != self.icon_labels {
            self.icons.retain(|k, _| labels.contains(k));
            self.icon_labels = labels.clone();
            if !labels.is_empty() {
                let wanted = labels.clone();
                #[cfg(not(target_os = "macos"))]
                let profile = self.desktop.as_ref().map(|v| v.root.clone());
                let task = cx.background_executor().spawn(async move {
                    #[cfg(target_os = "macos")]
                    {
                        crate::extensions::load(wanted)
                    }
                    #[cfg(not(target_os = "macos"))]
                    {
                        profile
                            .map(|p| crate::extensions::load_desktop(&p, wanted))
                            .unwrap_or_default()
                    }
                });
                cx.spawn(async move |this, cx| {
                    let icons = task.await;
                    let _ = this.update(cx, |p, cx| {
                        if p.icon_labels == labels {
                            p.icons = icons;
                            p.repaint(cx);
                        }
                    });
                })
                .detach();
            }
        }
        self.browser = state;
        self.bind();
        self.repaint(cx);
    }
    fn bind(&mut self) {
        if self.browser["private"] == true {
            self.win = 0;
            return;
        }
        let windows = list(&self.data["windows"]);
        #[cfg(not(target_os = "macos"))]
        if let Some(view) = &mut self.desktop {
            let caption = name(&self.browser["caption"]);
            if !view.private
                && let Some((id, key)) = binding(windows, caption)
                && (view.bound == 0 || view.bound == id)
                && view.pairing != key
            {
                view.pairing = key.into();
                view.bound = id;
                view.status = Some("Connecting the workspace…".into());
                view.local = false;
                self.win = id;
                self.send(json!({"op":"frameBound","key":key}));
                return;
            }
            self.win = windows
                .iter()
                .find(|w| w["type"] == "normal" && w["id"] == view.bound)
                .map(|_| view.bound)
                .unwrap_or(0);
            return;
        }
        if self.win != 0 && windows.iter().any(|w| w["id"] == self.win) {
            return;
        }
        self.win = 0;
        let candidates: Vec<_> = windows
            .iter()
            .filter(|w| {
                ["left", "top", "width", "height"]
                    .into_iter()
                    .zip(self.frame)
                    .all(|(k, v)| (w[k].as_i64().unwrap_or(-99999) - i64::from(v)).abs() < 5)
                    && w["focused"] == self.key_window
            })
            .collect();
        if candidates.len() == 1 {
            self.win = num(&candidates[0]["id"])
        }
    }
    pub fn geometry(
        &mut self,
        frame: [i32; 4],
        [width, footer]: [i32; 2],
        key: bool,
        cx: &mut Context<Self>,
    ) {
        let before = self.win;
        let resized = self.footer != footer || self.width != width || self.frame[2..] != frame[2..];
        self.footer = footer;
        self.width = width;
        self.frame = frame;
        self.key_window = key;
        self.bind();
        if !key {
            self.secret.clear();
        }
        if resized || before != self.win || !key {
            self.repaint(cx)
        }
    }
    fn live(&self) -> &[Value] {
        list(&self.data["live"])
    }
    fn here(&self) -> &Value {
        self.live()
            .iter()
            .find(|t| t["win"] == self.win && t["active"] == true)
            .unwrap_or(&Value::Null)
    }
    fn s(&self) -> &Value {
        &self.data["s"]
    }
    fn room(&self) -> &Value {
        list(&self.s()["spaces"])
            .iter()
            .find(|s| s["id"] == self.s()["current"])
            .unwrap_or(&Value::Null)
    }
    fn tab(&self, id: u64) -> &Value {
        list(&self.s()["tabs"])
            .iter()
            .find(|s| s["id"] == id)
            .unwrap_or(&Value::Null)
    }
    pub fn count(&self) -> usize {
        self.live().iter().filter(|t| t["win"] == self.win).count()
    }
    pub fn receive(&mut self, event: &Value, cx: &mut Context<Self>) {
        let val = &event["value"];
        let other = num(&event["win"]);
        if event["event"] != "update"
            && (self.win == 0
                || (other != 0 && self.win != other)
                || (other == 0 && !self.key_window))
        {
            return;
        }
        match name(&event["event"]) {
            "update" => {
                self.data = crate::SNAPSHOT.with_borrow(Clone::clone);
                self.bind();
                #[cfg(not(target_os = "macos"))]
                self.desktop_snapshot(cx);
            }
            "routeResult" => self.route_result = clean(name(val)),
            "toast" => self.notice = name(val).to_string(),
            "page" => self.act(json!({"op":"page","page":val}), cx),
            "preview" => self.confirm = Some((name(val).into(), json!({"op":"commit"}))),
            "showKey" => {
                if self.key_window {
                    self.secret = name(val).to_string();
                    cx.spawn(async move |this, cx| {
                        cx.background_executor()
                            .timer(std::time::Duration::from_secs(30))
                            .await;
                        let _ = this.update(cx, |view, cx| {
                            view.secret.clear();
                            view.repaint(cx)
                        });
                    })
                    .detach();
                }
            }
            "syncStatus" => self.peers = val.clone(),
            _ => return,
        }
        self.repaint(cx);
    }
}
#[cfg(target_os = "macos")]
pub fn run() -> gpui::ApplicationHandle {
    let (tx, output) = async_channel::bounded(128);
    let (input, rx) = async_channel::bounded(8);
    let path = std::env::var_os("COVE_PANEL_SOCKET").expect("missing browser channel");
    thread::spawn(move || {
        let Ok(listener) = std::os::unix::net::UnixListener::bind(path) else {
            return;
        };
        for peer in listener.incoming().flatten() {
            let Ok(mut sender) = peer.try_clone() else {
                continue;
            };
            let output = output.clone();
            let mut peer = peer;
            let input = input.clone();
            let (done, closed) = async_channel::bounded::<()>(1);
            let writer = thread::spawn(move || {
                use futures::{FutureExt, executor::block_on, select};
                block_on(async move {
                    loop {
                        select! {
                            _=closed.recv().fuse()=>break,
                            value=output.recv().fuse()=>{
                                let Ok(value)=value else{break};
                                if wire::send(&mut sender,&value).is_err(){break}
                            }
                        }
                    }
                });
            });
            while let Ok(value) = wire::read_workspace(&mut peer) {
                if input.send_blocking(value).is_err() {
                    return;
                }
            }
            done.close();
            let _ = writer.join();
        }
    });
    let platform = crate::host::Embedded(gpui_platform::current_platform(false));
    gpui::Application::new_inaccessible(std::rc::Rc::new(platform)).run_embedded(
        move |cx: &mut App| {
            crate::TX.with(|slot| {
                let _ = slot.set(tx);
            });
            cx.spawn(async move |cx| {
                while let Ok(event) = rx.recv().await {
                    cx.update(|app| crate::deliver(event, app));
                }
            })
            .detach();
        },
    )
}
#[cfg(target_os = "macos")]
pub fn open(id: u32, cx: &mut App) -> gpui::Task<anyhow::Result<WindowHandle<Panel>>> {
    let bounds = Bounds::new(point(px(0.), px(0.)), size(px(1240.), px(800.)));
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(format!("Cove controls {id}").into()),
            appears_transparent: true,
            ..Default::default()
        }),
        show: false,
        focus: false,
        ..Default::default()
    };
    cx.open_window(options, move |_, cx| {
        cx.new(|_| Panel {
            route: Form {
                fields: vec![Default::default(); 2],
                ..Default::default()
            },
            id,
            width: 250,
            data: crate::SNAPSHOT.with_borrow(Clone::clone),
            page: "tabs".into(),
            ..Default::default()
        })
    })
}

#[cfg(any(not(target_os = "macos"), test))]
fn binding<'a>(windows: &'a [Value], caption: &str) -> Option<(u64, &'a str)> {
    let mut matches = windows.iter().filter_map(|w| {
        let key = w["frame"].as_str()?;
        let id = w["id"].as_u64()?;
        (id != 0
            && w["type"] == "normal"
            && w["incognito"] != true
            && key.len() == 48
            && key.bytes().all(|c| c.is_ascii_hexdigit())
            && caption.contains(&format!("Cove-{key}")))
        .then_some((id, key))
    });
    let matched = matches.next()?;
    matches.next().is_none().then_some(matched)
}
#[cfg(test)]
#[test]
fn desktop_handles_are_paired_by_one_time_identity() {
    let a = "a".repeat(48);
    let b = "b".repeat(48);
    let mut windows = vec![
        json!({"id":13,"type":"normal","frame":a}),
        json!({"id":2,"type":"normal","frame":b}),
    ];
    assert_eq!(
        binding(&windows, &format!("Cove-{a} - Chromium")),
        Some((13, a.as_str()))
    );
    assert_eq!(binding(&windows, "Cove - Chromium"), None);
    assert_eq!(binding(&windows, &format!("Cove-{a} Cove-{b}")), None);
    windows[0]["incognito"] = json!(true);
    assert_eq!(binding(&windows, &format!("Cove-{a}")), None);
}
