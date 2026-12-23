//! Boundaries between live web content, local controls and durable storage.
use crate::{model::*, workspace::*};
use std::borrow::Cow;
use url::{Host, Url};

pub fn loopback(url: &Url) -> bool {
    match url.host() {
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        Some(Host::Domain(host)) => host == "localhost",
        None => false,
    }
}

// Never silently follow a downgrade from a live page. Typed/imported HTTP
// addresses are upgraded by model::web before creating a view.
pub fn may_navigate(raw: &str) -> bool {
    web(raw).is_some_and(|normalized| {
        let Some((scheme, _)) = raw.trim().split_once(':') else {
            return false;
        };
        normalized
            .split_once(':')
            .is_some_and(|(canonical, _)| canonical.eq_ignore_ascii_case(scheme))
    })
}

// Auth protocols sometimes put parameters after a fragment router or a
// nested, URL-encoded redirect. This is a best-effort filter, not a vault.
pub fn transient(raw: &str) -> bool {
    if !raw.contains(['?', '#', '=', '%']) {
        return false;
    }
    fn has_secret(text: &str) -> bool {
        text.split(['?', '#', '&', ';']).any(|item| {
            let Some((key, _)) = item.split_once('=') else {
                return false;
            };
            let key = key.trim().to_ascii_lowercase().replace('-', "_");
            matches!(
                key.as_str(),
                "code"
                    | "state"
                    | "access_token"
                    | "id_token"
                    | "refresh_token"
                    | "token"
                    | "session"
                    | "sessionid"
                    | "session_id"
                    | "sid"
                    | "password"
                    | "passwd"
                    | "pass"
                    | "api_key"
                    | "apikey"
                    | "secret"
                    | "key"
                    | "client_secret"
                    | "assertion"
                    | "samlresponse"
                    | "samlrequest"
                    | "ticket"
                    | "jwt"
                    | "auth"
                    | "authorization"
                    | "otp"
                    | "signature"
                    | "sig"
                    | "code_verifier"
                    | "code_challenge"
                    | "oauth_verifier"
                    | "nonce"
                    | "credential"
                    | "accesskey"
                    | "accesskeyid"
                    | "authcode"
                    | "authorization_code"
                    | "client_assertion"
                    | "idtoken"
                    | "oauth_token"
                    | "passcode"
                    | "recovery_code"
                    | "relaystate"
                    | "resetcode"
                    | "samlart"
                    | "session_state"
                    | "webauthn"
            ) || key.ends_with("_token")
                || key.ends_with("_credential")
                || key.ends_with("_signature")
                || key.ends_with("_secret")
        })
    }
    // Check nested redirect parameters without repeatedly reparsing URLs or
    // walking an unbounded recursion tree. Never use decoded text to navigate.
    let mut text = Cow::Borrowed(raw);
    for _ in 0..3 {
        if has_secret(&text) {
            return true;
        }
        if !text.contains('%') {
            return false;
        }
        let decoded = percent_encoding::percent_decode_str(&text).decode_utf8_lossy();
        if decoded == text {
            return false;
        }
        text = Cow::Owned(decoded.into_owned());
    }
    has_secret(&text) || text.contains("%25")
}
fn root(raw: &str) -> String {
    Url::parse(raw)
        .map(|u| format!("{}/", u.origin().ascii_serialization()))
        .unwrap_or_default()
}
pub fn redact_tab(t: &mut Tab) {
    if transient(&t.url) {
        t.url = root(&t.url);
        t.title = t.url.clone();
    }
    if let Some(pin) = &mut t.pin {
        if transient(pin) {
            *pin = root(pin);
        }
    }
    if transient(&t.title) {
        t.title.clear();
    }
    if transient(&t.name) {
        t.name.clear();
    }
}
pub fn clean_board(b: &mut Board) {
    for card in &mut b.cards {
        if transient(&card.url) {
            if card.text == card.url {
                card.text.clear();
            }
            card.url = root(&card.url);
        }
    }
}
impl Session {
    /// Keep the actual callback in the live page only. Do not mutate the tab
    /// underneath the page during an in-progress sign-in.
    pub fn durable(&self) -> Cow<'_, Self> {
        let sensitive = self.tabs.iter().chain(&self.archive).any(|t| {
            transient(&t.url)
                || transient(&t.title)
                || transient(&t.name)
                || t.pin.as_deref().is_some_and(transient)
        }) || self
            .boards
            .iter()
            .any(|b| b.cards.iter().any(|c| transient(&c.url)))
            || self.rules.iter().any(|r| transient(&r.pattern));
        if !sensitive {
            return Cow::Borrowed(self);
        }
        let mut s = self.clone();
        for tab in s.tabs.iter_mut().chain(&mut s.archive) {
            redact_tab(tab);
        }
        for b in &mut s.boards {
            clean_board(b);
        }
        s.rules.retain(|r| !transient(&r.pattern));
        Cow::Owned(s)
    }
    pub fn normalize_links(&mut self) {
        for t in self.tabs.iter_mut().chain(&mut self.archive) {
            if let Some(u) = web(&t.url) {
                t.url = u;
            }
            if let Some(pin) = &mut t.pin {
                if let Some(u) = web(pin) {
                    *pin = u;
                }
            }
        }
        for b in &mut self.boards {
            for c in &mut b.cards {
                if let Some(u) = web(&c.url) {
                    c.url = u;
                }
            }
        }
    }
}

