// Native command bar. The highlighted item is shared by pointer and keyboard activation.
struct Choice(&'static str, String, String, Value);
impl Panel {
    fn choices(&self, f: &Form) -> Vec<Choice> {
        let query = input(f, 0).to_lowercase();
        let mut out = vec![];
        let here = self.here();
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
    fn editing_text(&self, i: usize) -> String {
        let mut value = self.fields[i].1.clone();
        if self.active == i && !self.selected {
            let cursor = self.cursor.unwrap_or(value.len());
            value.insert(cursor, '▏');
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
        let start = if self.selected { 0 } else { pos };
        let end = if self.selected { value.len() } else { pos };
        let mut keep = start;
        if mods != 32 && matches!(k, "\u{f702}" | "\u{f703}") {
            keep = if k == "\u{f702}" {
                if self.selected || mods & 1 != 0 {
                    0
                } else {
                    prev
                }
            } else if self.selected || mods & 1 != 0 {
                value.len()
            } else {
                next
            };
        } else if mods != 32 && matches!(k, "\u{7f}" | "\u{8}" | "\u{f728}") {
            if k == "\u{f728}" {
                value.replace_range(start..end.max(next), "")
            } else {
                keep = start.min(prev);
                value.replace_range(keep..end, "")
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
    }
}
