//! Optional history lives outside the workspace and never enters a device bundle.
use super::*;
use serde::{Deserialize, Serialize};
use std::path::Path;
#[derive(Serialize, Deserialize)]
struct Visit {
    url: String,
    title: String,
    profile: Id,
    time: u64,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Activity {
    enabled: bool,
    visits: Vec<Visit>,
    #[serde(skip)]
    downloads: Vec<(Id, String, bool, u64)>,
}
impl Activity {
    pub fn load(dir: &Path) -> Result<Self, Box<dyn Error>> {
        let path = dir.join("history.json");
        if !path.exists() {
            return Ok(Self::default());
        }
        let mut log: Self =
            serde_json::from_slice(&profile::read_limited(&path, 64 * 1024 * 1024)?)?;
        let before = log.visits.len();
        log.visits.retain(|v| {
            web(&v.url).is_some() && !security::transient(&v.url) && !security::transient(&v.title)
        });
        if log.visits.len() != before {
            log.persist(dir)?;
        }
        Ok(log)
    }
    fn persist(&self, dir: &Path) -> std::io::Result<()> {
        profile::atomic(&dir.join("history.json"), &serde_json::to_vec(self)?)
    }
    pub fn visit(&mut self, dir: &Path, profile: Id, t: &Tab) -> std::io::Result<()> {
        if !self.enabled || security::transient(&t.url) || security::transient(t.title()) {
            return Ok(());
        }
        self.visits
            .retain(|v| v.profile != profile || v.url != t.url);
        self.visits.insert(
            0,
            Visit {
                profile,
                url: t.url.clone(),
                title: label(t.title()),
                time: now(),
            },
        );
        self.visits.truncate(1500);
        self.persist(dir)
    }
    pub fn download(&mut self, profile: Id, name: String, ok: bool) {
        self.downloads.insert(0, (profile, name, ok, now()));
        self.downloads.truncate(100);
    }
    fn view(&self, profile: Id) -> Value {
        let visits = self
            .visits
            .iter()
            .filter(|v| v.profile == profile)
            .collect::<Vec<_>>();
        let downloads = self
            .downloads
            .iter()
            .filter(|v| v.0 == profile)
            .collect::<Vec<_>>();
        json!({"visits":visits,"downloads":downloads,"enabled":self.enabled})
    }
}
impl Browser {
    pub fn record(&mut self, id: Id) {
        if let (Some(p), Some(t)) = (self.pages.get(&id), self.session.tab(id)) {
            if let Err(e) = self.activity.visit(&self.profile.dir, p.profile, t) {
                self.info(e.to_string());
            }
        }
    }
    pub fn log_action(&mut self, op: &str, profile: Id) -> Result<(), Box<dyn Error>> {
        match op {
            "toggleHistory" => self.activity.enabled = !self.activity.enabled,
            "clearHistory" => {
                self.activity.visits.retain(|v| v.profile != profile);
                self.activity.downloads.retain(|d| d.0 != profile);
            }
            "clearSiteData" => {
                let page = self
                    .pages
                    .values()
                    .find(|p| p.profile == profile)
                    .ok_or("First open a tab in this profile")?;
                if rfd::MessageDialog::new().set_title("Clear site data?")
                    .set_description(format!("Request that the engine clear website data for {}. This can sign you out of sites and remove offline files. Saved links stay in Cove.",self.session.identity(profile).unwrap().name))
                    .set_level(rfd::MessageLevel::Warning).set_buttons(rfd::MessageButtons::YesNo).show()==rfd::MessageDialogResult::Yes{
                        page.view.clear_all_browsing_data()?;
                        self.info("Sent the data removal request to the engine.");
                }
            }
            _ => {}
        }
        if op == "toggleHistory" || op == "clearHistory" {
            self.activity.persist(&self.profile.dir)?;
        }
        self.js("showActivity", self.activity.view(profile));
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_opt_in_and_scope() {
        let d = tempfile::tempdir().unwrap();
        let mut log = Activity::default();
        let s = Session::default();
        let tab = &s.tabs[0];
        log.visit(d.path(), 0, tab).unwrap();
        assert!(log.visits.is_empty());
        log.enabled = true;
        for _ in 0..2 {
            log.visit(d.path(), 0, tab).unwrap();
        }
        log.download(0, "file".into(), true);
        let saved = Activity::load(d.path()).unwrap();
        assert_eq!(saved.visits.len(), 1);
        assert!(saved.downloads.is_empty());
        assert_eq!(saved.view(2)["visits"], json!([]));
    }

    #[test]
    fn no_sign_in_history() {
        let tmp = tempfile::tempdir().unwrap();
        let mut a = Activity {
            enabled: true,
            ..Activity::default()
        };
        let mut s = Session::default();
        let id = s.insert(1, "", "https://example.org/cb?code=ONCE", 0, false);
        a.visit(tmp.path(), 0, s.tab(id).unwrap()).unwrap();
        assert!(a.visits.is_empty());
        assert!(!tmp.path().join("history.json").exists());
    }
}
