#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod activity;
mod addons;
mod import;
mod popups;
mod preview;
mod relay;
mod security;
mod tools;
mod updates;
mod workspace;
use preview::{Incoming, Preview};
use std::fs;
use workspace::*;
#[cfg(target_os = "macos")]
mod menu;
mod model;
mod profile;
use model::*;
use profile::Profile;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    error::Error,
    time::{Duration, Instant},
};
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Window, WindowBuilder},
};
use wry::{
    dpi::{LogicalPosition, LogicalSize},
    NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder,
};

#[derive(Debug)]
enum Message {
    Ui(Value),
    Update(Box<updates::Response>),
    Preview(String, Id, bool),
    Bar(Id, String),
    #[cfg(target_os = "macos")]
    Key(String),
    Title(Id, String),
    Load(Id, bool),
    Page(Id, String),
    Popup(Id, String),
    PopupLoad(u64, bool),
    #[cfg(not(target_os = "windows"))]
    PopupEnd(u64),
    Download(Id, String, bool),
    Private(String, Id),
}
type Proxy = EventLoopProxy<Message>;
fn rect(x: u32, y: u32, width: u32, height: u32) -> Rect {
    Rect {
        position: LogicalPosition::new(x, y).into(),
        size: LogicalSize::new(width.max(1), height.max(1)).into(),
    }
}
struct Host {
    window: Window,
    #[cfg(target_os = "linux")]
    fixed: gtk::Fixed,
}
impl Host {
    fn new(window: Window) -> Self {
        #[cfg(target_os = "linux")]
        let fixed = {
            use gtk::prelude::*;
            use tao::platform::unix::WindowExtUnix;
            let fixed = gtk::Fixed::new();
            window
                .default_vbox()
                .unwrap()
                .pack_start(&fixed, true, true, 0);
            fixed.show_all();
            fixed
        };
        Self {
            window,
            #[cfg(target_os = "linux")]
            fixed,
        }
    }
    fn size(&self) -> (u32, u32) {
        self.window
            .inner_size()
            .to_logical::<u32>(self.window.scale_factor())
            .into()
    }
    fn child(&self, b: WebViewBuilder<'_>) -> wry::Result<WebView> {
        #[cfg(target_os = "linux")]
        {
            use wry::WebViewBuilderExtUnix;
            b.build_gtk(&self.fixed)
        }
        #[cfg(not(target_os = "linux"))]
        {
            b.build_as_child(&self.window)
        }
    }
}
struct Page {
    source: Id,
    profile: Id,
    view: WebView,
    loading: Option<Instant>,
}
struct Browser {
    pages: HashMap<Id, Page>,
    popups: popups::Pool,
    shell: WebView,
    previews: HashMap<Id, Preview>,
    serial: Id,
    ctx: WebContext,
    sites: HashMap<Id, WebContext>,
    incoming: Vec<Incoming>,
    relay: Option<relay::Relay>,
    addons: addons::Catalog,
    activity: activity::Activity,
    host: Host,
    proxy: Proxy,
    profile: Profile,
    updater: updates::Updater,
    session: Session,
    pending: Option<import::Import>,
    second: Id,
    right: bool,
    overlay: bool,
    ready: bool,
    last_expire: Instant,
    titles_dirty: bool,
    last_popup: Option<Instant>,
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        rfd::MessageDialog::new()
            .set_title("Cove")
            .set_description(e.to_string())
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}
fn run() -> Result<(), Box<dyn Error>> {
    #[cfg(target_os = "macos")]
    {
        let version = std::process::Command::new("/usr/bin/sw_vers")
            .arg("-productVersion")
            .output()?;
        if String::from_utf8_lossy(&version.stdout)
            .split('.')
            .next()
            .and_then(|major| major.parse::<u32>().ok())
            .unwrap_or_default()
            < 14
        {
            return Err("Profiles require macOS 14 or later.".into());
        }
    }
    let dir = std::env::var_os("COVE_PROFILE")
        .map(std::path::PathBuf::from)
        .or_else(|| dirs::data_local_dir().map(|p| p.join("CoveBrowser2")))
        .ok_or("Cannot locate a private data directory")?;
    let incoming = Incoming::args();
    let (mut profile, mut session) = match Profile::open(dir.clone()) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && !incoming.is_empty() => {
            for item in incoming {
                item.post(&dir)?;
            }
            return Ok(());
        }
        Err(e) => return Err(e.into()),
    };
    let mut updater = updates::Updater::new(&profile.dir);
    let executable = std::env::current_exe()?;
    if updater.startup() {
        drop(profile);
        std::process::Command::new(executable)
            .args(std::env::args_os().skip(1))
            .spawn()
            .map_err(|_| {
                "Updated Cove could not start. The previous version is next to the application."
            })?;
        return Ok(());
    }
    session.expire(now(), 0);
    let activity = activity::Activity::load(&dir)?;
    let addons = addons::Catalog::load(&dir)?;
    profile.save(&session)?;
    let el = EventLoopBuilder::<Message>::with_user_event().build();
    let proxy = el.create_proxy();
    let builder = WindowBuilder::new()
        .with_title("Cove")
        .with_inner_size(LogicalSize::new(1240, 800))
        .with_min_inner_size(LogicalSize::new(780, 510));
    #[cfg(target_os = "macos")]
    let builder = {
        use tao::platform::macos::WindowBuilderExtMacOS;
        builder
            .with_title_hidden(true)
            .with_titlebar_transparent(true)
            .with_fullsize_content_view(true)
            .with_traffic_light_inset(LogicalPosition::new(16., 15.))
            .with_automatic_window_tabbing(false)
    };
    let host = Host::new(builder.build(&el)?);
    #[cfg(target_os = "macos")]
    let _menu = menu::install(proxy.clone())?;
    let ui = proxy.clone();
    let (w, h) = host.size();
    let html = include_str!("../ui/index.html")
        .replace(
            "/*CSS*/",
            concat!(
                include_str!("../ui/style.css"),
                "\n",
                include_str!("../ui/tools.css")
            ),
        )
        .replace("/*SCENE*/", include_str!("../ui/scene.js"))
        .replace(
            "/*JS*/",
            concat!(
                include_str!("../ui/app.js"),
                "\n",
                include_str!("../ui/tools.js")
            ),
        );
    let (html, verify) = security::Controls::new(&html).handler();
    let mut ctx = WebContext::new(Some(profile::engine_dir(&profile.dir, "controls")?));
    // Only this bundled document owns the control channel. It cannot follow links or open windows.
    let shell = host.child(
        WebViewBuilder::new_with_web_context(&mut ctx)
            .with_bounds(rect(0, 0, w, h))
            .with_html(html)
            .with_devtools(false)
            .with_permission_handler(|_| wry::PermissionResponse::Deny)
            .with_download_started_handler(|_, _| false)
            .with_navigation_handler(|url| url == "about:blank" || url.is_empty())
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_ipc_handler(move |r| {
                if let Some(body) = verify(r.body(), 6 * 1024 * 1024) {
                    if let Ok(v) = serde_json::from_str(body) {
                        let _ = ui.send_event(Message::Ui(v));
                    }
                }
            }),
    )?;
    let mut app = Browser {
        pages: HashMap::new(),
        popups: popups::Pool::default(),
        shell,
        previews: HashMap::new(),
        serial: u64::MAX,
        sites: HashMap::new(),
        incoming,
        relay: None,
        addons,
        activity,
        ctx,
        host,
        proxy,
        profile,
        updater,
        session,
        pending: None,
        second: 0,
        right: false,
        overlay: false,
        ready: false,
        last_expire: Instant::now(),
        titles_dirty: false,
        last_popup: None,
    };
    let mut tick = Instant::now();
    el.run(move |ev, target, control| {
        #[cfg(target_os = "macos")]
        let _keep = &_menu;
        // Routing state changes on Cove messages and window lifetime events,
        // not on pointer movement, repaint or idle wakeups.
        let mut refresh_popups = matches!(
            &ev,
            Event::UserEvent(_)
                | Event::WindowEvent {
                    event: WindowEvent::CloseRequested | WindowEvent::Destroyed,
                    ..
                }
        );
        match ev {
            Event::LoopDestroyed => app.save(),
            Event::Opened { urls } => {
                for url in urls {
                    if let Some(url) = web(url.as_str()) {
                        app.incoming.push(Incoming {
                            url,
                            source: String::new(),
                        });
                    }
                }
            }
            Event::WindowEvent {
                window_id,
                event: WindowEvent::CloseRequested,
                ..
            } if window_id != app.host.window.id() => {
                app.popups.destroy(window_id);
                app.previews
                    .retain(|_, p| p.window.as_ref().is_none_or(|h| h.window.id() != window_id));
            }
            Event::UserEvent(Message::Private(url, space)) => {
                if let Err(err) = app.preview(target, &url, space, true, true) {
                    app.info(err.to_string());
                }
            }
            Event::UserEvent(Message::Preview(url, space, little)) => {
                if let Err(err) = app.preview(target, &url, space, little, false) {
                    app.info(err.to_string());
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                app.save();
                *control = ControlFlow::Exit;
                return;
            }
            Event::WindowEvent {
                window_id,
                event: WindowEvent::Destroyed,
                ..
            } => app.popups.destroy(window_id),
            Event::WindowEvent {
                window_id,
                event: WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. },
                ..
            } => {
                if window_id == app.host.window.id() {
                    app.layout();
                } else {
                    app.popups.resize(window_id);
                    if let Some(p) = app.previews.values().find(|p| {
                        p.window
                            .as_ref()
                            .is_some_and(|host| host.window.id() == window_id)
                    }) {
                        p.layout(&app.host, app.overlay, 0);
                    }
                }
            }
            Event::UserEvent(msg) => app.handle(msg),
            _ => {}
        }
        if Instant::now() >= tick {
            tick = Instant::now() + Duration::from_millis(850);
            app.tick();
            refresh_popups = true;
        }
        if refresh_popups {
            app.service_popups(target);
        }
        *control = ControlFlow::WaitUntil(tick);
    })
}
impl Browser {
    fn js(&self, f: &str, v: impl serde::Serialize) {
        if self.ready {
            let _ = self.shell.evaluate_script(&format!(
                "window.{f}({})",
                serde_json::to_string(&v).unwrap()
            ));
        }
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.js("toast", msg.as_ref());
    }
    fn save(&mut self) {
        if let Err(e) = self.profile.save(&self.session) {
            self.info(format!("Could not save tabs: {e}"));
        }
    }
    fn active(&self) -> Id {
        if self.right && self.second != 0 {
            self.second
        } else {
            self.session.active()
        }
    }
    fn has(&self, id: Id) -> bool {
        id != 0 && (id == self.session.active() || id == self.second)
    }
    fn render(&self) {
        let id = self.active();
        let page = self.pages.get(&id);
        let can_back = page.is_some_and(|p| p.view.can_go_back().unwrap_or(false));
        let can_fwd = page.is_some_and(|p| p.view.can_go_forward().unwrap_or(false));
        let loading: Vec<_> = self
            .pages
            .iter()
            .filter(|(_, p)| p.loading.is_some())
            .map(|(id, _)| id)
            .collect();
        let protected: Vec<_> = self
            .session
            .tabs
            .iter()
            .filter(|t| security::transient(&t.url))
            .map(|t| t.id)
            .collect();
        self.js("update",json!({"protected":protected,"s":&self.session,"id":id,"second":self.second,"back":can_back,"forward":can_fwd,"loading":loading,"mac":cfg!(target_os="macos"),"windows":cfg!(target_os="windows"),"addons":self.addons.list(),"paired":self.relay.is_some()}));
    }
    fn page_bounds(&self, id: Id, left: u32, w: u32, h: u32) -> Rect {
        let gap = 7;
        let top = 45;
        let width = w.saturating_sub(left + gap);
        let half = width.saturating_sub(gap) / 2;
        let (x, dx) = if self.second == 0 || !self.has(id) {
            (left, width)
        } else if id == self.second {
            (left + half + gap, width.saturating_sub(half + gap))
        } else {
            (left, half)
        };
        rect(x, top, dx, h.saturating_sub(top + gap))
    }
    fn sidebar_width(&self) -> u32 {
        if self.session.sidebar {
            self.session.width
        } else {
            7
        }
    }
    fn layout(&self) {
        let (w, h) = self.host.size();
        let left = self.sidebar_width();
        let _ = self.shell.set_bounds(rect(0, 0, w, h));
        let peek = self.peeking();
        for p in self.previews.values() {
            p.layout(&self.host, self.overlay, left);
        }
        for (&id, p) in &self.pages {
            let show = self.has(id) && !self.overlay && !peek;
            #[cfg(target_os = "macos")]
            {
                use wry::WebViewExtMacOS;
                // Hidden WebKit views in a window can still run display links.
                // Keep the view alive off-window. Attach before sizing or focus.
                let view = p.view.webview();
                if !self.has(id) {
                    if view.window().is_some() {
                        view.setHidden(true);
                        view.removeFromSuperview();
                    }
                    continue;
                }
                if view.window().is_none() {
                    let Some(parent) = self.shell.webview().window().and_then(|w| w.contentView())
                    else {
                        continue;
                    };
                    parent.addSubview(&view);
                }
            }
            if show {
                let _ = p.view.set_bounds(self.page_bounds(id, left, w, h));
            }
            let _ = p.view.set_visible(show);
        }
    }
    fn build_page(&mut self, id: Id) -> Result<(), Box<dyn Error>> {
        let Some(tab) = self.session.tab(id) else {
            return Ok(());
        };
        let profile = self.session.profile_for(tab.space);
        let store = self.session.identity(profile).unwrap().store;
        // Start hidden loads at their actual viewport. The generic builder's
        // temporary 1x1 frame can force a very tall layout on background tabs.
        let (w, h) = self.host.size();
        let bounds = self.page_bounds(id, self.sidebar_width(), w, h);
        let ctx = preview::context(&mut self.sites, &self.profile, store, profile)?;
        self.serial -= 1;
        let source = self.serial;
        let builder = site_builder(
            ctx,
            &self.proxy,
            source,
            &tab.url,
            store,
            self.addons.native(profile),
            self.popups.handler(&self.proxy, source, false),
        );
        let view = self.host.child(builder.with_bounds(bounds))?;
        if tab.zoom != 100 {
            let _ = view.zoom(tab.zoom as f64 / 100.);
        }
        self.pages.insert(
            id,
            Page {
                source,
                view,
                profile,
                loading: Some(Instant::now()),
            },
        );
        Ok(())
    }
    fn sync(&mut self) {
        if self.session.active() == 0
            || self.second == self.session.active()
            || !self
                .session
                .tab(self.second)
                .is_some_and(|t| t.visible_in(self.session.current))
        {
            self.second = 0;
            self.right = false;
        }
        self.pages.retain(|id, p| {
            self.session
                .tab(*id)
                .is_some_and(|t| self.session.profile_for(t.space) == p.profile)
        });
        self.previews.retain(|_, p| {
            self.session.space(p.space).is_some()
                && self.session.profile_for(p.space) == p.profile
                && (p.window.is_some() || p.space == self.session.current)
        });
        if self.ready {
            for id in [self.session.active(), self.second] {
                if id != 0 && !self.pages.contains_key(&id) {
                    if let Err(err) = self.build_page(id) {
                        self.info(format!("Page could not open: {err}"));
                    }
                }
            }
        }
        self.layout();
        self.render();
        self.save();
    }
    fn address(&mut self, id: Id) -> bool {
        let Some(t) = self.session.tab_mut(id) else {
            return false;
        };
        if let Some(u) = self
            .pages
            .get(&id)
            .and_then(|p| p.view.url().ok())
            .and_then(|s| web(&s))
        {
            if t.url != u {
                t.url = u;
                return true;
            }
        }
        false
    }
    fn tick(&mut self) {
        if !self.ready {
            return;
        }
        self.poll_tools();
        self.popups.tick(&self.proxy);
        if self.last_expire.elapsed().as_secs() >= 60 {
            let before = self.session.tabs.len();
            self.session.expire(now(), self.second);
            self.last_expire = Instant::now();
            if self.session.tabs.len() != before {
                self.sync();
            }
        }
        let mut change = std::mem::take(&mut self.titles_dirty);
        for id in [self.session.active(), self.second] {
            if id == 0 {
                continue;
            }
            change |= self.address(id);
            if let Some(p) = self.pages.get_mut(&id) {
                if p.loading
                    .is_some_and(|start| start.elapsed().as_secs() > 24)
                {
                    p.loading = None;
                    change = true;
                    self.info("The page is taking a while. Try Reload or check the address.");
                }
            }
        }
        if change {
            self.render();
            self.save();
        }
    }
    fn handle(&mut self, mut m: Message) {
        // A restored tab can have the same tab ID but a completely new view
        // and cookie store. Resolve the sending view before acting on events.
        if let Message::Page(id, _)
        | Message::Load(id, _)
        | Message::Title(id, _)
        | Message::Download(id, _, _)
        | Message::Popup(id, _) = &mut m
        {
            if !self.previews.contains_key(id) {
                let Some((&tab, _)) = self.pages.iter().find(|(_, p)| p.source == *id) else {
                    return;
                };
                *id = tab;
            }
        }
        // Bound automatic popups independently of user-selected new tabs.
        if matches!(&m,Message::Popup(id,_) if self.has(*id)||self.previews.contains_key(id)) {
            let now = Instant::now();
            if self
                .last_popup
                .is_some_and(|t| now.duration_since(t) < Duration::from_secs(2))
            {
                return;
            }
            self.last_popup = Some(now);
        }
        match m {
            Message::Download(id, name, ok) => {
                if let Some(profile) = self.pages.get(&id).map(|p| p.profile).or_else(|| {
                    self.previews
                        .get(&id)
                        .filter(|p| !p.private)
                        .map(|p| p.profile)
                }) {
                    self.activity.download(profile, name, ok);
                    self.info(if ok {
                        "Download finished"
                    } else {
                        "Download canceled or failed"
                    });
                }
            }
            #[cfg(target_os = "macos")]
            Message::Key(k) => {
                if self.popups.shortcut(&k) {
                    return;
                }
                let little = self
                    .previews
                    .iter()
                    .find(|(_, p)| p.window.as_ref().is_some_and(|w| w.window.is_focused()))
                    .map(|(id, _)| *id);
                let active = little.or_else(|| self.peek_id().filter(|_| !self.overlay));
                if let Some(id) = active.filter(|_| {
                    matches!(
                        k.as_str(),
                        "close" | "back" | "forward" | "reload" | "escape" | "address"
                    )
                }) {
                    self.bar(id, &k);
                } else {
                    if little.is_some() {
                        self.host.window.set_focus();
                    }
                    self.js("shortcut", k);
                }
            }
            Message::Bar(id, cmd) => self.bar(id, &cmd),
            Message::Load(id, start) if self.previews.contains_key(&id) => {
                self.previews.get_mut(&id).unwrap().refresh();
                if !start {
                    self.decorate(id, true);
                }
            }
            Message::Page(id, cmd) if self.previews.contains_key(&id) => {
                if matches!(
                    cmd.as_str(),
                    "close" | "escape" | "back" | "forward" | "reload" | "address"
                ) {
                    self.bar(id, &cmd);
                } else if let Some(url) = cmd
                    .strip_prefix("peek:")
                    .or_else(|| cmd.strip_prefix("split:"))
                    .and_then(web)
                {
                    let p = &self.previews[&id];
                    let _ = self.proxy.send_event(if p.private {
                        Message::Private(url, p.space)
                    } else {
                        Message::Preview(url, p.space, true)
                    });
                }
            }
            Message::Popup(id, url) if self.previews.contains_key(&id) => {
                let p = &self.previews[&id];
                let _ = self.proxy.send_event(if p.private {
                    Message::Private(url, p.space)
                } else {
                    Message::Preview(url, p.space, true)
                });
            }
            Message::PopupLoad(serial, loading) => self.popups.changed(serial, loading),
            #[cfg(not(target_os = "windows"))]
            Message::PopupEnd(serial) => self.popups.close(serial),
            Message::Update(response) => {
                if let Some(note) = self.updater.complete(*response) {
                    self.info(note);
                }
                self.js("updateStatus", self.updater.state());
            }
            Message::Ui(v) => {
                if let Err(e) = self.command(v) {
                    self.info(e.to_string());
                }
            }
            Message::Title(id, title) => {
                if self.pages.contains_key(&id) && !title.is_empty() {
                    if let Some(t) = self.session.tab_mut(id) {
                        if t.title != title {
                            t.title = title;
                            self.titles_dirty = true;
                        }
                    }
                }
            }
            Message::Load(id, start) => {
                if let Some(p) = self.pages.get_mut(&id) {
                    p.loading = start.then(Instant::now);
                    if !start {
                        self.decorate(id, true);
                    }
                    self.address(id);
                    if !start {
                        self.record(id);
                    }
                    if self.has(id) {
                        self.render();
                        self.save();
                    } else {
                        // Coalesce background loads. Foreground origins still
                        // update immediately for every navigation.
                        self.titles_dirty = true;
                    }
                }
            }
            Message::Popup(id, url) if self.has(id) && !self.overlay && !self.peeking() => {
                // A website cannot select a different sign-in profile through
                // popup routing without an explicit user decision.
                let (_, space) = self.session.route(&url, "Popup", false);
                let destination = self.session.profile_for(space);
                if self.session.profile_for(self.session.current) != destination {
                    let host = url::Url::parse(&url)
                        .ok()
                        .and_then(|u| u.host_str().map(str::to_owned))
                        .unwrap_or_default();
                    let name = &self.session.identity(destination).unwrap().name;
                    if rfd::MessageDialog::new().set_title("Switch profile for this popup?")
                        .set_description(format!("A site asked to open {host}. Your routing rule would open it with the {name} profile. Allow this switch?"))
                        .set_buttons(rfd::MessageButtons::YesNo).show()!=rfd::MessageDialogResult::Yes{
                        return;
                    }
                }
                self.route(&url, "Popup");
            }
            Message::Page(id, msg) if self.has(id) && !self.overlay && !self.peeking() => {
                if msg == "focus" {
                    if self.right != (self.second == id) {
                        self.right = self.second == id;
                        self.render();
                    }
                } else if let Some(u) = msg.strip_prefix("peek:").and_then(web) {
                    let _ = self
                        .proxy
                        .send_event(Message::Preview(u, self.session.current, false));
                } else if let Some(u) = msg.strip_prefix("split:").and_then(web) {
                    self.open(&u, "split");
                } else if matches!(
                    msg.as_str(),
                    "back"
                        | "forward"
                        | "reload"
                        | "new"
                        | "close"
                        | "restore"
                        | "address"
                        | "pin"
                        | "side"
                        | "next"
                        | "prev"
                        | "zoomIn"
                        | "zoomOut"
                        | "resetZoom"
                        | "find"
                        | "home"
                        | "split"
                        | "archive"
                        | "settings"
                        | "private"
                        | "tools"
                        | "escape"
                ) {
                    self.js("shortcut", msg);
                }
            }
            _ => {}
        }
    }
    fn select(&mut self, id: Id) {
        if id == self.second && id != 0 {
            self.right = true;
        } else {
            if self
                .session
                .tab(id)
                .is_some_and(|t| !t.visible_in(self.session.current))
                || id == 0
            {
                self.second = 0;
            }
            if self.right && self.second != 0 && id != self.session.active() && id != 0 {
                self.second = id;
            } else {
                self.right = false;
                self.session.select(id);
            }
        }
    }
    fn open(&mut self, url: &str, mode: &str) {
        let current = self.active();
        if mode == "address" && current != 0 {
            if let Some(p) = self.pages.get_mut(&current) {
                if let Err(err) = p.view.load_url(url) {
                    self.info(err.to_string());
                    return;
                }
                p.loading = Some(Instant::now());
            }
            if let Some(t) = self.session.tab_mut(current) {
                t.url = url.to_owned();
                t.touched = now();
            }
        } else {
            let id = self.session.insert(self.session.current, "", url, 0, false);
            if mode == "split" && current != 0 {
                self.second = id;
                self.right = true;
            } else {
                self.select(id);
            }
        }
        self.sync();
        self.focus();
    }
    fn focus(&self) {
        if !self.overlay && self.peeking() {
            let _ = self.previews[&self.peek_id().unwrap()].view.focus();
        } else if self.overlay || self.active() == 0 {
            let _ = self.shell.focus();
        } else if let Some(p) = self.pages.get(&self.active()) {
            #[cfg(target_os = "macos")]
            if wry::WebViewExtMacOS::webview(&p.view).window().is_none() {
                return;
            }
            let _ = p.view.focus();
        }
    }
    fn split(&mut self, id: Id) {
        if id != 0
            && id != self.session.active()
            && self.session.active() != 0
            && self
                .session
                .tab(id)
                .is_some_and(|t| t.visible_in(self.session.current))
        {
            self.second = id;
            self.right = true;
        } else {
            self.second = 0;
            self.right = false;
        }
    }
    fn close(&mut self, id: Id, remove_pin: bool) {
        let Some(t) = self.session.tab(id) else {
            return;
        };
        let pin = t.pin.clone();
        self.pages.remove(&id);
        if id == self.second {
            self.second = 0;
            self.right = false;
        } else if id == self.session.active() {
            let other = self.second;
            self.second = 0;
            self.right = false;
            if other != 0 || pin.is_some() {
                self.session.select(other);
            }
        }
        if let Some(url) = pin.filter(|_| !remove_pin) {
            self.session.tab_mut(id).unwrap().url = url;
        } else {
            self.session.close(id);
        }
    }

