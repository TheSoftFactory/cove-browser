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
fn local(root: &Path, file: &str) -> Option<PathBuf> {
    if file.is_empty() || file.len() > 1024 {
        return None;
    }
    let mut path = root.to_owned();
    for part in Path::new(file).components() {
        let Component::Normal(part) = part else {
            return None;
        };
        path.push(part);
        if path.symlink_metadata().ok()?.is_symlink() {
            return None;
        }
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
        .and_then(|m| m[token]["message"].as_str().map(String::from))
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
        let Some(manifest) = json(&root.join("manifest.json"), 1024 * 1024) else {
            continue;
        };
        let action = &manifest["action"];
        let names = [&action["default_title"], &manifest["name"]]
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
