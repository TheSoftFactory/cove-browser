//! A persistent workspace id follows a Chromium tab through navigation, pin
//! changes, moves and discards. Chrome ids themselves are never stored on disk.
use super::*;
#[cfg(not(target_os = "macos"))]
use interprocess::{TryClone, local_socket::Stream as PanelStream};
#[cfg(target_os = "macos")]
use std::os::unix::net::UnixStream as PanelStream;
use std::{io, sync::mpsc};

fn number(v: &Value) -> Id {
    v.as_u64().unwrap_or_default()
}
impl Desk {
    pub(super) fn save_page(
        &mut self,
        space: Id,
        text: &str,
        title: &str,
    ) -> Result<Id, Box<dyn Error>> {
        let url = web(text).ok_or("Choose a web page")?;
        if security::transient(&url) {
            return Err("Sign-in links cannot be saved".into());
        }
        let existing = self
            .session
            .tabs
            .iter()
            .find(|t| t.space == space && t.url == url)
            .map(|t| t.id);
        let id = existing.unwrap_or_else(|| self.session.insert(space, "", &url, 0, false));
        if let Some(t) = self.session.tab_mut(id)
            && !security::transient(title)
            && !title.is_empty()
        {
            t.title = label(title)
        }
        self.session.select(id);
        Ok(id)
    }
    pub(super) fn reflect_pin(&mut self, id: Id) {
        if let Some(t) = self.session.tab(id)
            && let Some(live) = self.live_for(id)
        {
            self.js(
                "browser",
                json!({"op":"pin","live":live,"pinned":t.pin.is_some()}),
            );
        }
    }
    fn live_for(&self, local: Id) -> Option<Id> {
        self.links
            .iter()
            .find_map(|(&live, &id)| (id == local).then_some(live))
    }
    fn reconcile(&mut self, mut tabs: Vec<Value>, windows: Vec<Value>, closed: &[Value]) {
        let ids: HashSet<_> = tabs.iter().map(|t| number(&t["id"])).collect();
        let mut changed = false;
        for key in closed {
            if let Some(local) = self.links.remove(&number(key))
                && let Some(tab) = self.session.tab_mut(local)
            {
                if let Some(pin) = &tab.pin {
                    tab.url = pin.clone()
                } else {
                    self.session.close(local)
                }
                changed = true;
            }
        }
        self.links
            .retain(|key, id| ids.contains(key) && self.session.tab(*id).is_some());
        let mut bound: HashSet<Id> = self.links.values().copied().collect();
        let focused = windows
            .iter()
            .find(|w| w["focused"] == true)
            .map(|w| number(&w["id"]));
        let previous_pins: HashMap<Id, bool> = self
            .live
            .iter()
            .map(|t| (number(&t["id"]), t["pinned"] == true))
            .collect();
        let mut activate = None;
        let cur = self.session.current;
        let fallback = if self.session.profile_for(cur) == 0 {
            Some(cur)
        } else {
            self.session
                .spaces
                .iter()
                .find(|s| s.profile == 0)
                .map(|s| s.id)
        };
        for live in &mut tabs {
            let key = number(&live["id"]);
            let hint = number(&live["hint"]);
            let pin = live["pinned"] == true;
            let url = live["url"].as_str().and_then(web);
            let title = label(live["title"].as_str().unwrap_or_default());
            let sensitive =
                url.as_ref().is_some_and(|s| security::transient(s)) || security::transient(&title);
            if sensitive {
                // Keep an accurate origin in the desktop address bar while
                // excluding all callback paths and parameters from UI and storage.
                #[cfg(not(target_os = "macos"))]
                if let Some(origin) = live["url"]
                    .as_str()
                    .and_then(|s| url::Url::parse(s).ok())
                    .filter(|u| matches!(u.scheme(), "https" | "http") && u.has_host())
                {
                    live["origin"] = json!(origin.origin().ascii_serialization());
                }
                live["url"] = Value::Null;
                live["title"] = json!("Sign-in page");
                live["sleep"] = json!(false);
            }
            let mut local = self.links.get(&key).copied();
            if local.is_none()
                && let Some(url) = url.as_ref().filter(|_| !sensitive)
                && let Some(space) = fallback
            {
                let existing = self.session.tabs.iter().find(|t| {
                    !bound.contains(&t.id)
                        && self.session.profile_for(t.space) == 0
                        && (if hint != 0 {
                            t.id == hint
                        } else {
                            t.url == *url && t.visible_in(space)
                        })
                });
                let matched = existing.map(|t| t.id);
                let id = matched.unwrap_or_else(|| self.session.insert(space, "", url, 0, pin));
                if id == 0 {
                    continue;
                }
                self.links.insert(key, id);
                bound.insert(id);
                local = Some(id);
                changed = true;
                if matched.is_some() && self.session.tab(id).is_some_and(|t| t.pin.is_some() != pin)
                {
                    self.reflect_pin(id);
                    live["pinned"] = json!(!pin);
                }
            }
            let Some(id) = local else { continue };
            let Some(t) = self.session.tab_mut(id) else {
                continue;
            };
            if !sensitive
                && let Some(url) = url
                && live["discarded"] != true
            {
                if t.url != url {
                    t.url = url;
                    t.touched = now();
                    changed = true;
                }
                if !title.is_empty() && t.title != title {
                    t.title = title;
                    changed = true
                }
                // A snapshot can already be in flight when a drag requests a
                // pin. Only a browser-side change can override the new folder.
                let pin_changed = previous_pins
                    .get(&key)
                    .is_none_or(|previous| *previous != pin);
                if pin_changed && t.pin.is_some() != (live["pinned"] == true) {
                    let target = if t.space == 0 {
                        fallback.unwrap_or(cur)
                    } else {
                        t.space
                    };
                    self.session.place(id, target, 0, pin, 0);
                    changed = true;
                }
            }
            live["local"] = json!(id);
            if live["active"] == true && focused == Some(number(&live["win"])) {
                activate = Some(id)
            }
        }
        if let Some(id) = activate
            && self.session.active() != id
            && !self.live.iter().any(|t| {
                t["active"] == true && t["local"] == id && focused == Some(number(&t["win"]))
            })
        {
            self.session.select(id);
            changed = true;
        }
        self.windows = windows;
        self.live = tabs;
        if changed { self.sync() } else { self.render() }
    }
    fn deliver(&mut self, panel: &mut PanelStream, out: &mut impl io::Write) -> io::Result<()> {
        for mut event in std::mem::take(&mut self.events) {
            let m = &event["value"];
            let command = match event["event"].as_str().unwrap_or_default() {
                "launch" => {
                    let id = number(&m["id"]);
                    let tab = self.session.tab(id);
                    let mut cmd = m.clone();
                    cmd["op"] = json!("launch");
                    cmd["win"] = json!(self.selected_window);
                    let editing = self
                        .live
                        .iter()
                        .find(|t| t["win"] == self.selected_window && t["active"] == true);
                    cmd["live"] = json!(self.live_for(id).or_else(|| if m["mode"] == "address" {
                        editing.map(|t| number(&t["id"]))
                    } else {
                        None
                    }));
                    cmd["pinned"] = json!(tab.is_some_and(|t| t.pin.is_some()));
                    cmd["zoom"] = json!(tab.map_or(100, |t| t.zoom));
                    cmd
                }
                "closeLink" => {
                    let Some(live) = self.live_for(number(m)) else {
                        continue;
                    };
                    self.links.remove(&live);
                    json!({"op":"close","live":live})
                }
                "tabAction" => {
                    json!({"op":m["op"],"live":self.live_for(number(&m["id"])),"zoom":m["zoom"]})
                }
                "system" => json!({"op":m,"win":self.selected_window}),
                "browser" | "clock" | "styles" => {
                    wire::send(out, &event)?;
                    continue;
                }
                _ => {
                    event["win"] = json!(self.selected_window);
                    wire::workspace(panel, &event)?;
                    continue;
                }
            };
            wire::send(out, &json!({"event":"browser","value":command}))?;
        }
        Ok(())
    }
}

