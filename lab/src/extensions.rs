//! Load installed artwork off the UI thread. Never use a button caption as a
//! filename or an extension identifier. Chromium still owns button activation.
use crate::profile::read_limited;
use gpui::RenderImage;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    path::{Component, Path, PathBuf},
    sync::Arc,
};

pub type Icons = HashMap<String, Arc<RenderImage>>;
fn unlinked(path: &Path) -> Option<()> {
    let info = path.symlink_metadata().ok()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if info.file_attributes() & 0x400 != 0 {
            return None; // Junctions and other reparse points.
        }
    }
    (!info.is_symlink()).then_some(())
}
fn append(path: &mut PathBuf, part: &std::ffi::OsStr) -> Option<()> {
    #[cfg(windows)]
    {
        let name = part.to_str()?;
        // A second drive prefix, stream name or Win32-normalized component
        // must not change what a previously checked path refers to.
        if name.contains([':', '/', '\\']) || name.ends_with(['.', ' ']) {
            return None;
        }
    }
    path.push(part);
    unlinked(path)
}
fn local(root: &Path, file: &str) -> Option<PathBuf> {
    if file.is_empty() || file.len() > 1024 {
        return None;
    }
    let mut path = root.to_owned();
    for part in Path::new(file).components() {
        let Component::Normal(part) = part else {
            return None;
        };
        append(&mut path, part)?;
    }
    Some(path)
}
fn json(path: &Path, limit: usize) -> Option<Value> {
    serde_json::from_slice(&read_limited(path, limit).ok()?).ok()
}
fn artwork(root: &Path, icons: &Value) -> Option<Arc<RenderImage>> {
    let file = icons.as_str().or_else(|| {
        icons
            .as_object()?
            .iter()
            .filter_map(|(size, path)| Some((size.parse::<u32>().ok()?, path.as_str()?)))
            .min_by_key(|(size, _)| (*size < 32, size.abs_diff(32)))
            .map(|x| x.1)
    })?;
    let bytes = read_limited(&local(root, file)?, 512 * 1024).ok()?;
    let mut reader =
        image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(512);
    limits.max_image_height = Some(512);
    limits.max_alloc = Some(4 * 1024 * 1024);
    reader.limits(limits);
    let mut rgba = reader.decode().ok()?.thumbnail(48, 48).into_rgba8();
    for pixel in rgba.pixels_mut() {
        pixel.0.swap(0, 2)
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(rgba)])))
}
fn title(manifest: &Value, root: &Path, text: &str) -> String {
    let Some(token) = text
        .strip_prefix("__MSG_")
        .and_then(|s| s.strip_suffix("__"))
    else {
        return text.to_owned();
    };
    let locale = manifest["default_locale"].as_str().unwrap_or("en");
    local(root, &format!("_locales/{locale}/messages.json"))
        .and_then(|p| json(&p, 1024 * 1024))
        .and_then(|m| {
            let (_, entry) = m
                .as_object()?
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(token))?;
            entry["message"].as_str().map(String::from)
        })
        .unwrap_or_default()
}
pub fn label(text: &str) -> String {
    text.lines()
        .next()
        .unwrap_or_default()
        .trim()
        .to_lowercase()
}
fn find(roots: HashSet<PathBuf>, wanted: &[String]) -> Icons {
    let mut images = HashMap::new();
    let mut unique = HashSet::new();
    for root in roots.into_iter().take(256) {
        let Some(manifest) = local(&root, "manifest.json").and_then(|p| json(&p, 1024 * 1024))
        else {
            continue;
        };
        let action = manifest
            .get("action")
            .unwrap_or(&manifest["browser_action"]);
        let names = [
            &action["default_title"],
            &manifest["name"],
            &manifest["short_name"],
        ]
        .into_iter()
        .filter_map(Value::as_str)
        .map(|s| label(&title(&manifest, &root, s)))
        .filter(|s| !s.is_empty() && wanted.contains(s))
        .collect::<HashSet<_>>();
        if names.is_empty() {
            continue;
        }
        let icon =
            artwork(&root, &action["default_icon"]).or_else(|| artwork(&root, &manifest["icons"]));
        for key in names {
            if !unique.insert(key.clone()) {
                images.remove(&key);
            } else if let Some(icon) = &icon {
                images.insert(key, icon.clone());
            }
        }
    }
    images
}

#[cfg(any(test, not(target_os = "macos")))]
fn unpacked(folder: &str) -> Option<PathBuf> {
    let path = Path::new(folder);
    if !path.is_absolute() || folder.len() > 4096 {
        return None;
    }
    #[cfg(windows)]
    {
        use std::path::Prefix;
        let Component::Prefix(prefix) = path.components().next()? else {
            return None;
        };
        if !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) {
            return None; // Never resolve UNC shares or device namespaces.
        }
    }
    let mut root = PathBuf::new();
    for part in path.components() {
        match part {
            Component::Prefix(_) | Component::RootDir => root.push(part),
            Component::Normal(name) => append(&mut root, name)?,
            _ => return None,
        }
    }
    root.file_name()?;
    Some(root)
}

