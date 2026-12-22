// Native command bar. The highlighted item is shared by pointer and keyboard activation.
struct Choice(&'static str, String, String, Value);
impl Panel {
    fn choices(&self, f: &Form) -> Vec<Choice> {
        let query = input(f, 0).to_lowercase();
        let mut out = vec![];
        let here = self.here();
        if self.window_only() {
            let title = if query.is_empty() {
                "New tab".to_owned()
            } else {
                format!("Open or search for “{}”", clean(&input(f, 0)))
            };
            return vec![Choice("search", title, "Return".into(), command("submit"))];
        }
        if !query.starts_with('>') {
            out.push(if query.is_empty() {
                Choice(
                    "cove",
                    "Start Page".into(),
                    "New tab".into(),
                    browser("new", here),
                )
            } else {
                Choice(
                    "search",
                    format!("Open or search for “{}”", clean(&input(f, 0))),
                    "Return".into(),
                    command("submit"),
                )
            });
            for t in list(&self.s()["tabs"])
                .iter()
                .filter(|t| {
                    label(t).to_lowercase().contains(&query)
                        || name(&t["url"]).to_lowercase().contains(&query)
                })
                .take(5)
            {
                out.push(Choice(
                    favicon(t),
                    label(t),
                    if t["space"] == 0 {
                        "Favorite"
                    } else if t["pin"].is_string() {
                        "Pinned"
                    } else {
                        "Tab"
                    }
                    .into(),
                    json!({"op":"select","id":t["id"]}),
                ));
            }
        }
        for (key, word, next) in [
            ("tools", "Workspace tools", page("tools")),
            ("little", "Little Cove", nav("little", "")),
            ("open", "Peek", nav("peek", "")),
            ("tools", "Extensions", page("extensions")),
            ("boost", "Boosts", page("boosts")),
            ("home", "Manage Spaces", page("spaces")),
            ("archive", "Archive", page("archive")),
            ("lock", "New private window", browser("private", here)),
            ("boards", "Easels", page("boards")),
            ("traffic", "Air Traffic Control", page("traffic")),
            ("sliders", "Preferences", page("prefs")),
            ("split", "Toggle split view", browser("split", here)),
            ("import", "Import links", command("import")),
        ] {
            if word
                .to_lowercase()
                .contains(query.trim_start_matches('>').trim())
            {
                out.push(Choice(key, word.into(), "Action".into(), next));
            }
        }
        out.truncate(9);
        out
    }
}
impl Ui<'_, '_> {
    fn palette(&self, p: &Panel, f: &Form) -> Vec<AnyElement> {
        let raw = &f.fields[0].1;
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .h(px(52.))
            .flex_none()
            .px(px(12.))
            .child(icon("search", 20.));
        let mut text = div().flex_1().min_w_0().truncate().text_size(px(18.));
        if raw.is_empty() {
            text = text.text_color(rgb(MUTED)).child("Search or enter URL");
        } else {
            text = text
                .when(f.selected, |s| s.bg(rgb(HOVER)))
                .child(f.editing_text(0));
        }
        row = row.child(text).child(self.glyph("x", command("cancel")));
        let mut result = vec![row.into_any_element()];
        for (i, Choice(key, title, tag, msg)) in p.choices(f).into_iter().enumerate() {
            result.push(
                self.control(msg)
                    .flex_none()
                    .h(px(37.))
                    .gap(px(10.))
                    .px(px(11.))
                    .when(i == f.choice, |s| s.bg(rgb(0xe6e4f7)))
                    .hover(|s| s.bg(rgb(0xe6e4f7)))
                    .child(icon(key, 16.))
                    .child(div().min_w_0().flex_1().truncate().child(title))
                    .child(div().text_size(px(12.)).text_color(rgb(MUTED)).child(tag))
                    .into_any_element(),
            );
        }
        result
    }
}
impl Form {
    fn selection(&self) -> std::ops::Range<usize> {
        let len = self.fields[self.active].1.len();
        if self.selected {
            return 0..len;
        }
        let pos = self.cursor.unwrap_or(len);
        let start = self.anchor.unwrap_or(pos);
        start.min(pos)..start.max(pos)
    }
    fn editing_text(&self, i: usize) -> String {
        let mut value = self.fields[i].1.clone();
        if self.active == i && !self.selected {
            let cursor = self.cursor.unwrap_or(value.len());
            let selection = self.selection();
            if selection.is_empty() {
                value.insert(cursor, '▏');
            } else {
                value.insert(selection.end, '▏');
                value.insert(selection.start, '▕');
            }
            if self.msg["op"] == "navigate" {
                let start = value[..cursor]
                    .char_indices()
                    .rev()
                    .nth(43)
                    .map_or(0, |(n, _)| n);
                value = value[start..].into()
            }
        }
        value
    }
    fn edit(&mut self, k: &str, mods: u32) {
        if self.fields.len() <= self.active {
            return;
        }
        let range = self.selection();
        let Some((_, value)) = self.fields.get_mut(self.active) else {
            return;
        };
        let pos = self.cursor.unwrap_or(value.len());
        let prev = value[..pos]
            .char_indices()
            .next_back()
            .map_or(0, |(n, _)| n);
        let next = value[pos..]
            .chars()
            .next()
            .map_or(pos, |ch| pos + ch.len_utf8());
        let start = range.start;
        let end = range.end;
        let mut keep = start;
        if mods != 32 && matches!(k, "\u{f702}" | "\u{f703}") {
            let left = k == "\u{f702}";
            let extend = mods & 2 != 0;
            let destination = if mods & 1 != 0 {
                if left { 0 } else { value.len() }
            } else if !extend && start != end {
                if left { start } else { end }
            } else if mods & 4 != 0 {
                let word = |ch: char| ch.is_alphanumeric() || ch == '_';
                if left {
                    let begin = value[..pos].trim_end_matches(|c: char| !word(c));
                    begin.trim_end_matches(word).len()
                } else {
                    let end = value[pos..].trim_start_matches(|c: char| !word(c));
                    value.len() - end.trim_start_matches(word).len()
                }
            } else if left {
                prev
            } else {
                next
            };
            self.anchor = extend.then_some(self.anchor.unwrap_or(pos));
            self.cursor = Some(destination);
            self.selected = false;
            self.choice = 0;
            return;
        } else if mods != 32 && matches!(k, "\u{7f}" | "\u{8}" | "\u{f728}") {
            if start != end {
                value.replace_range(start..end, "");
            } else if k == "\u{f728}" {
                value.replace_range(pos..next, "");
            } else {
                keep = prev;
                value.replace_range(prev..pos, "");
            }
        } else if mods == 32
            || (!k.is_empty()
                && k.chars()
                    .all(|ch| !ch.is_control() && !(0xf700..=0xf8ff).contains(&(ch as u32))))
        {
            if value.len() - (end - start) + k.len() > 48000 {
                return;
            }
            value.replace_range(start..end, k);
            keep += k.len();
        } else {
            return;
        }
        self.choice = 0;
        self.selected = false;
        self.cursor = Some(keep);
        self.anchor = None;
    }
}

#[cfg(test)]
mod editing_tests {
    use super::*;
    #[test]
    fn selection_replaces_unicode_and_option_skips_words() {
        let mut f = Form {
            fields: vec![("URL".into(), "example.net/海".into())],
            ..Default::default()
        };
        f.edit("\u{f702}", 2);
        assert_eq!(&f.fields[0].1[f.selection()], "海");
        f.edit("sailing", 32);
        assert_eq!(&f.fields[0].1, "example.net/sailing");
        f.edit("\u{f702}", 6);
        assert_eq!(&f.fields[0].1[f.selection()], "sailing");
        f.edit("\u{7f}", 0);
        assert_eq!(&f.fields[0].1, "example.net/");
    }
}