    fn command(&mut self, v: Value) -> Result<(), Box<dyn Error>> {
        let op = v["op"].as_str().unwrap_or_default();
        let id = v["id"].as_u64().unwrap_or(self.active());
        let text = v["text"].as_str().unwrap_or("");
        let val = v["value"].as_u64().unwrap_or_default();
        let cur = self.session.current;
        let theme = (v["theme"].as_u64().unwrap_or(0) % 6) as usize;
        let name = label(text);
        match op {
            "ready" => {
                self.ready = true;
                // Open launch URLs when the controls are ready, without waiting for the inbox timer.
                if self.poll_tools() {
                    return Ok(());
                }
            }
            "drag" => {
                let _ = self.host.window.drag_window();
                return Ok(());
            }
            "maximize" => {
                let w = &self.host.window;
                w.set_maximized(!w.is_maximized());
                return Ok(());
            }
            "overlay" => {
                self.overlay = v["open"] == true;
                self.layout();
                self.focus();
                return Ok(());
            }
            "navigate" => {
                let url = resolve(text, &self.session.engine)?;
                match v["mode"].as_str().unwrap_or("new") {
                    "private" => {
                        let _ = self.proxy.send_event(Message::Private(url, cur));
                    }
                    "address" => self.open(&url, "address"),
                    "split" => self.open(&url, "split"),
                    "peek" | "little" => {
                        let _ = self.proxy.send_event(Message::Preview(
                            url,
                            cur,
                            v["mode"] == "little",
                        ));
                    }
                    _ => self.route(&url, "Cove"),
                }
                return Ok(());
            }
            "back" | "forward" | "reload" | "stop" | "find" | "zoom" => {
                if let Some(p) = self.pages.get_mut(&id) {
                    match op {
                        "back" => p.view.go_back()?,
                        "forward" => p.view.go_forward()?,
                        "reload" => p.view.reload()?,
                        "stop" => {
                            p.view.evaluate_script("window.stop()")?;
                            p.loading = None;
                        }
                        "find" => {
                            let reverse = v["reverse"] == true;
                            p.view.evaluate_script(&format!(
                                "window.find({},false,{reverse},true,false,true,false)",
                                json!(text)
                            ))?;
                            return Ok(());
                        }
                        "zoom" => {
                            let z = val.clamp(30, 300) as u16;
                            p.view.zoom(z as f64 / 100.)?;
                            self.session.tab_mut(id).unwrap().zoom = z;
                            self.info(format!("{z}%"));
                        }
                        _ => {}
                    }
                }
            }
            "home" => self.select(0),
            "select" => {
                if self.session.tab(id).is_some() {
                    self.select(id);
                }
            }
            "split" => self.split(id),
            "close" | "remove" => self.close(id, op == "remove"),
            "reset" => {
                if let Some(t) = self.session.tab_mut(id) {
                    if let Some(u) = &t.pin {
                        t.url = u.clone();
                        self.pages.remove(&id);
                        self.select(id);
                    }
                }
            }
            "setPin" => {
                if let Some(t) = self.session.tab_mut(id) {
                    t.pin = Some(t.url.clone());
                }
            }
            "rename" => {
                if let Some(t) = self.session.tab_mut(id) {
                    t.name = name;
                }
            }
            "place" => self.session.place(
                id,
                v["space"].as_u64().unwrap_or(cur),
                val,
                v["pin"] == true,
                v["before"].as_u64().unwrap_or(0),
            ),
            "clear" => {
                let ids: Vec<_> = self
                    .session
                    .tabs
                    .iter()
                    .filter(|t| t.space == cur && t.pin.is_none() && !self.has(t.id))
                    .map(|t| t.id)
                    .collect();
                for id in ids {
                    self.session.close(id);
                }
            }
            "restore" => {
                self.second = 0;
                self.right = false;
                self.session.restore(id);
            }
            "empty" => self.session.archive.clear(),
            "space" => {
                if self.session.space(id).is_some() {
                    self.second = 0;
                    self.right = false;
                    self.session.switch(id);
                }
            }
            "addSpace" if !name.is_empty() => {
                self.second = 0;
                self.right = false;
                let id = self.session.add_space(&name, theme);
                self.session.switch(id);
            }
            "editSpace" if !name.is_empty() => {
                if let Some(s) = self.session.spaces.iter_mut().find(|s| s.id == cur) {
                    s.theme = theme;
                    s.name = name;
                }
            }
            "deleteSpace" if self.session.spaces.len() > 1 => {
                self.session.spaces.retain(|s| s.id != cur);
                self.session
                    .rules
                    .retain(|r| r.target != Destination::Space || r.space != cur);
                self.session.reset_shared();
                self.session.switch(self.session.spaces[0].id);
                self.second = 0;
                self.right = false;
                let ids: Vec<_> = self
                    .session
                    .tabs
                    .iter()
                    .filter(|t| t.space == cur)
                    .map(|t| t.id)
                    .collect();
                for id in ids {
                    self.session.close(id);
                }
            }
            "addFolder" if !name.is_empty() => {
                self.session.add_folder(cur, &name);
            }
            "editFolder" | "fold" | "deleteFolder" => {
                let s = self
                    .session
                    .spaces
                    .iter_mut()
                    .find(|s| s.id == cur)
                    .unwrap();
                if let Some(f) = s.folders.iter_mut().find(|f| f.id == id) {
                    match op {
                        "fold" => f.folded = !f.folded,
                        "deleteFolder" => {
                            s.folders.retain(|f| f.id != id);
                            for t in &mut self.session.tabs {
                                if t.folder == id {
                                    t.folder = 0;
                                }
                            }
                        }
                        _ => {
                            if !name.is_empty() {
                                f.name = name;
                            }
                        }
                    }
                }
            }
            "side" => self.session.sidebar = !self.session.sidebar,
            "width" => self.session.width = val.clamp(206, 380) as u32,
            "hint" => self.session.hint = false,
            "preferences" => {
                if matches!(text, "DuckDuckGo" | "Bing" | "Google") {
                    self.session.engine = text.to_owned();
                }
                if matches!(val, 0 | 12 | 24 | 168 | 720) {
                    self.session.hours = val;
                }
                self.session.clock24 = v["clock"] == true;
            }
            "import" => {
                self.pending = None;
                if let Some(file) = rfd::FileDialog::new()
                    .add_filter(
                        "Arc export or bookmarks",
                        &["md", "markdown", "html", "htm", "txt"],
                    )
                    .pick_file()
                {
                    if file.metadata()?.len() > 16 * 1024 * 1024 {
                        return Err("Choose a file under 16 MB.".into());
                    }
                    let html = file
                        .extension()
                        .and_then(|s| s.to_str())
                        .is_some_and(|s| matches!(s.to_lowercase().as_str(), "html" | "htm"));
                    let batch = import::Import::parse(
                        std::str::from_utf8(&profile::read_limited(&file, 16 * 1024 * 1024)?)?,
                        html,
                    )?;
                    self.js("preview", batch.preview());
                    self.pending = Some(batch);
                }
                return Ok(());
            }
            "commit" => {
                if let Some(batch) = self.pending.take() {
                    self.second = 0;
                    self.right = false;
                    let n = batch.apply(&mut self.session);
                    self.info(format!("Added {n} links"));
                }
            }
            "cancelImport" => {
                self.pending = None;
                return Ok(());
            }
            "export" => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("Cove Spaces.md")
                    .save_file()
                {
                    profile::atomic(&path, import::export(&self.session).as_bytes())?;
                    self.info("Links exported");
                }
                return Ok(());
            }
            _ => return self.tool(op, &v),
        }
        self.sync();
        if matches!(
            op,
            "select" | "home" | "split" | "close" | "restore" | "space" | "ready"
        ) {
            self.focus();
        }
        Ok(())
    }
}

