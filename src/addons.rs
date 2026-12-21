//! Portable, explicitly approved manifest v3 page scripts. Script bodies are
//! copied once and never sent to browser controls or imported from peers.
use super::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
#[derive(Clone, Serialize, Deserialize)]
struct Part {
    origins: Vec<String>,
    css: String,
    js: String,
}
#[derive(Clone, Serialize, Deserialize)]
struct Addon {
    name: String,
    enabled: bool,
    profile: Id,
    parts: Vec<Part>,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Catalog {
    items: Vec<Addon>,
    native: HashMap<Id, PathBuf>,
    #[serde(skip)]
    boot: HashMap<Id, PathBuf>,
}
// Portable scripts and Boosts run with page privileges. Skip known identity
// flows before handing any code to the renderer, then check the live document.
fn sensitive_page(url: &url::Url) -> bool {
    if security::transient(url.as_str()) {
        return true;
    }
    if url.host_str().is_some_and(|host| {
        matches!(
            host.split('.').next(),
            Some("login" | "accounts" | "signin" | "sso" | "auth")
        )
    }) {
        return true;
    }
    let path = percent_encoding::percent_decode_str(url.path()).decode_utf8_lossy();
    path.split('/').any(|part| {
        matches!(
            part.split('.')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str(),
            "login"
                | "log-in"
                | "signin"
                | "sign-in"
                | "sign_in"
                | "signup"
                | "sign-up"
                | "auth"
                | "oauth"
                | "oauth2"
                | "authorize"
                | "webauthn"
                | "sso"
                | "passkey"
                | "passkeys"
                | "challenge"
                | "mfa"
                | "2fa"
                | "forgot-password"
                | "reset-password"
        )
    })
}

const AUTH_FIELDS: &str = "input[type=password],input[autocomplete~=one-time-code i],input[autocomplete~=webauthn i],input[autocomplete~=username i],input[autocomplete~=current-password i],input[autocomplete~=new-password i]";

fn origin(pattern: &str) -> Result<String> {
    let base = pattern
        .strip_suffix("/*")
        .ok_or("Only exact origins ending in /* are supported")?;
    let u = url::Url::parse(base)?;
    if !security::may_navigate(base)
        || base.contains('*')
        || u.origin().ascii_serialization() != base
    {
        return Err("Choose explicit web origins, such as https://example.org/*".into());
    }
    Ok(base.into())
}
fn read(dir: &Path, file: &str, remaining: &mut usize) -> Result<String> {
    let mut path = dir.to_owned();
    for part in file.split('/') {
        if part.is_empty() || part == ".." || part == "." || part.contains([':', '\\']) {
            return Err("Invalid extension file name".into());
        }
        path.push(part);
        if path.symlink_metadata()?.file_type().is_symlink() {
            return Err("Linked files are not supported".into());
        }
    }
    if !path.canonicalize()?.starts_with(dir)
        || !path.is_file()
        || path.metadata()?.len() > (*remaining) as u64
    {
        return Err("Extensions must fit in 1 MiB".into());
    }
    let raw = String::from_utf8(profile::read_limited(&path, *remaining)?)?;
    *remaining = remaining
        .checked_sub(raw.len())
        .ok_or("Extension too large")?;
    Ok(raw)
}
impl Addon {
    fn parse(dir: &Path, profile: Id) -> Result<Self> {
        let dir = dir.canonicalize()?;
        let mut left = 1024 * 1024;
        let m: Value = serde_json::from_str(&read(&dir, "manifest.json", &mut left)?)?;
        let name = label(m["name"].as_str().unwrap_or(""));
        if name.is_empty()
            || m["manifest_version"] != 3
            || m.as_object().is_none_or(|obj| {
                obj.keys().any(|k| {
                    !matches!(
                        k.as_str(),
                        "name"
                            | "description"
                            | "version"
                            | "icons"
                            | "author"
                            | "manifest_version"
                            | "content_scripts"
                            | "homepage_url"
                            | "short_name"
                    )
                })
            })
        {
            return Err(
                "Use an MV3 content-only extension without permissions or background code.".into(),
            );
        }
        let mut parts = vec![];
        for c in m["content_scripts"]
            .as_array()
            .ok_or("Missing content scripts")?
        {
            if c.as_object().is_none_or(|obj| {
                obj.keys()
                    .any(|k| !matches!(k.as_str(), "matches" | "css" | "js" | "run_at"))
            }) || !matches!(
                c["run_at"].as_str(),
                None | Some("document_idle" | "document_end")
            ) {
                return Err("Only top level, end-of-load content scripts are supported".into());
            }
            let origins = c["matches"]
                .as_array()
                .ok_or("Expected matches")?
                .iter()
                .map(|v| origin(v.as_str().unwrap_or("")))
                .collect::<Result<Vec<_>>>()?;
            let mut files = |key: &str| -> Result<String> {
                let mut body = String::new();
                if let Some(items) = c[key].as_array() {
                    for name in items {
                        let file = name.as_str().ok_or("Expected extension file name")?;
                        if !file.ends_with(&format!(".{key}")) {
                            return Err("Unexpected file extension".into());
                        }
                        body.push_str(&read(&dir, file, &mut left)?);
                        body.push('\n');
                    }
                }
                Ok(body)
            };
            let css = files("css")?;
            let js = files("js")?;
            if origins.is_empty() || css.is_empty() && js.is_empty() {
                return Err("Empty content script".into());
            }
            parts.push(Part { origins, css, js });
        }
        if parts.is_empty() {
            return Err("Empty extension".into());
        }
        Ok(Self {
            name,
            profile,
            parts,
            enabled: true,
        })
    }
}
fn confirm(description: String) -> bool {
    rfd::MessageDialog::new()
        .set_title("Trust this extension?")
        .set_description(description)
        .set_buttons(rfd::MessageButtons::YesNo)
        .set_level(rfd::MessageLevel::Warning)
        .show()
        == rfd::MessageDialogResult::Yes
}
impl Catalog {
    pub fn load(dir: &Path) -> Result<Self> {
        let file = dir.join("addons.json");
        let mut c: Self = if file.exists() {
            serde_json::from_slice(&profile::read_limited(&file, 32 * 1024 * 1024)?)?
        } else {
            Self::default()
        };
        if cfg!(target_os = "windows") {
            c.boot = c.native.clone();
        }
        Ok(c)
    }
    pub fn list(&self) -> Value {
        json!({"items":self.items.iter().map(|e|json!({"name":e.name,"profile":e.profile,"enabled":e.enabled,
            "sites":e.parts.iter().flat_map(|p|&p.origins).collect::<Vec<_>>()})).collect::<Vec<_>>(),"native":self.native.keys().collect::<Vec<_>>()})
    }
    pub fn native(&self, profile: Id) -> Option<PathBuf> {
        self.boot.get(&profile).cloned()
    }
    pub fn change(&mut self, root: &Path, profile: Id, op: &str, index: usize) -> Result<()> {
        let mut next = self.clone();
        next.apply_change(root, profile, op, index)?;
        *self = next;
        Ok(())
    }
    fn apply_change(&mut self, root: &Path, profile: Id, op: &str, index: usize) -> Result<()> {
        match op {
            "installAddon" => {
                let Some(dir) = rfd::FileDialog::new()
                    .set_title("Select a folder containing manifest.json")
                    .pick_folder()
                else {
                    return Ok(());
                };
                let addon = Addon::parse(&dir, profile)?;
                let sites = addon
                    .parts
                    .iter()
                    .flat_map(|p| p.origins.iter().cloned())
                    .collect::<Vec<_>>()
                    .join("\n");
                if sites.len() > 1200 {
                    return Err("Too many sites to review".into());
                }
                if confirm(format!("Install {}?\n\nThis add-on can read, change and send data from the following sites in this profile. Only install code you trust.\n\n{sites}",addon.name)){self.items.push(addon);}
            }
            "nativeAddon" if cfg!(target_os = "windows") => {
                if self.native.remove(&profile).is_none() {
                    let Some(path) = rfd::FileDialog::new()
                        .set_title("Select a parent folder of unpacked extensions")
                        .pick_folder()
                    else {
                        return Ok(());
                    };
                    if !path.is_absolute()
                        || !path
                            .read_dir()?
                            .flatten()
                            .any(|f| f.path().join("manifest.json").is_file())
                    {
                        return Err("Select the folder containing extension directories".into());
                    }
                    if confirm(format!("Enable WebView2 extensions for this profile? ALL extensions in this folder, including future changes, may read or modify your browsing data. Use only a trusted, private folder.\n\n{}\n\nRestart Cove to apply.",path.display())){self.native.insert(profile,path);}
                }
            }
            "toggleAddon" | "removeAddon"
                if self.items.get(index).is_some_and(|a| a.profile == profile) =>
            {
                if op == "removeAddon" {
                    self.items.remove(index);
                } else {
                    self.items[index].enabled = !self.items[index].enabled;
                }
            }
            _ => return Err("No such add-on".into()),
        }
        let payload = serde_json::to_vec(self)?;
        if payload.len() > 32 * 1024 * 1024 {
            return Err("Remove an extension before installing more.".into());
        }
        profile::atomic(&root.join("addons.json"), &payload)?;
        Ok(())
    }
}
impl Browser {
    pub fn decorate(&self, id: Id, run_scripts: bool) {
        let (view, profile) = if let Some(p) = self.pages.get(&id) {
            (&p.view, p.profile)
        } else if let Some(p) = self.previews.get(&id) {
            if p.private {
                return;
            }
            (&p.view, p.profile)
        } else {
            return;
        };
        if run_scripts
            && !self
                .addons
                .items
                .iter()
                .any(|a| a.enabled && a.profile == profile)
            && !self
                .session
                .boosts
                .iter()
                .any(|b| b.enabled && b.profile == profile)
        {
            return;
        }
        let Some(url) = view
            .url()
            .ok()
            .and_then(|v| web(&v))
            .and_then(|u| url::Url::parse(&u).ok())
        else {
            return;
        };
        if sensitive_page(&url) {
            return;
        }
        let origin = url.origin().ascii_serialization();
        let mut css = String::new();
        for item in self
            .addons
            .items
            .iter()
            .filter(|e| e.enabled && e.profile == profile)
        {
            for part in item.parts.iter().filter(|p| p.origins.contains(&origin)) {
                css.push_str(&part.css);
                css.push('\n');
                if run_scripts && !part.js.is_empty() {
                    let _ = view.evaluate_script(&format!(
                        "(()=>{{if(location.href!=={}||document.querySelector('{AUTH_FIELDS}'))return;\n{}\n}})()",
                        json!(url.as_str()),
                        part.js
                    ));
                }
            }
        }
        if let Some(b) = self
            .session
            .boosts
            .iter()
            .find(|b| b.enabled && b.profile == profile && Some(&*b.host) == url.host_str())
        {
            css.push_str(&b.css);
        }
        if css.is_empty() && run_scripts {
            return;
        }
        let _=view.evaluate_script(&format!(r#"(()=>{{if(location.href!=={}||document.querySelector('{AUTH_FIELDS}'))return;
        document.querySelector('style[data-cove-user-style]')?.remove();
        const css={};if(css){{const el=document.createElement('style');el.dataset.coveUserStyle='';el.textContent=css;(document.head||document.documentElement).append(el)}}}})()"#,json!(url.as_str()),json!(css)));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn avoid_identity_pages_and_callbacks() {
        for page in [
            "https://accounts.google.com/",
            "https://example.org/a/SignIn.aspx",
            "https://example.org/%6cogin",
            "https://example.org/oauth2/v2.0/authorize",
            "https://example.org/cb?code=test",
        ] {
            assert!(sensitive_page(&url::Url::parse(page).unwrap()));
        }
        assert!(!sensitive_page(
            &url::Url::parse("https://example.org/docs/login-help").unwrap()
        ));
    }
    #[test]
    fn manifest_restricts_origins_and_files() {
        assert!(origin("https://example.org/*").is_ok());
        for bad in [
            "<all_urls>",
            "https://*.example.org/*",
            "file:///*",
            "http://example.org/*",
            "https://example.org/x/*",
        ] {
            assert!(origin(bad).is_err());
        }
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("style.css"), "p{color:red}").unwrap();
        let test = |file: &str| {
            let m = json!({"manifest_version":3,"name":"Test","content_scripts":[{"matches":["https://example.org/*"],"css":[file]}]});
            fs::write(d.path().join("manifest.json"), m.to_string()).unwrap();
            Addon::parse(d.path(), 0)
        };
        assert!(test("style.css").is_ok());
        assert!(test("../style.css").is_err());
        assert!(test("/style.css").is_err());
    }
}
