//! Link the same workspace data model as the WebKit browser. This process owns
//! the workspace lock. Browser-facing operations go back to the extension.
use crate::model::*;
use crate::workspace::*;
use crate::{import, profile, security, wire};
use serde_json::{Value, json};
use std::{error::Error, fs, time::Instant};

#[rustfmt::skip]
#[path = "../../src/relay.rs"]
mod relay;

struct Desk {
    profile: profile::Profile,
    session: Session,
    pending: Option<import::Import>,
    relay: Option<relay::Relay>,
    events: Vec<Value>,
}

impl Desk {
    fn open(root: std::path::PathBuf) -> Result<Self, Box<dyn Error>> {
        let (profile, session) = profile::Profile::open(root)?;
        Ok(Self {
            profile,
            session,
            pending: None,
            relay: None,
            events: Vec::new(),
        })
    }
    fn js(&mut self, event: &str, payload: impl serde::Serialize) {
        self.events.push(json!({"event":event,"value":payload}));
    }
    fn info(&mut self, msg: impl AsRef<str>) {
        self.js("toast", msg.as_ref())
    }
    fn active(&self) -> Id {
        self.session.active()
    }
    fn render(&mut self) {
        let protected: Vec<_> = self
            .session
            .tabs
            .iter()
            .filter(|t| security::transient(&t.url))
            .map(|t| t.id)
            .collect();
        let value = json!({"s":self.session,"protected":protected,"id":self.active(),"second":0,
            "loading":[],"back":false,"forward":false,"mac":true,"windows":false,
            "addons":{"items":[],"native":[]},"paired":self.relay.is_some()});
        self.js("update", value);
    }
    fn sync(&mut self) {
        if let Err(e) = self.profile.save(&self.session) {
            self.info(format!("Workspace save failed · {e}"))
        }
        self.render();
    }
    fn send_url(
        &mut self,
        url: String,
        space: Id,
        mode: &str,
        id: Id,
    ) -> Result<(), Box<dyn Error>> {
        let profile = self.session.profile_for(space);
        if profile != 0 && mode != "private" {
            if security::transient(&url) {
                return Err("Open authentication links in the originating profile".into());
            }
            let exe = std::env::current_exe()?.with_file_name("cove-lab");
            let mut child = std::process::Command::new(exe)
                .env("COVE_LAB_IDENTITY", profile.to_string())
                .arg(url)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()?;
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            self.info("Opened in the Space’s isolated browser profile");
        } else {
            self.js("launch", json!({"url":url,"mode":mode,"id":id}));
        }
        Ok(())
    }
    fn command(&mut self, v: Value) -> Result<(), Box<dyn Error>> {
        let op = v["op"].as_str().unwrap_or_default();
        let id = v["id"].as_u64().unwrap_or(self.active());
        let text = v["text"].as_str().unwrap_or("");
        let val = v["value"].as_u64().unwrap_or_default();
        let cur = self.session.current;
        let theme = (v["theme"].as_u64().unwrap_or_default() % 6) as usize;
        let name = label(text);
        match op {
            "ready" => {
                self.session.expire(now(), 0);
            }
            "tick" => {
                let old = self.session.tabs.len();
                self.session.expire(now(), 0);
                if let Some(relay) = self.relay.as_mut().filter(|r| r.due()) {
                    let before = relay.status();
                    relay.update(&self.session)?;
                    let next = relay.status();
                    if before != next {
                        self.js("syncStatus", next);
                    }
                }
                if old == self.session.tabs.len() {
                    return Ok(());
                }
            }
            "drag" | "maximize" | "overlay" => return Ok(()),
            "capture" => {
                if self.session.profile_for(cur) != 0 {
                    return Err("Select a Space using the Personal profile first".into());
                }
                let url = web(text).ok_or("Choose a web page")?;
                if security::transient(&url) {
                    return Err("Sign-in links cannot be saved".into());
                }
                let found = self
                    .session
                    .tabs
                    .iter()
                    .find(|t| t.space == cur && t.url == url)
                    .map(|t| t.id);
                let id = found.unwrap_or_else(|| self.session.insert(cur, "", &url, 0, false));
                if let Some(t) = self.session.tab_mut(id) {
                    let title = label(v["title"].as_str().unwrap_or_default());
                    if !title.is_empty() && !security::transient(&title) {
                        t.title = title;
                    }
                }
                self.session.select(id);
                if let Some(live) = v["live"].as_u64() {
                    self.js("linked", json!({"id":id,"live":live}));
                }
            }
            "navigate" => {
                let url = resolve(text, &self.session.engine)?;
                let mode = v["mode"].as_str().unwrap_or("new");
                let (mode, space) = match mode {
                    "private" | "peek" | "little" | "split" | "address" => (mode, cur),
                    _ => {
                        let (target, space) = self.session.route(&url, "Cove", false);
                        (
                            match target {
                                Destination::Peek => "peek",
                                Destination::Little => "little",
                                _ => "new",
                            },
                            space,
                        )
                    }
                };
                if matches!(mode, "private" | "peek" | "little") || security::transient(&url) {
                    return self.send_url(url, space, mode, 0);
                }
                let target = if mode == "address" && self.active() != 0 {
                    let current = self.active();
                    self.session.tab_mut(current).unwrap().url = url.clone();
                    current
                } else {
                    self.session.insert(space, "", &url, 0, false)
                };
                self.session.select(target);
                self.send_url(url, space, mode, target)?;
            }
            "select" | "split" | "reset" => {
                if let Some(tab) = self.session.tab_mut(id) {
                    if op == "reset"
                        && let Some(pin) = &tab.pin
                    {
                        tab.url = pin.clone()
                    }
                    let space = if tab.space == 0 { cur } else { tab.space };
                    let url = tab.url.clone();
                    self.session.select(id);
                    self.send_url(url, space, op, id)?;
                }
            }
            "home" => self.session.select(0),
            "remove" | "close" => {
                if op == "close"
                    && let Some(t) = self.session.tab_mut(id)
                    && let Some(pin) = &t.pin
                {
                    t.url = pin.clone();
                } else {
                    self.session.close(id);
                }
                self.js("closeLink", id);
            }
            "back" | "forward" | "reload" | "find" | "stop" | "zoom" => {
                if op == "zoom"
                    && let Some(t) = self.session.tab_mut(id)
                {
                    t.zoom = val.clamp(30, 300) as u16
                }
                self.js(
                    "tabAction",
                    json!({"id":id,"op":op,"zoom":val.clamp(30,300)}),
                );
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
                    .filter(|t| t.space == cur && t.pin.is_none() && self.active() != t.id)
                    .map(|t| t.id)
                    .collect();
                for id in ids {
                    self.session.close(id);
                    self.js("closeLink", id);
                }
            }
            "restore" => {
                self.session.restore(id);
            }
            "empty" => self.session.archive.clear(),
            "space" => {
                if self.session.space(id).is_some() {
                    self.session.switch(id);
                }
            }
            "addSpace" if !name.is_empty() => {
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

                let ids: Vec<_> = self
                    .session
                    .tabs
                    .iter()
                    .filter(|t| t.space == cur)
                    .map(|t| t.id)
                    .collect();
                for id in ids {
                    self.session.close(id);
                    self.js("closeLink", id);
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
        Ok(())
    }
    pub fn tool(&mut self, op: &str, v: &Value) -> Result<(), Box<dyn Error>> {
        let text = v["text"].as_str().unwrap_or_default();
        let id = v["id"].as_u64().unwrap_or_default();
        let i = id as usize;
        let cur = self.session.current;
        let profile = self.session.profile_for(cur);
        let mut refresh = "traffic";
        match op {
            "updater" | "checkUpdate" | "updatesToggle" => {
                self.js("updateStatus",json!({"version":"Lab","available":false,"enabled":false,"status":"Experimental build · manual updates only"}));
                return Ok(());
            }
            "showHistory" | "clearHistory" | "toggleHistory" | "clearSiteData" => {
                self.js(
                    "system",
                    if op == "clearSiteData" {
                        "privacy"
                    } else {
                        "history"
                    },
                );
                return Ok(());
            }
            "checkRoute" => {
                let url = web(text)
                    .or_else(|| web(&format!("https://{text}")))
                    .ok_or("Enter a URL to test")?;
                let (target, space) =
                    self.session
                        .route(&url, v["source"].as_str().unwrap_or("").trim(), true);
                let room = self.session.space(space).unwrap();
                self.js(
                    "routeResult",
                    format!(
                        "{}  ·  {}  ·  {}",
                        match target {
                            Destination::Space | Destination::Current => "New tab",
                            Destination::Peek => "Peek",
                            Destination::Little => "Little Cove",
                        },
                        room.name,
                        self.session.identity(room.profile).unwrap().name
                    ),
                );
                return Ok(());
            }
            "littleDefault" => self.session.little = !self.session.little,
            "saveRule" => {
                let r: Rule = serde_json::from_value(v["rule"].clone())?;
                let r = r.prepare(&self.session)?;
                if v["edit"] == true {
                    *self
                        .session
                        .rules
                        .get_mut(i)
                        .ok_or("Rule no longer exists")? = r;
                } else if self.session.rules.len() >= 300 {
                    return Err("Limit of 300 rules".into());
                } else {
                    self.session.rules.push(r);
                }
            }
            "ruleUp" | "ruleDown" | "ruleToggle" | "ruleRemove" => {
                let rules = &mut self.session.rules;
                if i >= rules.len() {
                    return Ok(());
                }
                match op {
                    "ruleUp" if i > 0 => rules.swap(i, i - 1),
                    "ruleDown" if i + 1 < rules.len() => rules.swap(i, i + 1),
                    "ruleToggle" => rules[i].enabled = !rules[i].enabled,
                    "ruleRemove" => {
                        rules.remove(i);
                    }
                    _ => return Ok(()),
                }
            }
            "createIdentity" | "changeIdentity" | "renameIdentity" => {
                let name = label(text);
                if op != "changeIdentity"
                    && (name.is_empty()
                        || self
                            .session
                            .profiles
                            .iter()
                            .any(|p| p.name.eq_ignore_ascii_case(&name)))
                {
                    return Err("Choose a unique profile name".into());
                }
                if op == "renameIdentity" {
                    self.session
                        .profiles
                        .iter_mut()
                        .find(|p| p.id == profile)
                        .unwrap()
                        .name = name;
                } else {
                    let new = if op == "createIdentity" {
                        self.session.add_identity(&name)
                    } else {
                        id
                    };
                    self.session.identity(new).ok_or("Unknown profile")?;
                    if new != profile {
                        self.session.reset_shared();
                        for tab in self.session.tabs.iter_mut().filter(|t| t.space == cur) {
                            security::redact_tab(tab);
                        }
                        let room = self
                            .session
                            .spaces
                            .iter_mut()
                            .find(|r| r.id == cur)
                            .unwrap();
                        room.profile = new;
                        room.active = 0;
                    }
                }
                refresh = "profiles";
            }
            "saveBoost" => {
                let host = url::Url::parse(
                    &self
                        .session
                        .tab(self.active())
                        .ok_or("Open a website first")?
                        .url,
                )?
                .host_str()
                .ok_or("No host")?
                .to_string();
                if Some(host.as_str()) != v["host"].as_str()
                    || Some(profile) != v["profile"].as_u64()
                {
                    return Err("The site changed. Reopen Boosts.".into());
                }
                if text.len() > 48000 {
                    return Err("Use less than 48 KB of CSS".into());
                }
                self.session
                    .boosts
                    .retain(|b| b.profile != profile || b.host != host);
                if !text.trim().is_empty() {
                    self.session.boosts.push(Boost {
                        host,
                        profile,
                        enabled: true,
                        css: text.into(),
                    });
                }
                refresh = "boost";
            }
            "toggleBoost" | "deleteBoost" => {
                let b = self
                    .session
                    .boosts
                    .get_mut(i)
                    .filter(|b| b.profile == profile)
                    .ok_or("No such Boost")?;
                if op == "toggleBoost" {
                    b.enabled = !b.enabled;
                } else {
                    self.session.boosts.remove(i);
                }
                refresh = "boost";
            }
            "installAddon" | "nativeAddon" | "toggleAddon" | "removeAddon" => {
                self.js("system", "extensions");
                return Ok(());
            }
            "saveBoard" => {
                let mut b: Board = serde_json::from_value(v["board"].clone())?;
                b.title = label(&b.title);
                security::clean_board(&mut b);
                if !b.valid() {
                    return Err("Check the title, links or canvas size.".into());
                }
                if b.id != id {
                    return Err("Invalid Easel".into());
                }
                if b.id == 0 {
                    b.id = self.session.alloc();
                    self.session.boards.push(b);
                } else {
                    *self
                        .session
                        .boards
                        .iter_mut()
                        .find(|o| o.id == id)
                        .ok_or("Missing Easel")? = b;
                }
                refresh = "boards";
            }
            "removeBoard" => {
                self.session.boards.retain(|b| b.id != id);
                refresh = "boards";
            }
            "exportBoard" => {
                let b = self
                    .session
                    .boards
                    .iter()
                    .find(|b| b.id == id)
                    .ok_or("Save the Easel first")?;
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("Cove Easel.html")
                    .save_file()
                {
                    profile::atomic(&path, b.export().as_bytes())?;
                    self.info("Easel exported");
                }
                return Ok(());
            }
            "pairDevices" => {
                let Some(dir) = rfd::FileDialog::new()
                    .set_title("Choose a dedicated shared folder for Cove")
                    .pick_folder()
                else {
                    return Ok(());
                };
                let supplied = v["key"].as_str().unwrap_or_default();
                let mut relay =
                    relay::Relay::connect(&self.profile.dir, dir, label(text), supplied)?;
                relay.update(&self.session)?;
                let generated = supplied.trim().is_empty().then(|| relay.key());
                self.relay = Some(relay);
                self.render();
                self.js("syncStatus", self.relay.as_ref().unwrap().status());
                if let Some(key) = generated {
                    self.js("showKey", key);
                }
                return Ok(());
            }
            "disconnect" => {
                self.relay = None;
                refresh = "devices";
            }
            "syncNow" | "showKey" | "mergePeer" => {
                let r = self.relay.as_mut().ok_or("Connect a folder first")?;
                if op == "mergePeer" {
                    let n = r.merge(&mut self.session, text)?;
                    self.sync();
                    self.info(format!("Added {n} items"));
                } else if op == "showKey" {
                    let payload = r.key();
                    self.js("showKey", payload);
                } else {
                    r.update(&self.session)?;
                    let payload = r.status();
                    self.js("syncStatus", payload);
                }
                return Ok(());
            }
            _ => return Ok(()),
        }
        if refresh == "boost" {
            self.js("styles", json!(self.session.boosts));
        }
        self.sync();
        self.js("toolRefresh", refresh);
        Ok(())
    }
}

pub fn serve(root: std::path::PathBuf) -> Result<(), Box<dyn Error>> {
    let mut desk = Desk::open(root)?;
    let mut input = std::io::stdin().lock();
    let mut out = std::io::stdout().lock();
    while let Ok(value) = wire::read(&mut input) {
        if let Err(err) = desk.command(value) {
            desk.info(err.to_string());
        }
        for event in desk.events.drain(..) {
            if let Err(err) = wire::workspace(&mut out, &event) {
                wire::send(
                    &mut out,
                    &json!({"event":"toast","value":format!("Workspace message failed · {err}")}),
                )?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saves_only_regular_links_and_restores_closed_tabs() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("desk");
        let mut desk = Desk::open(root.clone()).unwrap();
        desk.command(json!({"op":"addSpace","text":"Test","theme":2}))
            .unwrap();
        desk.command(json!({"op":"capture","text":"https://example.org/page","title":"Test page"}))
            .unwrap();
        let id = desk.active();
        let count = desk.session.tabs.len();
        desk.command(json!({"op":"capture","text":"https://example.org/page"}))
            .unwrap();
        assert_eq!(count, desk.session.tabs.len());
        assert!(
            desk.command(
                json!({"op":"capture","text":"https://example.org/?code=example&state=state"})
            )
            .is_err()
        );
        assert!(
            desk.command(json!({"op":"capture","text":"file:///etc/hosts"}))
                .is_err()
        );
        desk.command(json!({"op":"close","id":id})).unwrap();
        assert!(desk.session.tab(id).is_none());
        drop(desk);
        let mut desk = Desk::open(root).unwrap();
        desk.command(json!({"op":"restore","id":id})).unwrap();
        assert_eq!(desk.session.tabs.len(), count);
        assert!(desk.session.validate());
    }
    #[test]
    fn preview_and_private_requests_keep_the_workspace_clean() {
        let dir = tempfile::tempdir().unwrap();
        let mut desk = Desk::open(dir.path().join("desk")).unwrap();
        let count = desk.session.tabs.len();
        for mode in ["private", "peek", "little"] {
            desk.command(json!({"op":"navigate","mode":mode,"text":"https://example.org/"}))
                .unwrap();
            assert_eq!(desk.events.pop().unwrap()["value"]["mode"], mode);
            assert_eq!(count, desk.session.tabs.len());
        }
    }
}