#[cfg(any(test, not(target_os = "macos")))]
fn installed(profile: &Path, id: &str, entry: &Value) -> Option<PathBuf> {
    if id.len() != 32
        || !id.bytes().all(|b| (b'a'..=b'p').contains(&b))
        || entry.get("state").is_some_and(|state| state != 1)
    {
        return None;
    }
    match entry.get("disable_reasons") {
        None => {}
        Some(Value::Array(reasons)) if reasons.is_empty() => {}
        Some(value) if value == 0 => {}
        _ => return None,
    }
    let folder = entry["path"].as_str()?;
    match entry["location"].as_u64()? {
        1 => {
            let (owner, version) = folder.split_once(['/', '\\'])?;
            if owner != id || matches!(version, "" | "." | "..") || version.contains(['/', '\\']) {
                return None;
            }
            local(profile, &format!("Extensions/{id}/{version}"))
        }
        4 | 8 => unpacked(folder),
        _ => None,
    }
}

/// The desktop host launches Chromium as a child. Its own argv has no profile
/// information. Only resolve artwork for actions observed in the live browser.
#[cfg(any(test, not(target_os = "macos")))]
pub fn load_desktop(profile_root: &Path, wanted: Vec<String>) -> Icons {
    if wanted.is_empty() || unlinked(profile_root).is_none() {
        return Icons::new();
    }
    let mut roots = HashSet::new();
    if let Some(root) = local(profile_root, "CoveWorkspace") {
        roots.insert(root);
    }
    if let Some(profile) = local(profile_root, "Default") {
        let mut seen = HashSet::new();
        // A protected entry, even a disabled one, supersedes any stale copy.
        for filename in ["Secure Preferences", "Preferences"] {
            let Some(prefs) = local(&profile, filename).and_then(|p| json(&p, 16 * 1024 * 1024))
            else {
                continue;
            };
            let Some(items) = prefs["extensions"]["settings"].as_object() else {
                continue;
            };
            for (id, entry) in items.iter().take(512) {
                if seen.insert(id.clone())
                    && let Some(root) = installed(&profile, id, entry)
                {
                    roots.insert(root);
                }
            }
        }
    }
    find(roots, &wanted)
}