fn site_builder<'a>(
    ctx: &'a mut WebContext,
    proxy: &Proxy,
    id: Id,
    url: &str,
    store: [u8; 16],
    native: Option<std::path::PathBuf>,
    popup: impl Fn(String, wry::NewWindowFeatures) -> NewWindowResponse + 'static,
) -> WebViewBuilder<'a> {
    #[cfg(not(target_os = "windows"))]
    let _ = native;
    #[cfg(not(target_os = "macos"))]
    let _ = store;
    let (a, b, c, d, e) = (
        proxy.clone(),
        proxy.clone(),
        proxy.clone(),
        proxy.clone(),
        proxy.clone(),
    );
    // A page never gets the shell command parser. Only a tiny event vocabulary is accepted here.
    let token = format!(
        "{:032x}:",
        u128::from_ne_bytes({
            let mut b = [0u8; 16];
            getrandom::fill(&mut b).expect("OS randomness");
            b
        })
    );
    let script = include_str!("../ui/page.js").replace("@TOKEN@", &token);
    let builder = WebViewBuilder::new_with_web_context(ctx)
        .with_url(url)
        .with_bounds(rect(0, 0, 1, 1))
        .with_visible(false)
        .with_focused(false)
        .with_back_forward_navigation_gestures(true)
        .with_hotkeys_zoom(false)
        .with_devtools(false)
        .with_clipboard(false)
        .with_navigation_handler(|url| security::may_navigate(&url))
        .with_permission_handler(|_| wry::PermissionResponse::Deny)
        .with_new_window_req_handler(popup)
        .with_document_title_changed_handler(move |t| {
            let _ = b.send_event(Message::Title(id, label(&t)));
        })
        .with_on_page_load_handler(move |event, _| {
            let _ = c.send_event(Message::Load(id, matches!(event, PageLoadEvent::Started)));
        })
        .with_download_started_handler(|_, dest| {
            let name = dest
                .file_name()
                .and_then(|v| v.to_str())
                .unwrap_or("download");
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Save download")
                .set_file_name(label(name))
                .save_file()
            {
                *dest = path;
                true
            } else {
                false
            }
        })
        .with_download_completed_handler(move |_, path, ok| {
            let name = path
                .as_deref()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .map(label)
                .unwrap_or_else(|| "Download".into());
            let _ = d.send_event(Message::Download(id, name, ok));
        })
        .with_initialization_script(script)
        .with_ipc_handler(move |r| {
            if let Some(k) = r.body().strip_prefix(&token).filter(|k| k.len() < 32768) {
                if let Some(url) = k.strip_prefix("link:").and_then(web) {
                    let _ = a.send_event(Message::Popup(id, url));
                } else {
                    let _ = e.send_event(Message::Page(id, k.to_owned()));
                }
            }
        });
    #[cfg(target_os = "windows")]
    let builder = {
        use wry::WebViewBuilderExtWindows;
        let builder = builder.with_browser_accelerator_keys(false);
        if let Some(path) = native {
            builder
                .with_browser_extensions_enabled(true)
                .with_extensions_path(path)
        } else {
            builder
        }
    };

    #[cfg(target_os = "macos")]
    let builder = {
        use wry::WebViewBuilderExtDarwin;
        builder.with_data_store_identifier(store)
    };
    builder
}
