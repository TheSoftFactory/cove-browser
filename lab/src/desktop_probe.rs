// Only active in the disposable loopback test created by desktop/smoke.py.
// Exercise the same GPUI actions and command transport used by real clicks.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Stage {
    ExtensionPanel,
    Pin,
    Callback,
    Second,
    Enter,
    Leave,
    Private,
    PrivateEnter,
    PrivateLeave,
    PrivateExtensions,
    Edit,
    Navigate,
    OpenPopup,
    Popup,
    Complete,
}
struct DesktopCheck {
    primary: (u32, u64),
    second: u64,
    first_ok: bool,
    url: String,
    stage: Stage,
    summary: String,
    paint: std::path::PathBuf,
    settle: u8,
}
impl DesktopCheck {
    fn sample(&mut self, case: &str, w: &Window, bounds: [i32; 5]) -> bool {
        if self.settle < 5 {
            self.settle += 1;
            if let Ok(handle) = crate::desktop_host::handle(w) {
                let [x, y, width, height, _] = bounds;
                let _ = crate::profile::atomic(
                    &self.paint,
                    format!("{case} {handle} {x} {y} {width} {height}").as_bytes(),
                );
            }
            false
        } else {
            self.settle = 0;
            let _ = std::fs::remove_file(&self.paint);
            true
        }
    }
    fn inspect(&mut self, p: &mut Panel, w: &mut Window, cx: &mut Context<Panel>) {
        let Some(v) = &p.desktop else { return };
        let rows = list(&p.browser["tabs"]);
        let actions = list(&p.browser["actions"]);
        let private = v.private && p.win == 0 && v.bound == 0;
        let ready =
            v.attached && v.inset.is_some() && !v.failed && v.status.is_none() && p.width > 0;
        // A real user activates the target window before typing. Do the
        // same for this isolated test rather than directing keys to a
        // background browser surface.
        if !w.is_window_active()
            && (private
                && matches!(
                    self.stage,
                    Stage::Private
                        | Stage::PrivateEnter
                        | Stage::PrivateLeave
                        | Stage::PrivateExtensions
                        | Stage::Edit
                )
                || v.local && !private && self.stage == Stage::Popup
                || (p.id, p.win) == self.primary && self.stage == Stage::ExtensionPanel)
        {
            w.activate_window();
        }
        let full = w.is_fullscreen();
        let address = !p.address().0.is_empty();
        let caption = name(&p.browser["caption"]);
        let test_page = caption.contains("Cove private check");
        let marker = caption.contains("Cove-");
        let action = actions
            .iter()
            .enumerate()
            .find(|(_, l)| name(l).starts_with("Cove"));
        let icon =
            action.is_some_and(|(_, t)| p.icons.contains_key(&crate::extensions::label(name(t))));
        self.summary.push_str(&format!(
            " | {} ready {ready} bound {} private {private} full {full} rows {} ext {} pins {} icon {icon} address {address} test {test_page} failed {}",
            p.id,p.win!=0,rows.len(),p.browser["extensions"],actions.len(),v.failed));
        self.summary.push_str(&format!(
            " [{} {:?} local={} status={} visible={}]",
            name(&p.browser["signal"]),
            v.inset,
            v.local,
            v.status.is_some(),
            v.previous[4]
        ));
        if !ready || marker {
            return;
        }
        if (p.id, p.win) == self.primary {
            self.first_ok =
                name(&p.here()["url"]) == self.url && address && !p.modal() && v.previous[4] == 1;
            match self.stage {
                Stage::ExtensionPanel if self.first_ok => {
                    if !self.sample("regular", w, v.previous) {
                        return;
                    }
                    p.act(page("extensions"), cx);
                    self.stage = Stage::Pin;
                }
                Stage::Pin
                    if p.page == "extensions"
                        && p.modal()
                        && icon
                        && p.browser["extensions"] == true =>
                {
                    if let Some((i, title)) = action {
                        p.act(pinned_action(i, title), cx);
                        self.stage = Stage::Callback;
                    }
                }
                Stage::OpenPopup if self.first_ok => {
                    p.send(json!({"op":"navigate","mode":"little","text":self.url.replace("/next","/popup")}));
                    self.stage = Stage::Popup;
                }
                Stage::Callback if p.page == "tools" => {
                    p.act(page("tabs"), cx);
                    p.send(browser("window", p.here()));
                    self.stage = Stage::Second;
                }
                _ => {}
            }
            return;
        }
        match self.stage {
            Stage::Second if p.win != 0 && p.win != self.primary.1 && p.home() && icon => {
                self.second = p.win;
                w.toggle_fullscreen();
                self.stage = Stage::Enter;
            }
            Stage::Enter if p.win == self.second && full => {
                w.toggle_fullscreen();
                self.stage = Stage::Leave;
            }
            Stage::Leave if p.win == self.second && !full => {
                p.send(json!({"op":"navigate","mode":"private","text":self.url.replace("/next","/private")}));
                self.stage = Stage::Private;
            }
            Stage::Private
                if private && test_page && !rows.is_empty() && address && v.previous[4] == 1 =>
            {
                if !self.sample("private", w, v.previous) {
                    return;
                }
                w.toggle_fullscreen();
                self.stage = Stage::PrivateEnter;
            }
            Stage::PrivateEnter if private && test_page && full && !rows.is_empty() && address => {
                if !self.sample("fullscreen", w, v.previous) {
                    return;
                }
                w.toggle_fullscreen();
                self.stage = Stage::PrivateLeave;
            }
            Stage::PrivateLeave if private && !full => {
                p.act(page("extensions"), cx);
                self.stage = Stage::PrivateExtensions;
            }
            Stage::PrivateExtensions
                if private && p.modal() && p.page == "extensions" && action.is_none() =>
            {
                p.act(page("tabs"), cx);
                p.act(nav("address", ""), cx);
                self.stage = Stage::Edit;
            }
            Stage::Edit
                if private && p.form.is_some() && (!cfg!(windows) || w.is_window_active()) =>
            {
                p.key(&self.url.replace("/next", "/isolated"), 32, cx);
                p.key("\r", 0, cx);
                self.stage = Stage::Navigate;
            }
            Stage::Navigate
                if private
                    && caption.contains("Cove isolated check")
                    && address
                    && !rows.is_empty()
                    && v.previous[4] == 1
                    && !p.modal() =>
            {
                if !self.sample("restored", w, v.previous) {
                    return;
                }
                self.stage = Stage::OpenPopup;
            }
            Stage::Popup
                if !private
                    && v.local
                    && p.win == 0
                    && address
                    && caption.contains("Cove popup check")
                    && v.previous[4] == 1 =>
            {
                if !self.sample("popup", w, v.previous) {
                    return;
                }
                self.stage = Stage::Complete;
            }
            _ => {}
        }
    }
}
impl Panel {
    fn finish_probe(cx: &mut gpui::AsyncApp) {
        let items = crate::WINDOWS.with_borrow(|m| m.values().copied().collect::<Vec<_>>());
        for h in items {
            let _ = h.update(cx, |p, _, _| p.request_window_close());
        }
    }
    fn check_windows(&self, output: std::path::PathBuf, url: String, cx: &mut Context<Self>) {
        use std::{fs, io::Write, time::Duration};
        let mut probe = DesktopCheck {
            primary: (self.id, self.win),
            second: 0,
            stage: Stage::ExtensionPanel,
            first_ok: false,
            settle: 0,
            paint: output.with_extension("paint"),
            url,
            summary: String::new(),
        };
        cx.spawn(async move |_, cx| {
            let mut last = String::new();
            for _ in 0..140 {
                cx.background_executor()
                    .timer(Duration::from_millis(350))
                    .await;
                let mut windows = crate::WINDOWS
                    .with_borrow(|m| m.iter().map(|(id, w)| (*id, *w)).collect::<Vec<_>>());
                windows.sort_by_key(|pair| pair.0);
                probe.first_ok = false;
                probe.summary.clear();
                for (_, window) in windows {
                    let _ = window.update(cx, |p, w, cx| probe.inspect(p, w, cx));
                }
                let record = format!("Probe {:?}{}", probe.stage, probe.summary);
                if last != record {
                    if let Ok(mut f) = fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(output.with_extension("trace"))
                    {
                        let _ = writeln!(f, "{record}");
                    }
                    last = record;
                }
                if probe.stage == Stage::Complete && probe.first_ok {
                    let _ = fs::write(&output, "PASS");
                    Self::finish_probe(cx);
                    return;
                }
            }
            let _ = fs::write(
                output,
                format!("Window check timed out at stage {:?}", probe.stage),
            );
        })
        .detach();
    }
}
