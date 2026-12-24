//! Interpret exports as data. Neither markup nor links are executed during import.
use crate::model::*;
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use std::collections::HashMap;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Kind {
    Favorite,
    #[default]
    Pinned,
    Today,
}
#[derive(Default, Debug)]
struct Group {
    space: String,
    folder: String,
    kind: Kind,
}
#[derive(Debug)]
struct Link {
    space: String,
    folder: String,
    kind: Kind,
    title: String,
    url: String,
}
#[derive(Default)]
pub struct Import {
    links: Vec<Link>,
    skipped: usize,
}

fn clean(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || "*_#:".contains(c))
}
fn category(s: &str) -> Option<Kind> {
    let s = s
        .trim_start_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    match s.as_str() {
        "favorites" | "favourites" | "favorite tabs" | "top apps" => Some(Kind::Favorite),
        "pinned tabs"
        | "pinned"
        | "pins"
        | "folders"
        | "pins and folders"
        | "pinned tabs and folders" => Some(Kind::Pinned),
        "unpinned tabs" | "unpinned" | "today" | "today tabs" | "tabs" | "other tabs"
        | "other sidebar tabs" | "open tabs" | "recent tabs" => Some(Kind::Today),
        _ => None,
    }
}
impl Import {
    fn add(&mut self, g: &Group, title: &str, url: &str) {
        let Some(url) = web(url.trim()).filter(|u| !crate::security::transient(u)) else {
            self.skipped += 1;
            return;
        };
        self.links.push(Link {
            space: g.space.clone(),
            folder: g.folder.clone(),
            kind: g.kind,
            title: label(title),
            url,
        });
    }
    pub fn parse(raw: &str, html: bool) -> Result<Self, String> {
        let mut out = Self::default();
        if html {
            out.html(raw)
        } else {
            out.markdown(raw.trim_start_matches('\u{feff}'))
        }
        if out.links.is_empty() {
            return Err("No usable HTTP or HTTPS links found in that file.".into());
        }
        if out.links.len() > 20000 {
            return Err("Choose a smaller export with up to 20,000 links.".into());
        }
        Ok(out)
    }
    pub fn preview(&self) -> String {
        let mut names = vec![];
        for l in &self.links {
            if l.kind != Kind::Favorite && !names.contains(&l.space.as_str()) {
                names.push(l.space.as_str());
            }
        }
        let fav = self
            .links
            .iter()
            .filter(|l| l.kind == Kind::Favorite)
            .count();
        format!(
            "{} links · {} shared favorites · {} skipped\n{}\n\nThis adds new Spaces and keeps existing tabs. Matching favorites are merged. No sites will open.",
            self.links.len(),
            fav,
            self.skipped,
            names.join(" · ")
        )
    }
    pub fn apply(self, s: &mut Session) -> usize {
        let mut spaces = HashMap::new();
        let mut folders = HashMap::new();
        let mut count = 0;
        for l in self.links {
            let fav = l.kind == Kind::Favorite;
            if fav
                && let Some(t) = s
                    .tabs
                    .iter_mut()
                    .find(|t| t.space == 0 && t.pin.as_ref() == Some(&l.url))
            {
                if !l.title.is_empty() {
                    t.name = l.title;
                }
                continue;
            }
            let space = if fav {
                0
            } else {
                *spaces
                    .entry(l.space.clone())
                    .or_insert_with(|| s.add_space(&l.space, s.spaces.len() % 6))
            };
            let folder = if fav || l.folder.is_empty() {
                0
            } else {
                *folders
                    .entry((space, l.folder.clone()))
                    .or_insert_with(|| s.add_folder(space, &l.folder))
            };
            s.insert(
                space,
                &l.title,
                &l.url,
                folder,
                folder != 0 || l.kind != Kind::Today,
            );
            count += 1;
        }
        if let Some(id) = spaces.values().min() {
            s.switch(*id);
        }
        s.hint = false;
        s.sidebar = true;
        count
    }
    fn markdown(&mut self, raw: &str) {
        let mut g = Group {
            space: "Imported".into(),
            ..Default::default()
        };
        // Some exports include a dated document title one level above Spaces.
        let mut space_level = 0;
        let mut path: Vec<(usize, String)> = vec![];
        for line in raw.lines() {
            let text = line.trim();
            if text.is_empty() {
                continue;
            }
            let level = text.bytes().take_while(|b| *b == b'#').count();
            let indent = line
                .chars()
                .take_while(|c| c.is_whitespace())
                .map(|c| if c == '\t' { 4 } else { 1 })
                .sum::<usize>();
            let nested = 100 + indent;
            path.retain(|(depth, _)| *depth < if level > 0 { level } else { nested });
            let item = text.trim_start_matches(['-', '*', '+', '•', ' ']);
            let title = clean(item);
            let mut link = None;
            let mut found = false;
            for event in Parser::new(item) {
                match event {
                    Event::Start(Tag::Link { dest_url, .. }) => {
                        link = Some((dest_url.to_string(), String::new()))
                    }
                    Event::Text(t) | Event::Code(t) => {
                        if let Some((_, ref mut name)) = link {
                            name.push_str(&t);
                        }
                    }
                    Event::End(TagEnd::Link) => {
                        if let Some((url, name)) = link.take() {
                            g.folder = folder_path(&path);
                            self.add(&g, &name, &url);
                            found = true;
                        }
                    }
                    _ => {}
                }
            }
            if found {
                continue;
            }
            if let Some((pos, _)) = text.match_indices("http").find(|(i, _)| {
                text[*i..].starts_with("https://") || text[*i..].starts_with("http://")
            }) {
                let url = text[pos..]
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .trim_end_matches(['>', ']', ',']);
                g.folder = folder_path(&path);
                self.add(
                    &g,
                    clean(text[..pos].trim_matches(['-', ':', '<', ' '])),
                    url,
                );
                continue;
            }
            if title.is_empty() {
                continue;
            }
            if let Some(k) = category(title) {
                g.kind = k;
                path.clear();
                continue;
            }
            if title.to_lowercase().starts_with("arc data export")
                || matches!(
                    title.to_lowercase().as_str(),
                    "arc data export"
                        | "arc export"
                        | "spaces"
                        | "arc spaces"
                        | "arc tabs"
                        | "spaces and tabs"
                )
            {
                continue;
            }
            let explicit = title
                .trim_start_matches(|c: char| !c.is_alphanumeric())
                .strip_prefix("Space:")
                .or_else(|| title.strip_prefix("Space -"));
            if explicit.is_some()
                || level > 0
                    && (space_level == 0 || level <= space_level)
                    && !title.starts_with("Folder:")
            {
                g.space = label(explicit.unwrap_or(title));
                space_level = level.max(1);
                g.kind = Kind::Pinned;
                path.clear();
            } else if level > 0 || item != text || text.ends_with(':') || text.starts_with("**") {
                let depth = if level > 0 {
                    level
                } else if item != text {
                    nested
                } else {
                    90
                };
                path.retain(|(d, _)| *d < depth);
                path.push((depth, label(title.strip_prefix("Folder:").unwrap_or(title))));
                g.kind = Kind::Pinned;
            }
        }
    }
    fn html(&mut self, raw: &str) {
        use quick_xml::{Reader, events::Event as E};
        let mut r = Reader::from_str(raw);
        r.config_mut().check_end_names = false;
        r.config_mut().allow_unmatched_ends = true;
        let mut g = Group {
            space: "Bookmarks".into(),
            ..Group::default()
        };
        let mut path = Vec::new();
        let mut pending = String::new();
        let mut start = 0;
        let mut href = None;
        loop {
            let end = r.buffer_position() as usize;
            match r.read_event() {
                Ok(E::Start(t)) if t.name().as_ref().eq_ignore_ascii_case(b"a") => {
                    start = r.buffer_position() as usize;
                    href = t
                        .attributes()
                        .with_checks(false)
                        .flatten()
                        .find(|a| a.key.as_ref().eq_ignore_ascii_case(b"href"))
                        .map(|a| {
                            html_escape::decode_html_entities(&String::from_utf8_lossy(&a.value))
                                .into_owned()
                        });
                }
                Ok(E::Start(t)) if t.name().as_ref().eq_ignore_ascii_case(b"h3") => {
                    start = r.buffer_position() as usize
                }
                Ok(E::Start(t)) if t.name().as_ref().eq_ignore_ascii_case(b"dl") => {
                    path.push(std::mem::take(&mut pending))
                }
                Ok(E::End(t)) if t.name().as_ref().eq_ignore_ascii_case(b"dl") => {
                    path.pop();
                }
                Ok(E::End(t)) if t.name().as_ref().eq_ignore_ascii_case(b"h3") => {
                    pending = label(&html_escape::decode_html_entities(
                        raw.get(start..end).unwrap_or(""),
                    ))
                }
                Ok(E::End(t)) if t.name().as_ref().eq_ignore_ascii_case(b"a") => {
                    if let Some(url) = href.take() {
                        g.folder = label(
                            &path
                                .iter()
                                .filter(|s| !s.is_empty())
                                .cloned()
                                .collect::<Vec<_>>()
                                .join(" / "),
                        );
                        self.add(
                            &g,
                            &html_escape::decode_html_entities(raw.get(start..end).unwrap_or("")),
                            &url,
                        );
                    }
                }
                Err(_) | Ok(E::Eof) => break,
                _ => {}
            }
        }
    }
}
fn folder_path(path: &[(usize, String)]) -> String {
    label(
        &path
            .iter()
            .map(|(_, s)| s.as_str())
            .collect::<Vec<_>>()
            .join(" / "),
    )
}
fn md(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\\', "\\\\")
        .replace('[', "\\[")
        .replace(']', "\\]")
}
pub fn export(s: &Session) -> String {
    let s = s.durable();
    let mut out = String::from("# Spaces and tabs\n\n## Favorites\n");
    let add = |out: &mut String, t: &Tab| {
        let url = t.pin.as_deref().unwrap_or(&t.url);
        out.push_str(&format!("- [{}](<{}>)\n", md(t.title()), url));
    };
    for t in &s.tabs {
        if t.space == 0 {
            add(&mut out, t);
        }
    }
    for space in &s.spaces {
        out.push_str(&format!(
            "\n## Space: {}\n\n### Pinned tabs\n",
            md(&space.name)
        ));
        for t in &s.tabs {
            if t.space == space.id && t.pin.is_some() && t.folder == 0 {
                add(&mut out, t);
            }
        }
        for f in &space.folders {
            out.push_str(&format!("\n#### Folder: {}\n", md(&f.name)));
            for t in &s.tabs {
                if t.folder == f.id {
                    add(&mut out, t);
                }
            }
        }
        out.push_str("\n### Today\n");
        for t in &s.tabs {
            if t.space == space.id && t.pin.is_none() {
                add(&mut out, t);
            }
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn import_skips_callback_and_exports_plain_labels() {
        let input = "# Spaces\n## Home\n### Today\n- [Sign in](https://example.org/cb?code=fixture)\n- [News](https://example.org/news)";
        let reader = Import::parse(input, false).unwrap();
        assert_eq!(reader.skipped, 1);
        let mut s = Session::default();
        s.spaces[0].name = "<Home> & Work".into();
        s.tabs[0].name = "<Saved>".into();
        let saved = export(&s);
        assert!(!saved.contains("<Home>") && !saved.contains("<Saved>"));
        assert!(saved.contains("&lt;Saved&gt;"));
    }
    #[test]
    fn parse_arc_like() {
        let p=Import::parse("# Arc Data Export\n## Home\n### Favorites\n- [News](https://news.test)\n### Pinned Tabs\n- Recipes\n  - [Pasta](https://food.test/(pasta))\n- [Ignore](javascript:alert(1))\n## Studio\n### Today\n- [Drawing](https://paint.test)",false).unwrap();
        assert_eq!(p.skipped, 1);
        assert_eq!(p.links.len(), 3);
        assert_eq!(p.links[0].kind, Kind::Favorite);
        assert_eq!(p.links[1].folder, "Recipes");
        assert_eq!(p.links[2].space, "Studio");
        let mut s = Session::default();
        p.apply(&mut s);
        assert!(s.validate());
        assert_eq!(s.active(), 0);
    }
    #[test]
    fn export_reimport() {
        let s = Session::default();
        let p = Import::parse(&export(&s), false).unwrap();
        assert_eq!(p.links.len(), s.tabs.len());
        assert_eq!(p.links[4].space, "Personal");
        assert_eq!(p.links.last().unwrap().folder, "Reading List");
    }
    #[test]
    fn dated_export_and_nested_folders() {
        let batch=Import::parse("# Arc Data Export – December 2026\n## Work\n### Pinned Tabs\n- Research\n  - Papers\n    - [A](https://example.com/)\n## Personal\n### Today\n- <https://example.org/>", false).unwrap();
        assert_eq!(batch.links[0].space, "Work");
        assert_eq!(batch.links[0].folder, "Research / Papers");
        assert_eq!(batch.links[1].space, "Personal");
    }
    #[test]
    fn reject_non_web_bookmarks() {
        assert!(
            Import::parse(
                "- [Hidden](file:///test)\n- [Data](data:text/plain,hi)",
                false
            )
            .is_err()
        );
    }
    #[test]
    fn bookmarks() {
        let p=Import::parse("<!DOCTYPE NETSCAPE-Bookmark-file-1><DL><p><DT><H3>A &amp; B</H3><DL><p><DT><A HREF=\"https://a.org/?a&amp;b\">Foo</A></DL></DL>",true).unwrap();
        assert_eq!(p.links[0].folder, "A & B");
        assert_eq!(p.links[0].url, "https://a.org/?a&b");
    }
}
