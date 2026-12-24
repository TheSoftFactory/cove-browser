// All toolbar widgets are GPUI controls. The host resolves native actions
// against the current browser frame at the time of the click.
fn native(action: &str) -> Value {
    json!({"op":"toolbar","action":action})
}
fn pinned_action(i: usize, title: &Value) -> Value {
    json!({"op":"toolbar","action":"pinned","index":i,"label":title})
}
fn display_address(raw: &str) -> (String, String) {
    let Ok(u) = url::Url::parse(raw) else {
        return (String::new(), String::new());
    };
    if !u.username().is_empty() || u.password().is_some() {
        return ("Address with credentials".into(), String::new());
    }
    match u.scheme() {
        "https" | "http" if u.has_host() => {
            let origin = u.origin().ascii_serialization();
            let short = if crate::security::transient(raw) {
                origin.clone()
            } else {
                u.to_string()
            };
            (origin, short)
        }
        "chrome"
            if u.host_str()
                .is_some_and(|s| s.starts_with("newtab") || s.starts_with("new-tab-page")) =>
        {
            (String::new(), String::new())
        }
        "chrome" | "chrome-extension" => (
            format!("{}://{}", u.scheme(), u.host_str().unwrap_or_default()),
            String::new(),
        ),
        "file" => ("Local file".into(), String::new()),
        _ => ("Other document".into(), String::new()),
    }
}
impl Panel {
    fn action_icon(&self, title: &Value) -> gpui::Img {
        self.icons
            .get(&crate::extensions::label(name(title)))
            .map_or_else(
                || icon("tools", 16.),
                |art| gpui::img(art.clone()).size(px(18.)).flex_none(),
            )
    }
    fn address(&self) -> (String, String) {
        if self.home() {
            return Default::default();
        }
        let raw = name(&self.browser["url"]);
        #[cfg(not(target_os = "macos"))]
        {
            // A regular tab has an authenticated, unelided address. Chromium
            // may elide the scheme or expose text being typed in the omnibox.
            if self.win != 0 {
                if let Some(origin) = self.here()["origin"].as_str() {
                    return (display_address(origin).0, String::new());
                }
                if let Some(url) = self.here()["url"].as_str().filter(|s| !s.is_empty()) {
                    return display_address(url);
                }
            }
            if !raw.is_empty()
                && !raw.contains("://")
                && !raw.contains(char::is_whitespace)
                && let Ok(parsed) = url::Url::parse(&format!("https://{raw}"))
                && parsed.username().is_empty()
                && parsed.password().is_none()
                && parsed
                    .host_str()
                    .is_some_and(|h| h.contains('.') || h == "localhost" || h.starts_with('['))
            {
                // Preserve a missing scheme. Never assert HTTPS for local tabs.
                let host = parsed.origin().ascii_serialization();
                return (host.trim_start_matches("https://").into(), String::new());
            }
        }
        if raw.is_empty() && self.win != 0 {
            return display_address(name(&self.here()["url"]));
        }
        display_address(raw)
    }
    fn window_only(&self) -> bool {
        self.win == 0
    }
    fn local_visit(&mut self, m: &Value) {
        let text = name(&m["text"]);
        if text.is_empty() {
            crate::menu(self.id, 1);
            self.go("tabs");
            return;
        }
        match crate::model::resolve(text, name(&self.s()["engine"])) {
            Ok(url) => {
                self.toolbar_action =
                    Some(json!({"action":"visit","url":url,"new":m["mode"]=="new"}));
                self.go("tabs")
            }
            Err(e) => self.notice = e.to_string(),
        }
    }
}
impl Ui<'_, '_> {
    fn local_rows(&self, p: &Panel) -> Vec<AnyElement> {
        let caption = if p.browser["private"] == true {
            "Private window"
        } else {
            "Window tabs"
        };
        let mut rows = vec![
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .mx(px(8.))
                .h(px(35.))
                .flex_none()
                .font_weight(FontWeight::SEMIBOLD)
                .child(icon("lock", 16.))
                .child(caption)
                .into_any_element(),
            self.note("These tabs stay out of your workspace."),
            self.control(nav("new", ""))
                .px(px(10.))
                .flex_none()
                .h(px(36.))
                .gap(px(10.))
                .child(icon("plus", 16.))
                .child("New Tab")
                .into_any_element(),
        ];
        for (i, t) in list(&p.browser["tabs"]).iter().enumerate() {
            let active = t["active"] == true;
            rows.push(
                self.control(
                    json!({"op":"toolbar","action":"activate","index":i,"label":t["title"]}),
                )
                .px(px(9.))
                .flex_none()
                .h(px(36.))
                .gap(px(9.))
                .when(active, |s| s.bg(rgba(0xffffffdc)).shadow_sm())
                .child(icon("globe", 16.))
                .child(
                    div().min_w_0().flex_1().truncate().child(
                        label(t)
                            .split(" - Memory usage - ")
                            .next()
                            .unwrap_or("Tab")
                            .to_owned(),
                    ),
                )
                .when(active, |s| {
                    s.child(self.glyph("x", json!({"op":"menu","id":3})))
                })
                .into_any_element(),
            );
        }
        rows
    }
    fn page_tools(&self, p: &Panel) -> AnyElement {
        let here = p.here();
        let tab = p.tab(num(&here["local"]));
        let zoom = num(&tab["zoom"]).max(30);
        let roomy = p.frame[2] - p.width > 585;
        let tool = |key, caption: &'static str, msg| {
            self.control(msg)
                .gap(px(6.))
                .h(px(27.))
                .px(px(7.))
                .child(icon(key, 14.))
                .child(caption)
        };
        div()
            .h(px(p.footer as f32))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(4.))
            .pr(px(8.))
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(MUTED))
            .overflow_hidden()
            .child(tool("search", "Find", json!({"op":"menu","id":7})))
            .when(!cfg!(target_os = "macos") && roomy, |s| {
                s.child(tool("little", "Full screen", json!({"op":"menu","id":12})))
            })
            .when(p.win != 0 && roomy, |s| {
                s.child(tool("little", "Peek", nav("peek", ""))).child(tool(
                    "boost",
                    "Boosts",
                    page("boosts"),
                ))
            })
            .when(here["split"] == true, |s| {
                s.child(tool("split", "End split", browser("split", here)))
            })
            .child(div().flex_1())
            .when(!tab.is_null(), |s| {
                s.child(self.glyph(
                    "minus",
                    json!({"op":"zoom","id":here["local"],"value":zoom.saturating_sub(10)}),
                ))
                .child(self.b(
                    format!("{zoom}%"),
                    json!({"op":"zoom","id":here["local"],"value":100}),
                ))
                .child(self.glyph(
                    "plus",
                    json!({"op":"zoom","id":here["local"],"value":zoom+10}),
                ))
            })
            .when(tab.is_null(), |s| {
                s.child(tool("back", "Previous", json!({"op":"menu","id":9})))
                    .child(tool("forward", "Next", json!({"op":"menu","id":10})))
            })
            .into_any_element()
    }
    fn toolbar(&self, p: &Panel) -> AnyElement {
        let (origin, url) = p.address();
        let local = p.window_only();
        let here = p.here();
        let tab = p.tab(num(&here["local"]));
        let side = p.width > 0;
        let width = p.frame[2] - p.width;
        let roomy = width > 610;
        let mut bar = div()
            .flex()
            .items_center()
            .flex_none()
            .gap(px(3.))
            .h(px(45.))
            .pr(px(10.))
            .w_full()
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .overflow_hidden();
        if !side {
            bar = bar
                .pl(px(86.))
                .child(self.glyph("side", json!({"op":"menu","id":11})));
            if width > 530 {
                for (key, i) in [("back", 5), ("forward", 6), ("reload", 4)] {
                    bar = bar.child(self.glyph(key, json!({"op":"menu","id":i})))
                }
            }
        }
        if p.browser["private"] == true && width > 450 {
            bar = bar.child(
                div()
                    .flex_none()
                    .rounded(px(9.))
                    .bg(rgb(0x413960))
                    .text_color(rgb(0xffffff))
                    .px(px(9.))
                    .py(px(5.))
                    .child("Private"),
            )
        }
        let available = p.browser["site"] == true;
        let identity = if origin.is_empty() {
            "Search or enter URL".into()
        } else {
            origin
        };
        let path = url
            .strip_prefix(&identity)
            .filter(|s| *s != "/")
            .unwrap_or("");
        let address = div()
            .flex()
            .items_center()
            .flex_1()
            .min_w_0()
            .h(px(31.))
            .rounded(px(10.))
            .bg(rgba(0xffffff75))
            .border_1()
            .border_color(rgba(0xffffff66))
            .child(self.glyph(
                if available { "sliders" } else { "globe" },
                if available {
                    native("site")
                } else {
                    nav("address", &url)
                },
            ))
            .child(
                self.control(nav("address", &url))
                    .cursor_text()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .pr(px(9.))
                    .overflow_hidden()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .flex_shrink_0()
                            .max_w_full()
                            .child(identity),
                    )
                    .when(!path.is_empty(), |s| {
                        s.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(rgb(MUTED))
                                .child(clean(path)),
                        )
                    }),
            )
            .when(!url.is_empty() && roomy, |s| {
                s.child(self.glyph("copy", json!({"op":"copy","text":url})))
            });
        bar = bar.child(address);
        if here["peek"] == true {
            bar = bar
                .child(self.b("Open tab", browser("keepPeek", here)))
                .when(roomy, |s| {
                    s.child(self.b("Keep split", browser("keepSplit", here)))
                })
                .child(self.glyph("x", browser("close", here)));
        } else if !local && roomy {
            if !tab.is_null() {
                bar = bar.child(self.glyph(
                    if tab["pin"].is_string() {
                        "check"
                    } else {
                        "pin"
                    },
                    json!({"op":"pin","id":here["local"]}),
                ));
            }
            bar = bar.child(self.glyph("split", browser("split", here)));
        }
        let slots = ((width - 470).max(0) as usize / 96).min(5);
        for (i, title) in list(&p.browser["actions"]).iter().take(slots).enumerate() {
            bar = bar.child(
                self.control(pinned_action(i, title))
                    .size(px(27.))
                    .flex_none()
                    .justify_center()
                    .bg(rgba(0xffffff80))
                    .border_1()
                    .border_color(rgba(0xffffff50))
                    .child(p.action_icon(title)),
            );
        }
        if !cfg!(target_os = "macos") || p.browser["extensions"] == true || !local {
            bar = bar.child(
                self.control(if local && cfg!(target_os = "macos") {
                    native("extensions")
                } else {
                    page("extensions")
                })
                .h(px(30.))
                .flex_none()
                .px(px(7.))
                .gap(px(6.))
                .child(icon("tools", 16.))
                .when(roomy, |s| s.child("Extensions")),
            );
        }
        if p.browser["menu"] == true {
            bar = bar.child(self.glyph("more", native("menu")));
        }
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(bar)
            .when(p.home(), |s| s.child(self.start(p)))
            .when(!p.home(), |s| s.child(div().flex_1()))
            .when(!p.home() && p.footer > 25, |s| s.child(self.page_tools(p)))
            .into_any_element()
    }
}
#[cfg(test)]
mod toolbar_tests {
    use super::*;
    #[test]
    fn origins_are_explicit_and_not_page_text() {
        assert_eq!(
            display_address("https://bücher.example:8000/p").0,
            "https://xn--bcher-kva.example:8000"
        );
        assert_eq!(
            display_address("http://example.org").0,
            "http://example.org"
        );
        assert_eq!(display_address("https://lookalike.com@evil.test/").1, "");
        assert_eq!(display_address("data:text/html,https://example.org").1, "");
        assert_eq!(
            display_address("https://example.org/auth?code=secret").1,
            "https://example.org"
        );
    }
    #[test]
    fn private_address_never_opens_an_external_scheme() {
        let mut panel = Panel::default();
        panel.local_visit(&json!({"text":"file:///example"}));
        assert!(panel.toolbar_action.is_none());
        panel.local_visit(&json!({"text":"localhost:3030","mode":"new"}));
        let m = panel.toolbar_action.unwrap();
        assert_eq!(m["url"], "http://localhost:3030/");
        assert_eq!(m["new"], true);
    }
}
