//! Link rules, persistent profiles and local workspace tools.
use crate::model::*;
use serde::{Deserialize, Serialize};
use url::Url;

pub fn random<const N: usize>() -> [u8; N] {
    let mut data = [0u8; N];
    getrandom::fill(&mut data).expect("OS random number source");
    data
}
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Identity {
    pub id: Id,
    pub name: String,
    pub store: [u8; 16],
}
impl Identity {
    pub fn new(id: Id, name: &str) -> Self {
        let mut store = random::<16>();
        store[6] = (store[6] & 15) | 64;
        store[8] = (store[8] & 63) | 128;
        Self {
            id,
            name: label(name),
            store,
        }
    }
}
pub fn initial_profiles() -> Vec<Identity> {
    vec![Identity::new(0, "Personal")]
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Destination {
    Space,
    Little,
    Peek,
    Current,
}
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Rule {
    pub kind: String,
    pub pattern: String,
    pub source: String,
    pub target: Destination,
    pub space: Id,
    pub enabled: bool,
}
impl Rule {
    pub fn prepare(mut self, s: &Session) -> Result<Self, &'static str> {
        self.source = label(&self.source);
        self.pattern = self.pattern.trim().to_string();
        if crate::security::transient(&self.pattern) {
            return Err("Use a rule without sign-in parameters");
        }
        if self.pattern.len() > 2048 || self.pattern.chars().any(char::is_control) {
            return Err("Invalid link pattern");
        }
        if self.target == Destination::Space && s.space(self.space).is_none() {
            return Err("Choose a Space");
        }
        if self.pattern.is_empty() && self.kind != "any" {
            return Err("Enter a match value");
        }
        match self.kind.as_str() {
            "domain" | "host" => {
                let h = self.pattern.trim_end_matches('.').trim_start_matches("*.");
                if h.is_empty() || h.contains(['/', ':', '@', '\\', '?', '#', '*', '%']) {
                    return Err("Enter a domain without scheme or path");
                }
                self.pattern = url::Host::parse(h)
                    .map_err(|_| "Invalid domain")?
                    .to_string();
            }
            "prefix" => {
                self.pattern =
                    web(&self.pattern).ok_or("Start the prefix with https:// or http://")?;
            }
            "contains" | "any" => {}
            _ => return Err("Unknown match type"),
        }
        Ok(self)
    }
    fn applies(&self, url: &Url, source: &str) -> bool {
        if !self.enabled || (!self.source.is_empty() && !self.source.eq_ignore_ascii_case(source)) {
            return false;
        }
        let host = url.host_str().unwrap_or_default().trim_end_matches('.');
        match self.kind.as_str() {
            "domain" => {
                host == self.pattern
                    || host
                        .strip_suffix(&self.pattern)
                        .is_some_and(|p| p.ends_with('.'))
            }
            "host" => host == self.pattern,
            "prefix" => url.as_str().starts_with(&self.pattern),
            "contains" => url.as_str().contains(&self.pattern),
            "any" => true,
            _ => false,
        }
    }
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Boost {
    pub host: String,
    pub css: String,
    pub enabled: bool,
    pub profile: Id,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Card {
    pub x: i32,
    pub y: i32,
    pub color: u8,
    pub text: String,
    pub url: String,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Drawing {
    pub color: u8,
    pub points: Vec<[u16; 2]>,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Board {
    pub id: Id,
    pub title: String,
    pub cards: Vec<Card>,
    pub strokes: Vec<Drawing>,
}
impl Board {
    pub fn valid(&self) -> bool {
        !label(&self.title).is_empty()
            && self.title.len() <= 800
            && self.cards.len() <= 150
            && self.cards.iter().all(|c| {
                (0..=2300).contains(&c.x)
                    && (0..=1650).contains(&c.y)
                    && c.color < 6
                    && c.text.len() <= 16000
                    && (c.url.is_empty() || web(&c.url).is_some())
            })
            && self.strokes.len() <= 500
            && self.strokes.iter().all(|line| {
                line.color < 6
                    && line.points.len() <= 2000
                    && line.points.iter().all(|[x, y]| *x <= 2560 && *y <= 1900)
            })
            && self.strokes.iter().map(|l| l.points.len()).sum::<usize>() <= 60000
    }
    pub fn export(&self) -> String {
        use html_escape::encode_safe as escape;
        let palette = [
            "#ffe390", "#b8dff7", "#fac2d1", "#b6e7c9", "#d6cefb", "#ffffff",
        ];
        let ink = [
            "#aa6400", "#1766a8", "#b33a6e", "#167240", "#6440be", "#262136",
        ];
        let mut html = format!(
            "<!doctype html><meta charset=utf-8><title>{}</title><style>body{{font:16px system-ui;background:#f3f2fa;margin:0}}h1{{padding-left:24px}}main{{position:relative}}article{{width:202px;padding:16px;border-radius:12px;position:absolute;white-space:pre-wrap;overflow-wrap:anywhere;box-shadow:0 4px 20px #31305218}}a{{display:block;margin-top:12px}}</style><h1>{}</h1><main><svg width='2560' height='1900'>",
            escape(&self.title),
            escape(&self.title)
        );
        for line in &self.strokes {
            html.push_str(&format!("<polyline fill='none' stroke='{}' stroke-linecap='round' stroke-width='3' points='",ink[line.color as usize]));
            for [x, y] in &line.points {
                html.push_str(&format!("{x},{y} "));
            }
            html.push_str("'/>");
        }
        html.push_str("</svg>");
        for c in &self.cards {
            html.push_str(&format!(
                "<article style='left:{}px;top:{}px;background:{}'>{}",
                c.x,
                c.y,
                palette[c.color as usize],
                escape(&c.text)
            ));
            if let Some(url) = web(&c.url) {
                html.push_str(&format!(
                    "<a rel='noreferrer' href='{}'>{}</a>",
                    escape(&url),
                    escape(&url)
                ));
            }
            html.push_str("</article>");
        }
        html.push_str("</main>");
        html
    }
}
impl Session {
    pub fn profile_for(&self, space: Id) -> Id {
        self.space(if space == 0 { self.current } else { space })
            .map_or(0, |s| s.profile)
    }
    pub fn identity(&self, id: Id) -> Option<&Identity> {
        self.profiles.iter().find(|p| p.id == id)
    }
    pub fn route(&self, raw: &str, source: &str, external: bool) -> (Destination, Id) {
        // A sign-in return must not be redirected by an unrelated source or
        // hostname rule, or the default Little Cove preference.
        if crate::security::transient(raw) {
            return (Destination::Current, self.current);
        }
        if let Ok(u) = Url::parse(raw)
            && let Some(rule) = self.rules.iter().find(|r| r.applies(&u, source))
        {
            if rule.target == Destination::Space {
                return (Destination::Space, rule.space);
            }
            return (rule.target.clone(), self.current);
        }
        (
            if external && self.little {
                Destination::Little
            } else {
                Destination::Current
            },
            self.current,
        )
    }
    pub fn switch(&mut self, id: Id) {
        if self.space(id).is_none() {
            return;
        }
        if self.profile_for(id) != self.profile_for(self.current) {
            self.reset_shared();
        }
        self.current = id;
    }
    pub fn reset_shared(&mut self) {
        for t in &mut self.tabs {
            if t.space == 0
                && let Some(pin) = &t.pin
            {
                t.url = pin.clone();
                t.title = pin.clone();
            }
        }
    }
    pub fn add_identity(&mut self, name: &str) -> Id {
        let id = self.alloc();
        self.profiles.push(Identity::new(id, name));
        id
    }
    pub fn advanced_valid(&self) -> bool {
        self.identity(0).is_some()
            && self.profiles.iter().all(|p| {
                self.profiles
                    .iter()
                    .filter(|q| q.store == p.store || q.id == p.id)
                    .count()
                    == 1
                    && !label(&p.name).is_empty()
            })
            && self
                .spaces
                .iter()
                .all(|s| self.identity(s.profile).is_some())
            && self.rules.len() <= 300
            && self.rules.iter().all(|r| r.clone().prepare(self).is_ok())
            && self.boards.iter().all(Board::valid)
            && self
                .boosts
                .iter()
                .all(|b| b.css.len() <= 48000 && self.identity(b.profile).is_some())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn callbacks_stay_in_the_current_profile() {
        let mut s = Session::default();
        s.little = true;
        s.rules.push(rule().prepare(&s).unwrap());
        let original = s.current;
        assert_eq!(
            s.route("https://example.org/cb?code=fixture", "Popup", true),
            (Destination::Current, original)
        );
        assert_eq!(
            s.route("https://example.org/cb#access_token=fixture", "Cove", false),
            (Destination::Current, original)
        );
    }
    fn rule() -> Rule {
        Rule {
            kind: "domain".into(),
            pattern: "EXAMPLE.org".into(),
            target: Destination::Space,
            space: 2,
            source: "".into(),
            enabled: true,
        }
    }
    #[test]
    fn route_boundaries() {
        let mut s = Session::default();
        s.rules.push(rule().prepare(&s).unwrap());
        for u in ["https://example.org", "https://docs.example.org:443/"] {
            assert_eq!(s.route(u, "", true).1, 2);
        }
        for u in [
            "https://notexample.org",
            "https://example.org.example.com",
            "https://other.com/?q=example.org",
        ] {
            assert_eq!(s.route(u, "", true).1, 1);
        }
    }
    #[test]
    fn priority_and_source() {
        let mut s = Session::default();
        let mut r = rule();
        r.source = "Mail".into();
        r.target = Destination::Peek;
        s.rules.push(r.prepare(&s).unwrap());
        s.rules.push(rule().prepare(&s).unwrap());
        assert_eq!(
            s.route("https://example.org", "mail", true).0,
            Destination::Peek
        );
        assert_eq!(s.route("https://example.org", "Slack", true).1, 2);
        s.rules[0].enabled = false;
        assert_eq!(s.route("https://example.org", "Mail", true).1, 2);
    }
    #[test]
    fn shared_links_reset_on_profile_change() {
        let mut s = Session::default();
        s.tabs[0].url = "https://example.org/personal".into();
        s.switch(2);
        assert_ne!(s.profile_for(1), s.profile_for(2));
        assert_eq!(s.tabs[0].pin.as_ref(), Some(&s.tabs[0].url));
        assert!(s.validate());
    }
    #[test]
    fn html_export_escapes_content() {
        let b = Board {
            id: 1,
            title: "Test".into(),
            cards: vec![Card {
                x: 1,
                y: 2,
                text: "<script>test</script>".into(),
                url: "javascript:foo".into(),
                color: 0,
            }],
            strokes: vec![],
        };
        assert!(!b.valid());
        assert!(!b.export().contains("<script>"));
        assert!(!b.export().contains("javascript:"));
    }
}

#[cfg(test)]
mod regression {
    use super::*;
    #[test]
    fn first_version_links_upgrade_without_losing_spaces() {
        let s = Session::default();
        let mut state = serde_json::to_value(&s).unwrap();
        for key in ["profiles", "boosts", "rules", "boards", "little"] {
            state.as_object_mut().unwrap().remove(key);
        }
        for room in state["spaces"].as_array_mut().unwrap() {
            room.as_object_mut().unwrap().remove("profile");
        }
        let old: Session = serde_json::from_value(state).unwrap();
        assert!(old.validate());
        assert_eq!(old.profiles.len(), 1);
        assert_eq!(old.tabs.len(), s.tabs.len());
        assert_eq!(old.spaces.len(), s.spaces.len());
    }
    #[test]
    fn external_fallback_does_not_capture_typed_links() {
        let mut s = Session::default();
        s.little = true;
        assert_eq!(
            s.route("https://example.org/", "", true).0,
            Destination::Little
        );
        assert_eq!(
            s.route("https://example.org/", "Cove", false).0,
            Destination::Current
        );
    }
    #[test]
    fn rule_patterns_keep_host_and_path_scopes_separate() {
        let mut s = Session::default();
        for (kind, pattern) in [
            ("host", "docs.example.org"),
            ("prefix", "https://docs.example.org/work/"),
            ("contains", "/work/"),
        ] {
            let r = Rule {
                kind: kind.into(),
                pattern: pattern.into(),
                source: String::new(),
                target: Destination::Peek,
                space: 0,
                enabled: true,
            };
            s.rules = vec![r.prepare(&s).unwrap()];
            assert_eq!(
                s.route("https://docs.example.org/work/intro", "", true).0,
                Destination::Peek
            );
            assert_eq!(
                s.route("https://other.docs.example.org/home", "", true).0,
                Destination::Current
            );
        }
    }
}