/// A fresh nonce and a separate per-view IPC key for bundled controls.
/// No key or browser command parser is installed in a website.
pub struct Controls {
    pub html: String,
    key: String,
}
impl Controls {
    pub fn new(html: &str) -> Self {
        let key = format!("{}:", hex::encode(random::<24>()));
        let nonce = hex::encode(random::<20>());
        let html = html.replace("@NONCE@", &nonce).replace("@CONTROL@", &key);
        Self { html, key }
    }
    pub fn handler(self) -> (String, impl Fn(&str, usize) -> Option<&str>) {
        let key = self.key;
        (self.html, move |raw, limit| {
            raw.strip_prefix(&key).filter(|v| v.len() <= limit)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transport_policy() {
        for addr in [
            "http://localhost:8080/",
            "http://127.0.0.1/",
            "http://[::1]:10000/",
            "https://example.org/",
        ] {
            assert!(may_navigate(addr));
        }
        for addr in [
            "http://localhost.example.org/",
            "http://192.168.1.1/",
            "http://example.org/",
            "file:///tmp/a",
            "javascript:alert(1)",
            "https://user:secret@example.org/",
        ] {
            assert!(!may_navigate(addr));
        }
        assert_eq!(
            resolve("http://example.org/page", "").unwrap(),
            "https://example.org/page"
        );
    }
    #[test]
    fn credential_markers() {
        for query in [
            "?Code=value&state=123",
            "#access_token=abc",
            "#/auth?ID_TOKEN=abc",
            "?%63ode=abc",
            "?next=https%3A%2F%2Fexample.org%2F%3Ftoken%3Dabc",
            "?X-Amz-Signature=data",
            "?SAMLResponse=x",
            "?auth_token=abc",
            "?destination=https%253A%252F%252Fexample.org%252F%253Faccess_token%253Dtest",
            "?nested=%25253fcode%25253dtest",
            "#session_state=x",
            "?RelayState=example",
            "?idToken=test",
            "?client_assertion=example",
            "?X-Goog-Credential=example",
            "?X-Amz-Credential=example",
            "?signed_credential=example",
        ] {
            assert!(
                transient(&format!("https://example.org/{query}")),
                "{query}"
            );
        }
        for link in [
            "https://example.org/docs?topic=code#tokens",
            "https://example.org/docs?a=100%25",
            "https://example.org/docs?a=one%20two",
        ] {
            assert!(!transient(link));
        }
    }
    #[test]
    fn disk_and_export_keep_callback_out_of_saved_tabs() {
        let mut s = Session::default();
        let raw = "https://example.org/finish?code=FAKE_AUTH_CODE";
        let id = s.insert(1, raw, raw, 0, true);
        s.tab_mut(id).unwrap().title = raw.into();
        let dir = tempfile::tempdir().unwrap();
        let (mut profile, _) = crate::profile::Profile::open(dir.path().join("data")).unwrap();
        profile.save(&s).unwrap();
        assert_eq!(s.tab(id).unwrap().url, raw);
        assert!(!crate::import::export(&s).contains("FAKE_AUTH_CODE"));
        let saved = std::fs::read_to_string(dir.path().join("data/session.json")).unwrap();
        assert!(!saved.contains("FAKE_AUTH_CODE"));
        let parsed: Session = serde_json::from_str(&saved).unwrap();
        assert_eq!(parsed.tab(id).unwrap().url, "https://example.org/");
        s.close(id);
        assert!(!serde_json::to_string(&s.durable())
            .unwrap()
            .contains("FAKE_AUTH_CODE"));
    }
    #[test]
    fn each_controller_requires_its_own_key() {
        let template = "<script nonce='@NONCE@'>@CONTROL@</script>";
        let a = Controls::new(template);
        let b = Controls::new(template);
        assert_ne!(a.html, b.html);
        let valid = format!("{}ready", a.key);
        let (_, verify) = a.handler();
        assert_eq!(verify(&valid, 5), Some("ready"));
        assert!(verify(&valid, 4).is_none());
        assert!(verify("ready", 32).is_none());
        assert!(verify(&format!("{}ready", b.key), 32).is_none());
    }
}