pub fn serve(root: std::path::PathBuf, mut panel: PanelStream) -> Result<(), Box<dyn Error>> {
    let mut desk = Desk::open(root)?;
    let mut out = io::stdout().lock();
    let (tx, rx) = mpsc::sync_channel(24);
    let engine = tx.clone();
    std::thread::spawn(move || {
        let mut input = io::stdin().lock();
        while let Ok(m) = wire::read(&mut input) {
            if engine.send(Some((false, m))).is_err() {
                return;
            }
        }
        let _ = engine.send(None);
    });
    let mut socket = panel.try_clone()?;
    std::thread::spawn(move || {
        while let Ok(m) = wire::read(&mut socket) {
            if tx.send(Some((true, m))).is_err() {
                return;
            }
        }
        let _ = tx.send(None);
    });
    let mut batch = Vec::new();
    if let Some(u) = desk.updater.as_mut() {
        u.poll(false);
    }
    desk.command(json!({"op":"ready"}))?;
    desk.deliver(&mut panel, &mut out)?;
    let mut next = Instant::now();
    loop {
        let item = if let Some(u) = desk.updater.as_mut() {
            if Instant::now() >= next {
                let changed = u.poll(false);
                next = Instant::now() + u.delay();
                if changed {
                    desk.render();
                    desk.deliver(&mut panel, &mut out)?;
                }
            }
            match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
                Ok(m) => m,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => break,
            }
        } else {
            rx.recv().ok().flatten()
        };
        let Some((native, mut m)) = item else { break };
        let op = m["op"].as_str().unwrap_or_default().to_owned();
        #[cfg(not(target_os = "macos"))]
        if native && op == "closeWindow" {
            if desk
                .windows
                .iter()
                .any(|w| w["type"] == "normal" && w["id"] == m["win"])
            {
                wire::send(
                    &mut out,
                    &json!({"event":"browser","value":{"op":"closeWindow","win":m["win"]}}),
                )?;
            }
            continue;
        }
        #[cfg(not(target_os = "macos"))]
        if native && op == "frameBound" {
            if desk.windows.iter().any(|w| {
                w["type"] == "normal"
                    && w["id"] == m["win"]
                    && w["frame"].is_string()
                    && w["frame"] == m["key"]
            }) {
                wire::send(
                    &mut out,
                    &json!({"event":"browser","value":{
                        "op":"frameBound","win":m["win"],"key":m["key"]
                    }}),
                )?;
            }
            continue;
        }
        if native && matches!(op.as_str(), "updatesToggle" | "checkUpdate") {
            next = Instant::now();
        }
        desk.selected_window = number(&m["win"]);
        if !native {
            match op.as_str() {
                "snapshot" | "end" => {
                    let tabs = if op == "end" {
                        std::mem::take(&mut batch)
                    } else {
                        m["tabs"].take().as_array().cloned().unwrap_or_default()
                    };
                    desk.reconcile(
                        tabs,
                        m["windows"].as_array().cloned().unwrap_or_default(),
                        m["closed"].as_array().map(Vec::as_slice).unwrap_or(&[]),
                    );
                }
                "begin" => batch.clear(),
                "batch" => {
                    if let Some(t) = m["tabs"].as_array()
                        && batch.len() + t.len() <= 20000
                    {
                        batch.extend_from_slice(t)
                    }
                }
                "tick" => {
                    if let Err(e) = desk.command(m) {
                        desk.info(e.to_string())
                    }
                }
                "pageLink" => {
                    // The worker can supply a web address, never a free-form
                    // native command, destination profile or selection.
                    if desk.live.iter().any(|t| {
                        t["active"] == true
                            && t["win"] == desk.selected_window
                            && t["id"] == m["live"]
                    }) && let Some(url) = m["url"].as_str().and_then(web)
                        && let Err(e) = desk.command(json!({"op":"pageLink","text":url}))
                    {
                        desk.info(e.to_string());
                    }
                }
                "shortcut" => desk.js("page", m["page"].clone()),
                "failed" => desk.info("Chromium could not complete that action."),
                _ => continue,
            }
        } else if let Err(err) = desk.command(m) {
            desk.info(err.to_string());
        }
        desk.deliver(&mut panel, &mut out)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tab(id: Id, win: Id, url: &str) -> Value {
        json!({"id":id,"active":true,"win":win,"url":url,"title":"Page","pinned":false})
    }
    fn windows() -> Vec<Value> {
        vec![
            json!({"id":1,"focused":true}),
            json!({"id":2,"focused":false}),
        ]
    }
    #[test]
    fn distinct_live_tabs_follow_navigation_window_moves_and_pin_changes() {
        let dir = tempfile::tempdir().unwrap();
        let mut desk = Desk::open(dir.path().join("desk")).unwrap();
        let size = desk.session.tabs.len();
        let url = "https://example.org/same";
        let one = tab(111, 1, url);
        let two = tab(222, 2, url);
        desk.reconcile(vec![one.clone(), two.clone()], windows(), &[]);
        let a = desk.links[&111];
        let b = desk.links[&222];
        assert_ne!(a, b);
        assert_eq!(size + 2, desk.session.tabs.len());
        let mut moved = tab(111, 2, "https://example.org/next");
        moved["pinned"] = json!(true);
        moved["title"] = json!("Changed");
        desk.reconcile(vec![moved.clone(), two], windows(), &[]);
        assert_eq!(desk.links[&111], a);
        let after = desk.session.tab(a).unwrap();
        assert_eq!(after.title, "Changed");
        assert_eq!(after.pin.as_deref(), Some("https://example.org/next"));
        desk.reconcile(vec![moved], windows(), &[json!(222)]);
        assert!(desk.session.tab(b).is_none());
        assert_eq!(desk.session.archive.last().unwrap().id, b);
        desk.reconcile(vec![], windows(), &[json!(111)]);
        assert!(desk.session.tab(a).unwrap().pin.is_some());
        assert!(desk.session.validate());
    }
    #[test]
    fn pending_pin_snapshot_keeps_the_drop_destination() {
        let dir = tempfile::tempdir().unwrap();
        let mut desk = Desk::open(dir.path().join("desk")).unwrap();
        let mut page = tab(20, 1, "https://example.org/tab");
        desk.reconcile(vec![page.clone()], windows(), &[]);
        let local = desk.links[&20];
        let space = desk.session.current;
        let folder = desk.session.space(space).unwrap().folders[0].id;
        desk.command(json!({"op":"place","id":local,"space":space,"value":folder,"pin":true}))
            .unwrap();
        desk.reconcile(vec![page.clone()], windows(), &[]);
        page["pinned"] = json!(true);
        desk.reconcile(vec![page], windows(), &[]);
        assert_eq!(desk.session.tab(local).unwrap().folder, folder);
    }
    #[test]
    fn editing_the_address_only_updates_the_originating_window() {
        let dir = tempfile::tempdir().unwrap();
        let mut desk = Desk::open(dir.path().join("desk")).unwrap();
        desk.reconcile(
            vec![
                tab(101, 1, "https://one.example/"),
                tab(102, 2, "https://two.example/"),
            ],
            windows(),
            &[],
        );
        desk.selected_window = 2;
        desk.command(json!({"op":"navigate","mode":"address","text":"https://changed.example/"}))
            .unwrap();
        assert_eq!(
            desk.session.tab(desk.links[&101]).unwrap().url,
            "https://one.example/"
        );
        assert_eq!(
            desk.session.tab(desk.links[&102]).unwrap().url,
            "https://changed.example/"
        );
    }
    #[test]
    fn transient_navigation_preserves_the_previous_safe_address() {
        let dir = tempfile::tempdir().unwrap();
        let mut desk = Desk::open(dir.path().join("desk")).unwrap();
        let start = "https://example.org/begin";
        desk.reconcile(vec![tab(101, 1, start)], windows(), &[]);
        let callback = "https://example.org/callback?code=temporary&state=marker";
        desk.reconcile(
            vec![tab(101, 1, callback), tab(102, 2, callback)],
            windows(),
            &[],
        );
        #[cfg(not(target_os = "macos"))]
        {
            assert_eq!(desk.live[0]["origin"], "https://example.org");
            assert!(
                !serde_json::to_string(&desk.live)
                    .unwrap()
                    .contains("temporary")
            );
        }
        assert_eq!(desk.session.tab(desk.links[&101]).unwrap().url, start);
        assert!(!desk.links.contains_key(&102));
        assert!(
            !serde_json::to_string(&desk.session)
                .unwrap()
                .contains("temporary")
        );
    }
}
