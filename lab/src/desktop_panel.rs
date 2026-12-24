// GPUI owns this window. A single process-bound browser child covers just
// the document rectangle. Hide it when a native dialog or Start Page is up.
use crate::desktop_host::{Change, Surface, View};
include!("desktop_probe.rs");
impl Panel {
    pub(crate) fn desktop(
        window: &mut Window,
        cx: &mut Context<Self>,
        id: u32,
        geometry: async_channel::Sender<Change>,
        root: std::path::PathBuf,
        check: Option<(std::path::PathBuf, Option<String>)>,
    ) -> Self {
        let focus = cx.focus_handle();
        cx.spawn(async move |this, cx| {
            loop {
                let now = jiff::Zoned::now();
                let formatted = [
                    now.strftime("%I:%M %p").to_string(),
                    now.strftime("%H:%M").to_string(),
                    now.strftime("%A, %B %d").to_string(),
                ];
                if this
                    .update(cx, |panel, cx| {
                        panel.time = formatted;
                        if panel.home() {
                            cx.notify()
                        }
                    })
                    .is_err()
                {
                    break;
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(60 - now.second() as u64))
                    .await;
            }
        })
        .detach();
        let panel = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            // Keep the native parent alive until Chromium handles beforeunload
            // and actually closes its child. A cancelled close keeps GPUI too.
            panel
                .update(cx, |panel, _| !panel.request_window_close())
                .unwrap_or(true)
        });
        window.focus(&focus, cx);
        cx.observe_window_activation(window, |p, w, cx| {
            p.key_window = w.is_window_active();
            if !p.key_window {
                p.secret.clear();
            }
            cx.notify();
        })
        .detach();
        Self {
            route: Form {
                fields: vec![Default::default(); 2],
                ..Default::default()
            },
            desktop: Some(View {
                focus,
                root,
                bound: 0,
                pairing: String::new(),
                local: false,
                private: false,
                inset: None,
                geometry,
                previous: [0; 5],
                attached: false,
                timeout: false,
                status: Some("Checking Chromium…".into()),
                failed: false,
                check,
                step: 0,
            }),
            key_window: true,
            frame: [0, 0, 1180, 780],
            id,
            width: 250,
            footer: 38,
            data: crate::SNAPSHOT.with_borrow(Clone::clone),
            page: "tabs".into(),
            ..Default::default()
        }
    }
    fn request_window_close(&self) -> bool {
        if self.win != 0
            && self
                .desktop
                .as_ref()
                .is_some_and(|v| v.attached && !v.failed && v.status.is_none())
        {
            self.send(command("closeWindow"));
            return true;
        }
        self.desktop.as_ref().is_some_and(|v| {
            v.attached && !v.failed && v.geometry.try_send(Change::CloseWindow).is_ok()
        })
    }
    fn launch_status(&self) -> Option<String> {
        let view = self.desktop.as_ref()?;
        if !view.failed && view.timeout && view.inset.is_none() {
            let help = if cfg!(target_os = "linux") {
                "Check X11, the session bus and AT-SPI, then reopen the window."
            } else {
                "Check Windows accessibility and reopen the window."
            };
            return Some(format!("Waiting for the page boundary. {help}"));
        }
        view.status.clone()
    }
    pub(crate) fn desktop_loading(&mut self, text: String, cx: &mut Context<Self>) {
        if let Some(v) = &mut self.desktop
            && !v.private
            && !v.local
        {
            v.status = Some(text);
            cx.notify();
        }
    }
    pub(crate) fn desktop_event(
        &mut self,
        event: Surface,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(v) = &mut self.desktop else { return };
        match event {
            Surface::Closed => window.remove_window(),
            Surface::MeasureTimeout => v.timeout = true,
            Surface::Local => {
                if v.bound == 0 && !v.failed {
                    v.local = true;
                    v.status = None;
                    if !v.private {
                        window.set_window_title("Cove Lab · Window");
                    }
                }
            }
            Surface::Error(s) => {
                if let Some((f, _)) = &v.check {
                    let _ = std::fs::write(f, &s);
                }
                v.failed = true;
                v.status = Some(s);
            }
            Surface::Attached => {
                v.attached = true;
                v.status = Some("Connecting the workspace…".into());
            }
            Surface::Frame(mut state) => {
                v.inset = state["inset"].as_i64().filter(|n| *n >= 0);
                if v.private || state["private"] == true {
                    v.private = true;
                    v.local = true;
                    v.bound = 0;
                    v.status = None;
                    self.win = 0;
                    state["private"] = json!(true);
                    window.set_window_title("Cove Lab · Private");
                }
                let edit = state["locationFocus"] == true
                    && self.browser["locationFocus"] != true
                    && v.attached
                    && v.status.is_none()
                    && self.form.is_none();
                if v.check.is_some() {
                    eprintln!(
                        "Frame {} · inset {:?} · {} controls · {} rows",
                        self.id,
                        v.inset,
                        list(&state["actions"]).len(),
                        list(&state["tabs"]).len()
                    );
                }
                self.toolbar_state(state, cx);
                if self.win != 0 {
                    window.set_window_title("Cove Lab");
                }
                if edit {
                    window.focus(&self.desktop.as_ref().unwrap().focus, cx);
                    self.act(nav("address", &self.address().1), cx);
                }
            }
        }
        self.desktop_snapshot(cx);
        cx.notify();
    }
    pub(super) fn desktop_snapshot(&mut self, cx: &mut Context<Self>) {
        let Some(view) = &mut self.desktop else {
            return;
        };
        if let Some((out, _)) = &view.check {
            use std::io::Write;
            if let Ok(mut log) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(out.with_extension("trace"))
            {
                let _ = writeln!(
                    log,
                    "Host {} step {} bound {} connected {} attached {} inset {:?} rows {} menu {} ext {} actions {} marker {} live {} local {} private {}",
                    self.id,
                    view.step,
                    view.bound != 0,
                    self.win != 0,
                    view.attached,
                    view.inset,
                    list(&self.browser["tabs"]).len(),
                    self.browser["menu"],
                    self.browser["extensions"],
                    list(&self.browser["actions"]).len(),
                    name(&self.browser["caption"]).contains("Cove-"),
                    list(&self.data["live"]).len(),
                    view.local,
                    view.private
                );
            }
        }
        if self.win == 0 || !view.attached || view.failed {
            return;
        }
        if list(&self.data["windows"])
            .iter()
            .any(|w| w["id"] == self.win && w["frame"].is_string())
        {
            return;
        }
        view.status = None;
        let Some((output, from_home)) = view.check.clone() else {
            return;
        };
        if view.inset.is_none() {
            return;
        }
        let step = view.step;
        let url = name(&self.here()["url"]);
        let title = name(&self.here()["title"]);
        let extended = from_home.is_none();
        let target = match (from_home, step) {
            (Some(start), 0) if self.home() => Some((start, 3)),
            (None, 0) | (Some(_), 3) if title == "Cove first check" && url.ends_with("/start") => {
                Some((url.replace("/start", "/next"), 1))
            }
            _ => None,
        };
        if let Some((next, stage)) = target {
            self.desktop.as_mut().unwrap().step = stage;
            cx.spawn(async move |this, cx| {
                for (key, mods) in [("l", 1), (next.as_str(), 32), ("\r", 0)] {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(400))
                        .await;
                    let _ = this.update(cx, |p, cx| p.key(key, mods, cx));
                }
            })
            .detach();
        } else if step == 1
            && title == "Cove next check"
            && url.ends_with("/next")
            && self.count() > 0
        {
            let url = url.to_owned();
            self.desktop.as_mut().unwrap().step = 2;
            if extended {
                self.check_windows(output, url, cx);
                return;
            }
            cx.spawn(async move |_, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(550))
                    .await;
                let _ = std::fs::write(output, "PASS");
                Self::finish_probe(cx);
            })
            .detach();
        }
    }
    fn desktop_layout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let size = window.viewport_size();
        self.frame = [
            0,
            0,
            f32::from(size.width).round() as i32,
            f32::from(size.height).round() as i32,
        ];
        let op = crate::take_menu_action(self.id);
        let live = self.here().clone();
        let native_op = match op {
            1 => "new",
            3 => "close",
            4 => "reload",
            5 => "back",
            6 => "forward",
            _ => "",
        };
        if matches!(op, 9 | 10) {
            let local = self.window_only();
            let tabs: Vec<_> = if local {
                list(&self.browser["tabs"]).iter().collect()
            } else {
                self.live()
                    .iter()
                    .filter(|t| t["win"] == self.win)
                    .collect()
            };
            if let Some(at) = tabs.iter().position(|t| t["active"] == true) {
                let index = (at + if op == 9 { tabs.len() - 1 } else { 1 }) % tabs.len();
                if local {
                    self.toolbar_action = Some(
                        json!({"action":"activate","index":index,"label":tabs[index]["title"]}),
                    );
                } else {
                    self.send(browser("select", tabs[index]));
                }
            }
        }
        if op == 11 {
            self.width = if self.width > 0 { 0 } else { 250 };
        }
        if op == 7 {
            self.notice = "Use Ctrl+F on the page".into();
        }
        if op == 12 {
            window.toggle_fullscreen();
        }
        if !native_op.is_empty() {
            if self.win != 0 {
                self.send(browser(native_op, &live));
            } else if let Some(v) = &self.desktop {
                let _ = v
                    .geometry
                    .try_send(Change::Action(native_op.into(), 0, String::new()));
            }
        }
        if let Some(m) = self.toolbar_action.take()
            && let Some(v) = &self.desktop
        {
            let op = name(&m["action"]);
            let (op, text) = match op {
                "visit" if crate::model::web(name(&m["url"])).is_some() => (
                    if m["new"] == true {
                        "visitNew"
                    } else {
                        "visit"
                    },
                    name(&m["url"]),
                ),
                "site" | "menu" | "extensions" | "activate" | "pinned" | "window" | "private" => {
                    (op, name(&m["label"]))
                }
                _ => ("", ""),
            };
            if !op.is_empty() {
                let _ = v.geometry.try_send(Change::Action(
                    op.into(),
                    num(&m["index"]) as usize,
                    text.to_string(),
                ));
            }
        }
        let connecting = self.desktop.as_ref().is_some_and(|v| {
            !v.pairing.is_empty()
                && name(&self.browser["caption"]).contains(&format!("Cove-{}", v.pairing))
        });
        let active = !self.modal() && !self.home() && !connecting;
        if let Some(view) = &mut self.desktop {
            let scale = window.scale_factor();
            let scaled = |x: i32| (x as f32 * scale).round() as i32;
            let visible = active && view.attached && view.status.is_none();
            let bounds = [
                scaled(self.width),
                scaled(45),
                scaled((self.frame[2] - self.width - 7).max(1)),
                scaled((self.frame[3] - 45 - self.footer).max(1)),
                i32::from(visible),
            ];
            if view.previous != bounds {
                if !visible && view.previous[4] != 0 {
                    window.focus(&view.focus, cx)
                }
                view.previous = bounds;
                let _ = view.geometry.try_send(Change::Layout(bounds));
            }
        }
    }
    fn desktop_input(&self, base: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        let Some(v) = &self.desktop else { return base };
        base.track_focus(&v.focus)
            .on_key_down(cx.listener(|p, ev: &gpui::KeyDownEvent, w, cx| {
                let key = &ev.keystroke;
                let mods = key.modifiers;
                if ev.prefer_character_input
                    && (p.form.is_some() || p.route_focus.is_some())
                    && key
                        .key_char
                        .as_deref()
                        .is_some_and(|s| s.chars().any(|c| !c.is_control()))
                {
                    return;
                }
                let k = match key.key.as_str() {
                    "backspace" => "\u{7f}",
                    "delete" => "\u{f728}",
                    "up" => "\u{f700}",
                    "down" => "\u{f701}",
                    "left" => "\u{f702}",
                    "right" => "\u{f703}",
                    "enter" => "\r",
                    "tab" => "\t",
                    "escape" => "\x1b",
                    "space" => " ",
                    s if mods.control => s,
                    s => key.key_char.as_deref().unwrap_or(s),
                };
                let handled = if k == "f11" {
                    w.toggle_fullscreen();
                    true
                } else if mods.control && k == "n" {
                    let op = if mods.shift { "private" } else { "window" };
                    if p.win == 0 {
                        p.toolbar_action = Some(native(op));
                        cx.notify();
                    } else {
                        p.send(browser(op, p.here()));
                    }
                    true
                } else if mods.control && k == "v" {
                    cx.read_from_clipboard()
                        .and_then(|c| c.text())
                        .is_some_and(|s| p.key(&s, 32, cx))
                } else if mods.control && k == "w" {
                    crate::menu(p.id, 3);
                    cx.notify();
                    true
                } else if mods.control && matches!(k, "r" | "b") {
                    if k == "r" {
                        crate::menu(p.id, 4);
                        cx.notify();
                    } else {
                        crate::menu(p.id, 11);
                        cx.notify();
                    }
                    true
                } else if k.chars().count() == 1 {
                    let alt = if mods.alt
                        || mods.control
                            && matches!(key.key.as_str(), "left" | "right" | "backspace" | "delete")
                    {
                        4
                    } else {
                        0
                    };
                    p.key(
                        k,
                        u32::from(mods.control && alt == 0) | (u32::from(mods.shift) * 2) | alt,
                        cx,
                    )
                } else {
                    false
                };
                if handled {
                    cx.stop_propagation();
                    w.prevent_default();
                }
            }))
    }
}