#[cfg(target_os = "macos")]
pub fn load(wanted: Vec<String>) -> Icons {
    let mut roots = HashSet::new();
    for arg in std::env::args_os().filter_map(|a| a.into_string().ok()) {
        if let Some(paths) = arg.strip_prefix("--load-extension=") {
            roots.extend(
                paths
                    .split(',')
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute()),
            );
        }
        if let Some(path) = arg.strip_prefix("--user-data-dir=") {
            let profile = Path::new(path).join("Default");
            let Some(settings) = json(&profile.join("Secure Preferences"), 16 * 1024 * 1024) else {
                continue;
            };
            let Some(items) = settings["extensions"]["settings"].as_object() else {
                continue;
            };
            for (id, entry) in items.iter().take(512) {
                let Some(folder) = entry["path"].as_str() else {
                    continue;
                };
                if entry["disable_reasons"]
                    .as_array()
                    .is_some_and(|a| !a.is_empty())
                {
                    continue;
                }
                match entry["location"].as_u64() {
                    Some(1)
                        if id.len() == 32
                            && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
                            && folder.starts_with(&format!("{id}/")) =>
                    {
                        if let Some(root) = local(&profile, &format!("Extensions/{folder}")) {
                            roots.insert(root);
                        }
                    }
                    Some(4 | 8) if Path::new(folder).is_absolute() => {
                        roots.insert(PathBuf::from(folder));
                    }
                    _ => {}
                }
            }
        }
    }
    find(roots, &wanted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;
    const FIRST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const SECOND: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    fn install(root: &Path, title: &str) {
        fs::create_dir_all(root).unwrap();
        fs::write(
            root.join("manifest.json"),
            json!({"action":{"default_title":title,"default_icon":"icon.png"}}).to_string(),
        )
        .unwrap();
        fs::write(root.join("icon.png"), include_bytes!("../art/boost.png")).unwrap();
    }
    #[test]
    fn desktop_uses_only_the_selected_profile_and_requested_actions() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().canonicalize().unwrap();
        let profile = data.join("Default");
        install(
            &profile.join("Extensions").join(FIRST).join("1.2_0"),
            "Reader",
        );
        let unpacked = data.join("An unpacked extension");
        install(&unpacked, "Notes");
        install(&data.join("CoveWorkspace"), "Tools");
        let requested = vec![
            label("Reader\nHas access to this site"),
            label("Notes"),
            label("Tools"),
        ];
        for (filename, separator) in [("Preferences", "/"), ("Secure Preferences", "\\")] {
            fs::write(profile.join(filename), json!({"extensions":{"settings":{
                (FIRST): {"location":1, "path":format!("{FIRST}{separator}1.2_0"), "disable_reasons":[]},
                (SECOND): {"location":4, "path":unpacked, "state":1}
            }}}).to_string()).unwrap();
            let icons = load_desktop(&data, requested.clone());
            assert!(requested.iter().all(|name| icons.contains_key(name)));
            assert_eq!(load_desktop(&data, vec![label("Reader")]).len(), 1);
            fs::remove_file(profile.join(filename)).unwrap();
        }
        assert!(load_desktop(&data.join("unrelated"), requested).is_empty());
    }
    #[test]
    fn desktop_ignores_disabled_and_misdirected_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().canonicalize().unwrap();
        let profile = data.join("Default");
        install(
            &profile.join("Extensions").join(FIRST).join("1_0"),
            "Reader",
        );
        let entry = json!({"location":1,"path":format!("{FIRST}/1_0")});
        fs::write(
            profile.join("Preferences"),
            json!({"extensions":{"settings":{(FIRST):entry}}}).to_string(),
        )
        .unwrap();
        for invalid in [
            json!({"state":0}),
            json!({"disable_reasons":[1]}),
            json!({"disable_reasons":2}),
            json!({"location":5}),
            json!({"path":format!("{FIRST}/../{FIRST}/1_0")}),
            json!({"path":format!("{SECOND}/1_0")}),
        ] {
            let mut updated = entry.clone();
            updated
                .as_object_mut()
                .unwrap()
                .extend(invalid.as_object().unwrap().clone());
            fs::write(
                profile.join("Secure Preferences"),
                json!({"extensions":{"settings":{(FIRST):updated}}}).to_string(),
            )
            .unwrap();
            assert!(load_desktop(&data, vec![label("Reader")]).is_empty());
        }
    }
    #[test]
    fn desktop_resolves_localized_command_line_actions() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().canonicalize().unwrap();
        let root = data.join("provided");
        let profile = data.join("Default");
        fs::create_dir(&profile).unwrap();
        install(&root, "Local");
        fs::create_dir_all(root.join("_locales/en")).unwrap();
        fs::write(
            root.join("_locales/en/messages.json"),
            r#"{"button":{"message":"Translate"}}"#,
        )
        .unwrap();
        fs::write(
            root.join("manifest.json"),
            json!({
                "default_locale":"en", "short_name":"Translator",
                "browser_action":{"default_title":"__MSG_Button__", "default_icon":"icon.png"}
            })
            .to_string(),
        )
        .unwrap();
        let prefs = json!({"extensions":{"settings":{(FIRST):{"location":8,"path":root}}}});
        fs::write(profile.join("Preferences"), prefs.to_string()).unwrap();
        let icons = load_desktop(
            &data,
            vec![label("Translate\r\nAccess"), label("Translator")],
        );
        assert!(Arc::ptr_eq(&icons["translate"], &icons["translator"]));
    }
    #[cfg(unix)]
    #[test]
    fn desktop_rejects_linked_folders_in_unpacked_and_profile_paths() {
        use std::os::unix::fs::symlink;
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().canonicalize().unwrap();
        let root = data.join("other");
        install(&root.join("provided"), "Linked");
        symlink(&root, data.join("link")).unwrap();
        let folder = data.join("link/provided");
        assert!(unpacked(folder.to_str().unwrap()).is_none());
        symlink(root.join("provided"), data.join("CoveWorkspace")).unwrap();
        assert!(load_desktop(&data, vec![label("Linked")]).is_empty());
    }
    #[cfg(windows)]
    #[test]
    fn desktop_rejects_network_and_device_paths() {
        for path in [
            r"\\server\share\folder",
            r"\\?\UNC\server\share",
            r"\\.\pipe\name",
            r"C:folder",
        ] {
            assert!(unpacked(path).is_none());
        }
    }
    #[test]
    fn artwork_is_local_bounded_and_unambiguous() {
        let tmp = tempfile::tempdir().unwrap();
        let mut roots = HashSet::new();
        let art = include_bytes!("../art/boost.png");
        for i in 0..2 {
            let root = tmp.path().join(i.to_string());
            fs::create_dir(&root).unwrap();
            fs::write(root.join("manifest.json"),json!({"action":{"default_title":"Read article","default_icon":{"16":"missing","32":"icon.png"}}}).to_string()).unwrap();
            fs::write(root.join("icon.png"), art).unwrap();
            roots.insert(root.clone());
            let key = label("Read article\nAccess");
            assert_eq!(
                find(roots.clone(), std::slice::from_ref(&key)).contains_key(&key),
                i == 0
            );
            assert!(artwork(&root, &json!("../0/icon.png")).is_none());
            assert!(artwork(&root, &json!(root.join("icon.png"))).is_none());
            #[cfg(unix)]
            std::os::unix::fs::symlink(root.join("icon.png"), root.join("link.png")).unwrap();
            assert!(artwork(&root, &json!("link.png")).is_none());
            fs::write(root.join("large.png"), vec![0u8; 512 * 1024 + 1]).unwrap();
            assert!(artwork(&root, &json!("large.png")).is_none());
        }
    }
}
