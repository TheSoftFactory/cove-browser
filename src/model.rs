use crate::workspace::*;
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use url::Url;

pub type Id = u64;
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

// Only web URLs may reach a page view, even via session restore or import.
pub fn web(raw: &str) -> Option<String> {
    if raw.len() > 32_768 || raw.chars().any(char::is_control) {
        return None;
    }
    let mut u = Url::parse(raw).ok()?;
    if u.scheme() == "http" && !crate::security::loopback(&u) {
        u.set_scheme("https").ok()?;
    }
    (matches!(u.scheme(), "http" | "https")
        && u.has_host()
        && u.username().is_empty()
        && u.password().is_none())
    .then(|| u.to_string())
}

pub fn resolve(input: &str, engine: &str) -> Result<String, &'static str> {
    let s = input.trim();
    if s.is_empty() || s.len() > 16384 {
        return Err("Enter a URL or a shorter search.");
    }
    if let Some(url) = web(s) {
        return Ok(url);
    }
    let host = s.split(['/', '?', '#']).next().unwrap_or("");
    let port = host
        .rsplit_once(':')
        .is_some_and(|(_, p)| p.parse::<u16>().is_ok());
    if !s.chars().any(char::is_whitespace)
        && !host.contains('@')
        && (host.contains('.') || host == "localhost" || port || host.starts_with('['))
        && (!host.contains(':') || port || host.starts_with('['))
    {
        let scheme = if host
            .split(':')
            .next()
            .is_some_and(|s| s == "localhost" || s == "127.0.0.1")
            || host.starts_with("[::1]")
        {
            "http"
        } else {
            "https"
        };
        if let Some(u) = web(&format!("{scheme}://{s}")) {
            return Ok(u);
        }
    }
    if !s.chars().any(char::is_whitespace)
        && host.contains('@')
        && (s.contains('/') || s.contains(':'))
    {
        return Err("Remove credentials from the address.");
    }
    if Url::parse(s).is_ok() || s.contains("://") || s.starts_with("file:") {
        return Err("Only HTTP and HTTPS addresses without embedded credentials are supported.");
    }
    if crate::security::transient(s) {
        return Err("This looks like sign-in data. Open a complete website address instead of searching for it.");
    }
    let mut u = Url::parse(match engine {
        "Google" => "https://www.google.com/search",
        "Bing" => "https://www.bing.com/search",
        _ => "https://duckduckgo.com/",
    })
    .unwrap();
    u.query_pairs_mut().append_pair("q", s);
    Ok(u.to_string())
}

