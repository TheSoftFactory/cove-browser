// GPUI owns this window. A single process-bound browser child covers just
// the document rectangle. Hide it when a native dialog or Start Page is up.
use crate::desktop_host::{Event, View};
impl Panel {
    pub(crate) fn desktop(
        window: &mut Window,
        cx: &mut Context<Self>,
        geometry: async_channel::Sender<[i32; 5]>,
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
                geometry,
                previous: [0; 5],
                attached: false,
                status: Some("Checking Chromium…".into()),
                failed: false,
                check,
                step: 0,
            }),
            key_window: true,
            frame: [0, 0, 1180, 780],
            id: 1,
            width: 250,
            footer: 38,
            data: crate::SNAPSHOT.with_borrow(Clone::clone),
            page: "tabs".into(),
            ..Default::default()
        }
    }
    fn launch_status(&self) -> Option<String> {
        self.desktop.as_ref()?.status.clone()
    }
    pub(crate) fn desktop_event(
        &mut self,
        event: Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(v) = &mut self.desktop else { return };
        match event {
            Event::Closed => window.remove_window(),
            Event::Loading(s) => {
                v.status = Some(s);
            }
            Event::Error(s) => {
                if v.check.is_some() {
                    eprintln!("{s}")
                }
                if let Some((f, _)) = &v.check {
                    let _ = std::fs::write(f, &s);
                }
                v.status = Some(s);
                v.failed = true;
            }
            Event::Attached => {
                v.attached = true;
                v.status = Some("Connecting the workspace…".into());
                self.desktop_snapshot(cx);
            }
            _ => {}
        }
        cx.notify();
    }
    pub(crate) fn desktop_timeout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.win == 0 {
            self.desktop_event(
                Event::Error(
                    "The Chromium workspace did not connect. Close Cove Lab and try again.".into(),
                ),
                window,
                cx,
            );
        }
    }
    pub(super) fn desktop_snapshot(&mut self, cx: &mut Context<Self>) {
        let Some(view) = &mut self.desktop else {
            return;
        };
        if self.win == 0 || !view.attached || view.failed {
            return;
        }
        view.status = None;
        let Some((output, from_home)) = view.check.clone() else {
            return;
        };
        let step = view.step;
        let url = name(&self.here()["url"]);
        let title = name(&self.here()["title"]);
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
            self.desktop.as_mut().unwrap().step = 2;
            cx.spawn(async move |_, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(550))
                    .await;
                let _ = std::fs::write(output, "PASS");
                cx.update(|app| app.quit());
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
        match op {
            1 | 3 | 4 | 5 | 6 => self.send(browser(
                match op {
                    1 => "new",
                    3 => "close",
                    4 => "reload",
                    5 => "back",
                    _ => "forward",
                },
                &live,
            )),
            11 => self.width = if self.width > 0 { 0 } else { 250 },
            7 => self.notice = "Use Ctrl+F on the page".into(),
            _ => {}
        }
        if let Some(action) = self.toolbar_action.take() {
            self.send(browser(
                match name(&action["action"]) {
                    "extensions" => "extensions",
                    "site" => "privacy",
                    _ => "settings",
                },
                &live,
            ));
        }
        let active = self.win != 0 && !self.modal() && !self.home();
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
                let _ = view.geometry.try_send(bounds);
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
                let handled = if mods.control && k == "v" {
                    cx.read_from_clipboard()
                        .and_then(|c| c.text())
                        .is_some_and(|s| p.key(&s, 32, cx))
                } else if mods.control && k == "w" && p.win != 0 {
                    p.send(browser("close", p.here()));
                    true
                } else if mods.control && matches!(k, "r" | "b") {
                    if k == "r" {
                        p.send(browser("reload", p.here()))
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
