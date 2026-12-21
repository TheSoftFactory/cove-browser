use super::*;
use std::path::Path;
use tao::event_loop::EventLoopWindowTarget;

#[derive(serde::Deserialize, serde::Serialize)]
pub struct Incoming {
    pub url: String,
    pub source: String,
}
impl Incoming {
    pub fn args() -> Vec<Self> {
        let mut source = String::new();
        let mut links = vec![];
        for arg in std::env::args_os()
            .skip(1)
            .filter_map(|s| s.into_string().ok())
        {
            if let Some(from) = arg.strip_prefix("--from=") {
                source = label(from);
            } else if let Some(url) = web(&arg) {
                links.push(Self {
                    url,
                    source: source.clone(),
                });
            }
        }
        links
    }
    pub fn post(&self, dir: &Path) -> std::io::Result<()> {
        let path = dir.join("incoming");
        if security::transient(&self.url) || security::transient(&self.source) {
            return Err(std::io::Error::other(
                "Open this sign-in link in the running browser to avoid writing it to disk.",
            ));
        }
        profile::private_dir(&path)?;
        profile::atomic(
            &path.join(format!("{}.json", hex::encode(random::<16>()))),
            &serde_json::to_vec(self)?,
        )
    }
    pub fn drain(dir: &Path) -> Vec<Self> {
        let mut items = vec![];
        let pending = dir.join("incoming");
        if !pending.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            return items;
        }
        if let Ok(list) = fs::read_dir(&pending) {
            for item in list.flatten().take(128) {
                let path = item.path();
                if !item.file_type().is_ok_and(|t| t.is_file())
                    || !path
                        .file_stem()
                        .and_then(|v| v.to_str())
                        .is_some_and(|n| n.len() == 32 && n.bytes().all(|b| b.is_ascii_hexdigit()))
                    || path.extension().is_none_or(|v| v != "json")
                {
                    continue;
                }
                if item.metadata().is_ok_and(|m| m.len() < 40000) {
                    if let Ok(bytes) = profile::read_limited(&path, 40000) {
                        if let Ok(msg) = serde_json::from_slice::<Self>(&bytes) {
                            if let Some(url) = web(&msg.url).filter(|url| {
                                !security::transient(url) && !security::transient(&msg.source)
                            }) {
                                items.push(Self {
                                    url,
                                    source: label(&msg.source),
                                });
                            }
                        }
                    }
                }
                let _ = fs::remove_file(path);
            }
        }
        items
    }
}
pub fn context<'a>(
    map: &'a mut HashMap<Id, WebContext>,
    profile: &Profile,
    store: [u8; 16],
    id: Id,
) -> std::io::Result<&'a mut WebContext> {
    use std::collections::hash_map::Entry;
    Ok(match map.entry(id) {
        Entry::Occupied(e) => e.into_mut(),
        Entry::Vacant(e) => {
            let sites = crate::profile::engine_dir(&profile.dir, "sites")?;
            let dir = crate::profile::engine_dir(&sites, &hex::encode(store))?;
            e.insert(WebContext::new(Some(dir)))
        }
    })
}
pub struct Preview {
    pub view: WebView,
    bar: WebView,
    pub window: Option<Host>,
    pub space: Id,
    pub profile: Id,
    url: String,
    pub private: bool,
    _ephemeral: Option<(WebContext, tempfile::TempDir)>,
}
impl Preview {
    pub fn layout(&self, main: &Host, hidden: bool, left: u32) {
        let (w, h) = self.window.as_ref().unwrap_or(main).size();
        let (x, y, r, b) = if self.window.is_some() {
            (0, 0, 0, 0)
        } else {
            (left + 28, 68, 34, 32)
        };
        let width = w.saturating_sub(x + r);
        let _ = self.bar.set_bounds(rect(x, y, width, 44));
        let _ = self
            .view
            .set_bounds(rect(x, y + 44, width, h.saturating_sub(y + 44 + b)));
        let show = self.window.is_some() || !hidden;
        let _ = self.bar.set_visible(show);
        let _ = self.view.set_visible(show);
    }
    pub fn refresh(&mut self) {
        let new = self
            .view
            .url()
            .ok()
            .and_then(|s| web(&s))
            .unwrap_or_default();
        if self.url != new {
            self.url = new;
            let _ = self
                .bar
                .evaluate_script(&format!("window.address({})", json!(self.url)));
        }
    }
}
impl Browser {
    pub fn peek_id(&self) -> Option<Id> {
        self.previews
            .iter()
            .find(|(_, p)| p.window.is_none())
            .map(|(id, _)| *id)
    }
    pub fn peeking(&self) -> bool {
        self.peek_id().is_some()
    }
    pub fn route(&mut self, url: &str, source: &str) {
        if self.stage_link(url, source, false).is_some() {
            self.sync();
            self.focus();
        }
    }
    // Route in delivery order so a rule that switches Spaces also determines
    // the profile of the next link. Defer presenting the final selection.
    fn stage_link(&mut self, url: &str, source: &str, external: bool) -> Option<Id> {
        let (target, space) = self.session.route(url, source, external);
        match target {
            Destination::Peek | Destination::Little => {
                let _ = self.proxy.send_event(Message::Preview(
                    url.into(),
                    space,
                    target == Destination::Little,
                ));
                None
            }
            _ => {
                if space != self.session.current {
                    self.second = 0;
                    self.right = false;
                    self.session.switch(space);
                }
                if let Some(id) = self.peek_id() {
                    self.previews.remove(&id);
                }
                let id = self.session.insert(self.session.current, "", url, 0, false);
                if id == 0 {
                    return None;
                }
                self.select(id);
                Some(id)
            }
        }
    }
    pub fn receive_links(&mut self) -> bool {
        if self.overlay || self.incoming.is_empty() {
            return false;
        }
        let mut tabs = Vec::new();
        for msg in std::mem::take(&mut self.incoming) {
            if let Some(id) = self.stage_link(&msg.url, &msg.source, true) {
                tabs.push(id);
            }
        }
        if tabs.is_empty() {
            return false;
        }
        // sync builds the final visible page. Start all other requested
        // loads without bringing each view to the front, saving or redrawing.
        for id in tabs {
            if !self.has(id) {
                if let Err(err) = self.build_page(id) {
                    self.info(format!("Page could not open: {err}"));
                }
            }
        }
        self.sync();
        self.host.window.set_minimized(false);
        self.host.window.set_focus();
        self.focus();
        true
    }
    pub fn preview(
        &mut self,
        target: &EventLoopWindowTarget<Message>,
        url: &str,
        space: Id,
        little: bool,
        private: bool,
    ) -> Result<(), Box<dyn Error>> {
        let url = web(url).ok_or("Invalid address")?;
        if self.session.space(space).is_none() {
            return Ok(());
        }
        if !little {
            if let Some(id) = self.peek_id() {
                self.previews.remove(&id);
            }
        }
        if self.previews.len() >= 12 {
            return Err("Close a Little Cove window first.".into());
        }
        self.serial -= 1;
        let id = self.serial;
        let window = if little {
            Some(Host::new(
                WindowBuilder::new()
                    .with_title(if private {
                        "Cove · Private window"
                    } else {
                        "Little Cove"
                    })
                    .with_inner_size(LogicalSize::new(820, 650))
                    .with_min_inner_size(LogicalSize::new(435, 300))
                    .build(target)?,
            ))
        } else {
            None
        };
        let host = window.as_ref().unwrap_or(&self.host);
        let profile = self.session.profile_for(space);
        let identity = self.session.identity(profile).unwrap();
        let store = identity.store;
        let mut ephemeral = if private {
            let tmp = tempfile::tempdir()?;
            Some((WebContext::new(Some(tmp.path().to_owned())), tmp))
        } else {
            None
        };
        let ctx = if let Some((ctx, _)) = &mut ephemeral {
            ctx
        } else {
            context(&mut self.sites, &self.profile, store, profile)?
        };
        let view = host.child(
            site_builder(
                ctx,
                &self.proxy,
                id,
                &url,
                store,
                if private {
                    None
                } else {
                    self.addons.native(profile)
                },
                self.popups.handler(&self.proxy, id, private),
            )
            .with_incognito(private),
        )?;
        let (html, verify) = security::Controls::new(include_str!("../ui/preview.html")).handler();
        let html = html
            .replace("@PRIVATE@", if private { "true" } else { "false" })
            .replace(
                "@MODE@",
                if private {
                    "Private"
                } else if little {
                    "Little Cove"
                } else {
                    "Peek"
                },
            )
            .replace(
                "@PROFILE@",
                &html_escape::encode_safe(if private { "Temporary" } else { &identity.name }),
            );
        let proxy = self.proxy.clone();

        let bar = host.child(
            WebViewBuilder::new_with_web_context(&mut self.ctx)
                .with_bounds(rect(0, 0, 1, 1))
                .with_html(html)
                .with_devtools(false)
                .with_permission_handler(|_| wry::PermissionResponse::Deny)
                .with_download_started_handler(|_, _| false)
                .with_navigation_handler(|u| u == "about:blank" || u.is_empty())
                .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
                .with_ipc_handler(move |r| {
                    if let Some(command) = verify(r.body(), 32784) {
                        let _ = proxy.send_event(Message::Bar(id, command.to_owned()));
                    }
                }),
        )?;
        self.previews.insert(
            id,
            Preview {
                window,
                view,
                bar,
                space,
                profile,
                url: String::new(),
                private,
                _ephemeral: ephemeral,
            },
        );
        self.layout();
        let _ = self.previews[&id].view.focus();
        Ok(())
    }
    pub fn bar(&mut self, id: Id, cmd: &str) {
        let Some(p) = self.previews.get_mut(&id) else {
            return;
        };
        match cmd {
            "ready" => {
                p.url.clear();
                p.refresh();
            }
            "address" => {
                let _ = p.bar.focus();
                let _ = p
                    .bar
                    .evaluate_script("document.querySelector('input').select()");
            }
            "back" => {
                let _ = p.view.go_back();
            }
            "forward" => {
                let _ = p.view.go_forward();
            }
            "reload" => {
                let _ = p.view.reload();
            }
            _ if cmd.starts_with("go:") => match resolve(&cmd[3..], &self.session.engine) {
                Ok(url) => {
                    let _ = p.view.load_url(&url);
                    let _ = p.view.focus();
                }
                Err(_) => {
                    let _ = p.bar.evaluate_script("window.address('')");
                    p.url.clear();
                }
            },
            "tab" | "split" if !p.private => {
                let Some(url) = p.view.url().ok().and_then(|s| web(&s)) else {
                    return;
                };
                let space = p.space;
                if self.session.current != space {
                    self.second = 0;
                    self.right = false;
                    self.session.switch(space);
                }
                self.previews.remove(&id);
                if let Some(other) = self.peek_id() {
                    self.previews.remove(&other);
                }
                self.host.window.set_focus();
                self.open(&url, cmd);
            }
            "close" | "escape" => {
                self.previews.remove(&id);
                self.layout();
                self.focus();
            }
            _ => {}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inbox_consumes_only_web_urls_once() {
        let dir = tempfile::tempdir().unwrap();
        for url in ["https://example.org/", "file:///etc/passwd"] {
            Incoming {
                source: "Mail".into(),
                url: url.into(),
            }
            .post(dir.path())
            .unwrap();
        }
        let msgs = Incoming::drain(dir.path());
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].source, "Mail");
        assert!(Incoming::drain(dir.path()).is_empty());
    }
}
