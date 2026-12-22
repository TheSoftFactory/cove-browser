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
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .h(px(52.))
            .flex_none()
            .px(px(12.))
            .child(icon("search", 20.));
        let text = self.editor(p, f, 0, false, "Search or enter URL", 18.);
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
