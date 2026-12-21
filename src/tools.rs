use super::*;

impl Browser {
    pub fn poll_tools(&mut self) {
        self.updater.check(&self.proxy, false);
        self.incoming.extend(Incoming::drain(&self.profile.dir));
        if !self.overlay {
            for msg in std::mem::take(&mut self.incoming) {
                self.route(&msg.url, &msg.source, true);
            }
        }
        for p in self.previews.values_mut() {
            p.refresh();
        }
        if let Some(relay) = self.relay.as_mut().filter(|r| r.due()) {
            let before = relay.status();
            if let Err(err) = relay.update(&self.session) {
                self.info(format!("Sync paused · {err}"));
            } else if before != relay.status() {
                let payload = relay.status();
                self.js("syncStatus", payload);
            }
        }
    }
    pub fn tool(&mut self, op: &str, v: &Value) -> Result<(), Box<dyn Error>> {
        let text = v["text"].as_str().unwrap_or_default();
        let id = v["id"].as_u64().unwrap_or_default();
        let i = id as usize;
        let cur = self.session.current;
        let profile = self.session.profile_for(cur);
        let mut refresh = "traffic";
        match op {
            "updater" | "updatesToggle" | "checkUpdate" => {
                if op == "updatesToggle" {
                    self.updater.set(v["enabled"] == true)?;
                }
                if op == "checkUpdate" || op == "updatesToggle" {
                    self.updater.check(&self.proxy, true);
                }
                self.js("updateStatus", self.updater.state());
                return Ok(());
            }
            "toggleHistory" | "clearHistory" | "clearSiteData" | "showHistory" => {
                return self.log_action(op, profile)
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
                        self.second = 0;
                        self.right = false;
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
                self.addons.change(&self.profile.dir, profile, op, i)?;
                refresh = "extensions";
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
                if dir
                    .canonicalize()?
                    .starts_with(self.profile.dir.canonicalize()?)
                {
                    return Err("Choose a folder outside the Cove profile".into());
                }
                let mut relay = relay::Relay::connect(
                    &self.profile.dir,
                    dir,
                    label(text),
                    v["key"].as_str().unwrap_or_default(),
                )?;
                relay.update(&self.session)?;
                let key = relay.key();
                self.relay = Some(relay);
                self.render();
                self.js("syncStatus", self.relay.as_ref().unwrap().status());
                self.js("showKey", key);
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
        if matches!(refresh, "boost" | "extensions") {
            for id in self.pages.keys().chain(self.previews.keys()) {
                self.decorate(*id, false);
            }
        }
        self.sync();
        self.js("toolRefresh", refresh);
        Ok(())
    }
}