pub fn label(s: &str) -> String {
    s.trim()
        .chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .take(180)
        .collect()
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tab {
    pub id: Id,
    pub space: Id, // zero denotes a shared favorite
    pub folder: Id,
    pub title: String,
    pub name: String,
    pub url: String,
    pub pin: Option<String>,
    pub touched: u64,
    pub zoom: u16,
}
impl Tab {
    pub fn title(&self) -> &str {
        if !self.name.is_empty() {
            &self.name
        } else if !self.title.is_empty() {
            &self.title
        } else {
            &self.url
        }
    }
    pub fn visible_in(&self, s: Id) -> bool {
        self.space == s || self.space == 0
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Folder {
    pub id: Id,
    pub name: String,
    pub folded: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Space {
    #[serde(default)]
    pub profile: Id,
    pub id: Id,
    pub name: String,
    pub theme: usize,
    pub folders: Vec<Folder>,
    pub active: Id, // zero is the offline start page
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    #[serde(default = "initial_profiles")]
    pub profiles: Vec<Identity>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub little: bool,
    #[serde(default)]
    pub boards: Vec<Board>,
    #[serde(default)]
    pub boosts: Vec<Boost>,
    pub version: u8,
    next: Id,
    pub current: Id,
    pub spaces: Vec<Space>,
    pub tabs: Vec<Tab>,
    pub archive: Vec<Tab>,
    pub hours: u64,
    pub engine: String,
    pub sidebar: bool,
    pub width: u32,
    pub clock24: bool,
    pub hint: bool,
}
impl Default for Session {
    fn default() -> Self {
        let mut s = Session {
            version: 1,
            profiles: initial_profiles(),
            rules: vec![],
            little: false,
            boards: vec![],
            boosts: vec![],
            next: 1,
            current: 1,
            spaces: vec![],
            tabs: vec![],
            archive: vec![],
            hours: 0,
            engine: "DuckDuckGo".into(),
            sidebar: true,
            width: 250,
            clock24: false,
            hint: true,
        };
        s.add_space("Personal", 0);
        s.add_space("Work", 1);
        for (name, url) in [
            ("Gmail", "https://mail.google.com/"),
            ("YouTube", "https://www.youtube.com/"),
            ("GitHub", "https://github.com/"),
            ("Google Calendar", "https://calendar.google.com/"),
        ] {
            s.insert(0, name, url, 0, true);
        }
        let f = s.add_folder(1, "Reading List");
        s.insert(
            1,
            "The Rust Book",
            "https://doc.rust-lang.org/book/",
            f,
            true,
        );
        s.spaces[0].folders[0].folded = true;
        s.insert(1, "Wikipedia", "https://www.wikipedia.org/", 0, true);
        s.insert(1, "Hacker News", "https://news.ycombinator.com/", 0, true);
        s.spaces[1].profile = s.add_identity("Work");
        s
    }
}
impl Session {
    pub(crate) fn alloc(&mut self) -> Id {
        let n = self.next;
        self.next += 1;
        n
    }
    pub fn space(&self, s: Id) -> Option<&Space> {
        self.spaces.iter().find(|w| w.id == s)
    }
    pub fn active(&self) -> Id {
        self.space(self.current).unwrap().active
    }
    pub fn tab(&self, id: Id) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }
    pub fn tab_mut(&mut self, id: Id) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }
    pub fn add_space(&mut self, name: &str, theme: usize) -> Id {
        let id = self.alloc();
        self.spaces.push(Space {
            profile: self.profile_for(self.current),
            id,
            name: label(name),
            theme: theme % 6,
            folders: vec![],
            active: 0,
        });
        id
    }
    pub fn add_folder(&mut self, space: Id, name: &str) -> Id {
        let id = self.alloc();
        self.spaces
            .iter_mut()
            .find(|s| s.id == space)
            .unwrap()
            .folders
            .push(Folder {
                id,
                name: label(name),
                folded: false,
            });
        id
    }
    pub fn insert(&mut self, space: Id, name: &str, raw: &str, folder: Id, pinned: bool) -> Id {
        let Some(url) = web(raw) else { return 0 };
        let id = self.alloc();
        let title = Url::parse(&url)
            .unwrap()
            .host_str()
            .unwrap_or_default()
            .to_owned();
        self.tabs.push(Tab {
            id,
            space,
            title,
            name: label(name),
            pin: pinned.then(|| url.clone()),
            url,
            folder,
            touched: now(),
            zoom: 100,
        });
        id
    }
    pub fn select(&mut self, id: Id) {
        if id != 0 {
            let Some(t) = self.tab_mut(id) else { return };
            t.touched = now();
            let (space, folder) = (t.space, t.folder);
            if space != 0 {
                self.switch(space);
            }
            if folder != 0 {
                if let Some(f) = self
                    .spaces
                    .iter_mut()
                    .flat_map(|s| &mut s.folders)
                    .find(|f| f.id == folder)
                {
                    f.folded = false;
                }
            }
        }
        self.spaces
            .iter_mut()
            .find(|s| s.id == self.current)
            .unwrap()
            .active = id;
    }
    pub fn place(&mut self, id: Id, space: Id, folder: Id, pin: bool, before: Id) {
        if space != 0
            && !self
                .space(space)
                .is_some_and(|s| folder == 0 || s.folders.iter().any(|f| f.id == folder))
        {
            return;
        }
        if space == 0 && folder != 0 {
            return;
        }
        let Some(index) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        let mut t = self.tabs.remove(index);
        if self.profile_for(t.space) != self.profile_for(space) {
            crate::security::redact_tab(&mut t);
        }
        t.space = space;
        t.folder = folder;
        t.touched = now();
        if space == 0 || folder != 0 || pin {
            t.pin.get_or_insert_with(|| t.url.clone());
        } else {
            t.pin = None;
        }
        let pos = self
            .tabs
            .iter()
            .position(|x| x.id == before)
            .unwrap_or(self.tabs.len());
        self.tabs.insert(pos, t);
        for s in &mut self.spaces {
            if s.active == id && space != 0 && space != s.id {
                s.active = 0;
            }
        }
    }
    pub fn close(&mut self, id: Id) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        let mut t = self.tabs.remove(pos);
        crate::security::redact_tab(&mut t);
        for s in &mut self.spaces {
            if s.active == id {
                s.active = self
                    .tabs
                    .iter()
                    .rev()
                    .filter(|x| x.space == s.id && x.pin.is_none())
                    .max_by_key(|x| x.touched)
                    .map_or(0, |t| t.id);
            }
        }
        self.archive.push(t);
        if self.archive.len() > 500 {
            self.archive.remove(0);
        }
    }
    pub fn restore(&mut self, id: Id) {
        let Some(pos) = self.archive.iter().rposition(|t| id == 0 || t.id == id) else {
            return;
        };
        let mut t = self.archive.remove(pos);
        if t.space != 0 && self.space(t.space).is_none() {
            t.space = self.current;
        }
        if !self
            .space(t.space)
            .is_some_and(|s| s.folders.iter().any(|f| f.id == t.folder))
        {
            t.folder = 0;
        }
        let id = t.id;
        self.tabs.push(t);
        self.select(id);
    }
    pub fn expire(&mut self, time: u64, second: Id) {
        if self.hours == 0 {
            return;
        }
        let ids: Vec<_> = self
            .tabs
            .iter()
            .filter(|t| {
                t.pin.is_none()
                    && t.id != second
                    && t.id != self.active()
                    && time.saturating_sub(t.touched) >= self.hours.saturating_mul(3600)
            })
            .map(|t| t.id)
            .collect();
        for id in ids {
            self.close(id);
        }
    }
    pub fn validate(&self) -> bool {
        let mut used = std::collections::HashSet::new();
        let mut fresh = |id| id > 0 && id < self.next && used.insert(id);
        self.version == 1
            && self.advanced_valid()
            && self.profiles.iter().all(|p| p.id == 0 || fresh(p.id))
            && self.boards.iter().all(|b| fresh(b.id))
            && self.next < 9_000_000_000_000_000
            && self.space(self.current).is_some()
            && (206..=380).contains(&self.width)
            && self.spaces.iter().all(|s| {
                fresh(s.id)
                    && s.theme < 6
                    && s.folders.iter().all(|f| fresh(f.id))
                    && (s.active == 0 || self.tab(s.active).is_some_and(|t| t.visible_in(s.id)))
            })
            && self.tabs.iter().chain(&self.archive).all(|t| {
                fresh(t.id)
                    && web(&t.url).is_some()
                    && (30..=300).contains(&t.zoom)
                    && t.pin.as_ref().is_none_or(|p| web(p).is_some())
            })
            && self.tabs.iter().all(|t| {
                if t.space == 0 {
                    t.pin.is_some() && t.folder == 0
                } else {
                    self.space(t.space).is_some_and(|s| {
                        t.folder == 0
                            || t.pin.is_some() && s.folders.iter().any(|f| f.id == t.folder)
                    })
                }
            })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn input_policy() {
        assert_eq!(
            resolve("example.org/a", "").unwrap(),
            "https://example.org/a"
        );
        assert_eq!(
            resolve("localhost:9000", "").unwrap(),
            "http://localhost:9000/"
        );
        assert_eq!(
            resolve("one & two", "").unwrap(),
            "https://duckduckgo.com/?q=one+%26+two"
        );
        for u in [
            "javascript:alert(1)",
            "file:///etc/hosts",
            "data:text/html,x",
            "https://a:b@host.com",
            "?code=synthetic",
            "id_token=synthetic",
        ] {
            assert!(resolve(u, "").is_err());
            assert!(web(u).is_none());
        }
    }
    #[test]
    fn favorites_are_shared_then_detached() {
        let mut s = Session::default();
        let fav = s.tabs[0].id;
        s.select(fav);
        s.current = 2;
        s.select(fav);
        s.place(fav, 2, 0, true, 0);
        assert_eq!(s.space(1).unwrap().active, 0);
        assert_eq!(s.active(), fav);
        assert!(s.validate());
    }
    #[test]
    fn expiration_spares_pins_and_visible_tabs() {
        let mut s = Session {
            hours: 12,
            ..Default::default()
        };
        let old = s.insert(1, "", "https://old.test", 0, false);
        let new = s.insert(1, "", "https://new.test", 0, false);
        s.select(new);
        s.expire(now() + 45000, 0);
        assert_eq!(s.archive.len(), 1);
        assert_eq!(s.archive[0].id, old);
        s.restore(0);
        assert_eq!(s.active(), old);
        assert!(s.validate());
    }
    #[test]
    fn roundtrip_and_reject_corruption() {
        let mut s: Session =
            serde_json::from_str(&serde_json::to_string(&Session::default()).unwrap()).unwrap();
        assert!(s.validate());
        s.tabs[0].url = "file:///".into();
        assert!(!s.validate());
    }
}
