use crate::art::art;
use gpui::{MouseButton, ObjectFit, linear_color_stop, linear_gradient, relative, rgba};

fn icon(key: &'static str, size: f32) -> gpui::Img {
    art(key).size(px(size)).flex_none()
}
fn favicon(t: &Value) -> &'static str {
    let parsed = url::Url::parse(name(&t["url"])).ok();
    let host = parsed
        .as_ref()
        .and_then(url::Url::host_str)
        .unwrap_or_default();
    match host.trim_start_matches("www.") {
        "mail.google.com" => "mail.google.com",
        "github.com" => "github.com",
        "youtube.com" => "youtube.com",
        "calendar.google.com" => "calendar.google.com",
        "news.ycombinator.com" => "news.ycombinator.com",
        "wikipedia.org" => "wikipedia.org",
        _ => "globe",
    }
}
fn background(a: u32, b: u32) -> gpui::Background {
    linear_gradient(
        180.,
        linear_color_stop(rgb(a), 0.),
        linear_color_stop(rgb(b), 1.),
    )
}
impl Panel {
    fn home(&self) -> bool {
        self.win != 0 && self.here()["home"] == true
    }
    fn modal(&self) -> bool {
        self.win != 0 && (self.page != "tabs" || self.form.is_some() || self.confirm.is_some())
    }
    fn link(&self, t: &Value) -> &Value {
        self.live()
            .iter()
            .find(|l| l["local"] == t["id"])
            .unwrap_or(&Value::Null)
    }
}
impl Ui<'_, '_> {
    fn control(&self, m: Value) -> gpui::Stateful<gpui::Div> {
        let n = self.serial.get();
        self.serial.set(n + 1);
        div()
            .id(("shell", n))
            .flex()
            .items_center()
            .cursor_pointer()
            .rounded(px(9.))
            .hover(|s| s.bg(rgba(0xffffff59)))
            .on_click(self.cx.listener(move |p, _, _, cx| {
                cx.stop_propagation();
                p.act(m.clone(), cx)
            }))
    }
    fn glyph(&self, key: &'static str, m: Value) -> gpui::Stateful<gpui::Div> {
        self.control(m)
            .size(px(29.))
            .justify_center()
            .child(icon(key, 16.))
    }
    fn row(&self, p: &Panel, t: &Value, live: &Value) -> AnyElement {
        let local = num(&t["id"]);
        let home = live["home"] == true;
        let is_here = live["win"] == p.win && live["active"] == true;
        let select = if local != 0 {
            json!({"op":"select","id":local})
        } else {
            browser("select", live)
        };
        let close = if local != 0 {
            json!({"op":"close","id":local})
        } else {
            browser("close", live)
        };
        let title = if home {
            "Start Page".to_string()
        } else if local > 0 {
            label(t)
        } else {
            label(live)
        };
        let inspect = json!({"op":"inspect","id":local});
        self.sortable(self.control(select), t)
            .group("tab")
            .w_full()
            .h(px(36.))
            .flex_none()
            .pl(px(10.))
            .pr(px(5.))
            .gap(px(10.))
            .when(is_here, |s| {
                s.bg(rgba(0xffffffdc))
                    .shadow_sm()
                    .hover(|s| s.bg(rgba(0xfffffff0)))
            })
            .when(live["discarded"] == true, |s| s.opacity(0.65))
            .child(icon(if home { "cove" } else { favicon(t) }, 17.))
            .child(div().min_w_0().flex_1().truncate().child(title))
            .when(local != 0, |s| {
                s.on_mouse_down(
                    MouseButton::Right,
                    self.cx
                        .listener(move |p, _, _, cx| p.act(inspect.clone(), cx)),
                )
            })
            .child(
                div()
                    .flex()
                    .absolute()
                    .right(px(3.))
                    .invisible()
                    .group_hover("tab", |s| s.visible())
                    .rounded(px(7.))
                    .bg(rgb(if is_here { 0xf8f7fd } else { 0xe7e4f5 }))
                    .when(local != 0, |s| {
                        s.child(
                            self.glyph("more", json!({"op":"inspect","id":local}))
                                .size(px(25.)),
                        )
                    })
                    .child(self.glyph("x", close).size(px(25.))),
            )
            .into_any_element()
    }
    fn favorites(&self, p: &Panel) -> AnyElement {
        let mut rows = vec![];
        let items: Vec<_> = list(&p.s()["tabs"])
            .iter()
            .filter(|t| t["space"] == 0)
            .collect();
        for chunk in items.chunks(4) {
            let mut row = div().w_full().h(px(48.)).flex().gap(px(6.)).flex_none();
            for t in chunk {
                let id = num(&t["id"]);
                let live = p.link(t);
                let active = live["win"] == p.win && live["active"] == true;
                let logo = favicon(t);
                let tile = self
                    .sortable(self.control(json!({"op":"select","id":id})), t)
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .bg(rgba(if active { 0xffffffdd } else { 0xffffff64 }))
                    .justify_center()
                    .rounded(px(11.))
                    .hover(|s| s.bg(rgba(0xffffffab)))
                    .border_1()
                    .border_color(rgba(0xffffff32))
                    .when(logo != "globe", |s| s.child(icon(logo, 22.)))
                    .when(logo == "globe", |s| {
                        s.font_weight(FontWeight::SEMIBOLD)
                            .child(label(t).chars().take(2).collect::<String>())
                    })
                    .on_mouse_down(
                        MouseButton::Right,
                        self.cx.listener(move |p, _, _, cx| {
                            p.act(json!({"op":"inspect","id":id}), cx)
                        }),
                    );
                row = row.child(tile)
            }
            for _ in chunk.len()..4 {
                row = row.child(div().flex_1())
            }
            rows.push(row);
        }
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .mb(px(13.))
            .mx(px(1.))
            .flex_none()
            .children(rows)
            .into_any_element()
    }
    fn tabs(&self, p: &Panel) -> Vec<AnyElement> {
        let room = p.room();
        let s = p.s();
        let cur = num(&s["current"]);
        let all = list(&s["tabs"]);
        let mut v = vec![
            self.favorites(p),
            self.control(page("spaces"))
                .flex_none()
                .h(px(32.))
                .px(px(9.))
                .gap(px(8.))
                .text_size(px(13.))
                .text_color(rgb(MUTED))
                .font_weight(FontWeight::SEMIBOLD)
                .child(icon(if room["theme"] == 1 { "work" } else { "home" }, 15.))
                .child(div().flex_1().truncate().child(label_room(room)))
                .child(icon("more", 14.))
                .into_any_element(),
        ];
        for folder in list(&room["folders"]) {
            let folded = folder["folded"] == true;
            v.push(
                self.destination(
                    self.control(json!({"op":"fold","id":folder["id"]})),
                    cur,
                    num(&folder["id"]),
                    true,
                    0,
                )
                .flex_none()
                .h(px(36.))
                .px(px(10.))
                .gap(px(10.))
                .child(icon("folder", 17.))
                .child(div().flex_1().truncate().child(label(folder)))
                .child(icon(if folded { "right" } else { "down" }, 14.))
                .into_any_element(),
            );
            if !folded {
                for t in all
                    .iter()
                    .filter(|t| t["space"] == cur && t["folder"] == folder["id"])
                {
                    v.push(
                        div()
                            .ml(px(13.))
                            .flex_none()
                            .child(self.row(p, t, p.link(t)))
                            .into_any_element(),
                    )
                }
            }
        }
        for t in all
            .iter()
            .filter(|t| t["space"] == cur && t["folder"] == 0 && t["pin"].is_string())
        {
            v.push(self.row(p, t, p.link(t)))
        }
        v.push(
            div()
                .mx(px(7.))
                .my(px(8.))
                .h(px(1.))
                .flex_none()
                .bg(rgba(0x29264426))
                .into_any_element(),
        );
        let today: Vec<_> = all
            .iter()
            .filter(|t| {
                t["space"] == cur
                    && t["folder"] == 0
                    && !t["pin"].is_string()
                    && (p.link(t).is_null() || p.link(t)["win"] == p.win)
            })
            .collect();
        if !today.is_empty() {
            v.push(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(22.))
                    .flex_none()
                    .pl(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(MUTED))
                    .text_size(px(11.))
                    .child("Today")
                    .child(self.b(
                        "Clear",
                        ask("Archive other Today tabs in this Space?", command("clear")),
                    ))
                    .into_any_element(),
            )
        }
        v.push(
            self.destination(self.control(nav("new", "")), cur, 0, false, 0)
                .px(px(10.))
                .flex_none()
                .gap(px(10.))
                .h(px(36.))
                .text_color(rgb(MUTED))
                .child(icon("plus", 17.))
                .child(div().flex_1().child("New Tab"))
                .child(div().text_size(px(11.)).child("⌘T"))
                .into_any_element(),
        );
        for t in today {
            v.push(self.row(p, t, p.link(t)))
        }
        for l in p
            .live()
            .iter()
            .filter(|l| l["win"] == p.win && num(&l["local"]) == 0)
        {
            v.push(self.row(p, &Value::Null, l))
        }
        v
    }
    fn sidebar(&self, p: &Panel) -> AnyElement {
        let here = p.here();
        let regular = p.win != 0;
        let go = |key, n| {
            if regular {
                browser(key, here)
            } else {
                json!({"op":"menu","id":n})
            }
        };
        let bar = div()
            .flex_none()
            .flex()
            .items_center()
            .h(px(47.))
            .justify_end()
            .gap(px(1.))
            .child(self.glyph("side", json!({"op":"menu","id":11})).mr(px(32.)))
            .child(
                self.glyph("back", go("back", 5))
                    .opacity(if p.home() { 0.4 } else { 1. }),
            )
            .child(
                self.glyph("forward", go("forward", 6))
                    .opacity(if p.home() { 0.4 } else { 1. }),
            )
            .child(
                self.glyph("reload", go("reload", 4))
                    .opacity(if p.home() { 0.4 } else { 1. }),
            );
        let url = name(&here["url"]);
        let site = if p.home() || !regular || name(&here["site"]).is_empty() {
            "Search or enter URL".into()
        } else {
            url::Url::parse(url)
                .map(|u| {
                    let origin = u.origin().ascii_serialization();
                    if let Some(host) = origin.strip_prefix("https://") {
                        host.into()
                    } else {
                        origin
                    }
                })
                .unwrap_or_else(|_| clean(name(&here["site"])))
        };
        let address = self
            .control(if regular {
                nav("address", url)
            } else {
                json!({"op":"menu","id":2})
            })
            .flex_none()
            .w_full()
            .h(px(37.))
            .bg(rgba(0xffffff62))
            .hover(|s| s.bg(rgba(0xffffff94)))
            .border_1()
            .border_color(rgba(0xffffff40))
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .pl(px(10.))
            .pr(px(2.))
            .gap(px(8.))
            .mb(px(12.))
            .child(icon(if p.home() { "search" } else { "globe" }, 15.))
            .child(div().flex_1().min_w_0().truncate().child(site))
            .when(regular, |s| {
                s.child(if url.is_empty() {
                    self.glyph("sliders", page("prefs"))
                } else {
                    self.glyph("copy", json!({"op":"copy","text":url}))
                })
            });
        let mut spaces = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .min_w_0()
            .overflow_hidden();
        if regular {
            for r in list(&p.s()["spaces"]) {
                let selected = r["id"] == p.s()["current"];
                spaces = spaces.child(
                    self.destination(
                        self.control(json!({"op":"space","id":r["id"]})),
                        num(&r["id"]),
                        0,
                        true,
                        0,
                    )
                    .w(px(if selected { 24. } else { 19. }))
                    .h(px(25.))
                    .justify_center()
                    .when(selected, |s| {
                        s.bg(rgba(0xffffff66))
                            .child(icon(if r["theme"] == 1 { "work" } else { "home" }, 15.))
                    })
                    .when(!selected, |s| {
                        s.child(div().size(px(7.)).rounded_full().bg(rgba(0x29264450)))
                    }),
                )
            }
        }
        div()
            .flex()
            .flex_col()
            .h_full()
            .flex_none()
            .w(px(p.width as f32))
            .pl(px(11.))
            .pr(px(10.))
            .child(bar)
            .child(address)
            .when(!name(&here["listing"]).is_empty(), |s| {
                s.child(self.item("Download CRX from Google", browser("package", here)))
            })
            .child(
                div()
                    .id("workspace")
                    .overflow_y_scroll()
                    .min_h_0()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children(if regular {
                        self.tabs(p)
                    } else {
                        self.screens(p)
                    }),
            )
            .when(regular, |s| {
                s.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .h(px(49.))
                        .flex_none()
                        .child(
                            div()
                                .flex()
                                .gap_1()
                                .child(self.glyph("archive", page("archive")))
                                .child(self.glyph("tools", page("traffic"))),
                        )
                        .child(spaces)
                        .child(
                            div()
                                .flex()
                                .w(px(53.))
                                .justify_end()
                                .child(self.glyph("plus", page("tools"))),
                        ),
                )
            })
            .into_any_element()
    }
    fn start(&self, p: &Panel) -> AnyElement {
        let round = |key, op| {
            self.control(page(op))
                .size(px(34.))
                .rounded_full()
                .justify_center()
                .bg(rgba(0xffffff55))
                .border_1()
                .border_color(rgba(0xffffff57))
                .hover(|s| s.bg(rgba(0xffffff99)))
                .child(icon(key, 17.))
        };
        let h = p.frame[3] as f32;
        let clock = if p.s()["clock24"] == true { 1 } else { 0 };
        let address = self
            .control(nav("address", ""))
            .mt(px(32.))
            .h(px(52.))
            .w(px(480.))
            .max_w(relative(0.9))
            .bg(rgba(0xffffffba))
            .border_1()
            .border_color(rgba(0xffffffed))
            .rounded(px(17.))
            .px(px(15.))
            .gap(px(12.))
            .hover(|s| s.bg(rgba(0xffffffdf)))
            .shadow_md()
            .text_color(rgb(MUTED))
            .text_size(px(15.))
            .child(icon("search", 20.))
            .child(div().flex_1().truncate().child("Search or enter URL"))
            .child(
                div()
                    .px(px(6.))
                    .py(px(2.))
                    .text_size(px(11.))
                    .border_1()
                    .border_color(rgba(0x25244322))
                    .rounded(px(6.))
                    .child("⌘T"),
            );
        div()
            .relative()
            .flex_1()
            .my(px(7.))
            .mr(px(7.))
            .when(p.width == 0, |s| s.ml(px(7.)))
            .rounded(px(13.))
            .overflow_hidden()
            .shadow_md()
            .child(
                art("landscape")
                    .absolute()
                    .size_full()
                    .object_fit(ObjectFit::Fill)
                    .rounded(px(13.)),
            )
            .child(
                div()
                    .absolute()
                    .right(px(18.))
                    .top(px(14.))
                    .flex()
                    .gap(px(8.))
                    .child(round("tools", "traffic"))
                    .child(round("sliders", "prefs")),
            )
            .child(
                div()
                    .absolute()
                    .top(px((h * 0.172 - 9.).max(54.)))
                    .left_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(88.))
                            .font_weight(FontWeight::LIGHT)
                            .line_height(px(106.))
                            .child(p.time[clock].clone()),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(px(15.))
                            .line_height(px(20.))
                            .child(p.time[2].clone()),
                    )
                    .child(address),
            )
            .when(p.s()["hint"] == true, |s| {
                s.child(
                    div()
                        .absolute()
                        .left(px(18.))
                        .bottom(px(15.))
                        .flex()
                        .items_center()
                        .rounded_full()
                        .border_1()
                        .border_color(rgba(0xffffff38))
                        .text_color(rgb(0xffffff))
                        .child(
                            self.control(command("import"))
                                .pl(px(13.))
                                .pr(px(9.))
                                .h(px(31.))
                                .gap(px(8.))
                                .rounded_full()
                                .child(icon("import-light", 15.))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("Import from Arc"),
                                ),
                        )
                        .child(
                            self.control(command("hint"))
                                .size(px(24.))
                                .rounded_full()
                                .justify_center()
                                .child(icon("x-light", 13.)),
                        ),
                )
            })
            .child(
                div()
                    .absolute()
                    .right(px(22.))
                    .bottom(px(18.))
                    .flex()
                    .gap(px(6.))
                    .items_center()
                    .text_color(rgba(0xffffffdf))
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(16.))
                    .child(icon("cove-light", 24.))
                    .child("Cove"),
            )
            .into_any_element()
    }
    fn page_actions(&self, p: &Panel) -> AnyElement {
        let here = p.here();
        let link = p.tab(num(&here["local"]));
        let zoom = num(&link["zoom"]).max(30);
        let action = |key, title: &'static str, op| {
            self.control(op)
                .gap(px(6.))
                .px(px(8.))
                .h(px(25.))
                .child(icon(key, 14.))
                .child(title)
        };
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .justify_end()
            .child(
                div()
                    .h(px(p.footer as f32))
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(MUTED))
                    .flex()
                    .items_center()
                    .pr(px(8.))
                    .overflow_hidden()
                    .when(!link.is_null(), |s| {
                        s.child(action(
                            "pin",
                            if link["pin"].is_string() {
                                "Unpin"
                            } else {
                                "Pin"
                            },
                            json!({"op":"pin","id":here["local"]}),
                        ))
                    })
                    .child(action(
                        "split",
                        if here["split"] == true {
                            "End split"
                        } else {
                            "Split view"
                        },
                        browser("split", here),
                    ))
                    .when(p.frame[2] - p.width > 570, |s| {
                        s.child(action("little", "Peek", nav("peek", "")))
                            .child(action("tools", "Extensions", page("extensions")))
                    })
                    .child(div().flex_1())
                    .when(!link.is_null(), |s| {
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
                    }),
            )
            .into_any_element()
    }
    fn dialog(&self, p: &Panel) -> AnyElement {
        let routes = [
            ("traffic", "traffic", "Air Traffic Control"),
            ("profiles", "profile", "Profiles"),
            ("boosts", "boost", "Boosts"),
            ("boards", "boards", "Easels"),
            ("extensions", "tools", "Extensions"),
            ("sync", "devices", "Device sync"),
            ("activity", "clock", "Browsing activity"),
            ("spaces", "home", "Spaces"),
            ("prefs", "sliders", "Preferences"),
            ("tools", "plus", "More tools"),
        ];
        let palette = p.form.as_ref().is_some_and(|f| f.msg["op"] == "navigate");
        let compact = p.form.is_some() || p.confirm.is_some();
        let narrow = p.frame[2] < 682;
        let dest = match p.page.as_str() {
            "rule" => "traffic",
            "canvas" => "boards",
            other => other,
        };
        let (_, symbol, title) =
            routes
                .iter()
                .find(|r| r.0 == dest)
                .copied()
                .unwrap_or(match dest {
                    "archive" => ("archive", "archive", "Archive"),
                    "move" => ("move", "folder", "Move tab"),
                    _ => ("tab", "cove", "Tab options"),
                });
        let mut nav = div()
            .id("tools-navigation")
            .flex_none()
            .overflow_y_scroll()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(4.))
            .px(px(11.))
            .py(px(20.))
            .w(px(if narrow { 57. } else { 212. }))
            .rounded_l(px(21.))
            .bg(background(0xeeedf9, 0xf5edf3))
            .child(
                div()
                    .h(px(46.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .mb(px(6.))
                    .pl(px(if narrow { 3. } else { 10. }))
                    .flex_none()
                    .child(
                        div()
                            .size(px(27.))
                            .rounded(px(9.))
                            .bg(rgb(ACCENT))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon("cove-light", 19.)),
                    )
                    .when(!narrow, |s| {
                        s.child(
                            div()
                                .text_size(px(19.))
                                .font_weight(FontWeight::BOLD)
                                .child("Cove"),
                        )
                    }),
            );
        for (target, key, caption) in routes {
            nav = nav.child(
                self.control(page(target))
                    .h(px(39.))
                    .flex_none()
                    .pl(px(10.))
                    .gap(px(10.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .when(target == dest, |s| {
                        s.bg(rgb(0xffffff)).text_color(rgb(ACCENT)).shadow_sm()
                    })
                    .child(icon(key, 16.))
                    .when(!narrow, |s| s.child(caption)),
            )
        }
        let header = div()
            .flex_none()
            .flex()
            .items_center()
            .pb(px(14.))
            .gap(px(11.))
            .mb(px(12.))
            .border_b_1()
            .border_color(rgb(0xeae9f0))
            .child(icon(symbol, 20.))
            .child(
                div()
                    .flex_1()
                    .text_size(px(19.))
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .child(self.glyph("x", page("tabs")));
        let body = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .px(px(if palette { 8. } else { 26. }))
            .py(px(if palette { 8. } else { 22. }))
            .when(!compact, |s| s.child(header))
            .when(!p.notice.is_empty(), |s| {
                s.child(self.note(clean(&p.notice)))
            })
            .child(
                div()
                    .id(SharedString::from(format!("body-{}-{}", p.page, compact)))
                    .flex()
                    .flex_col()
                    .gap(px(if palette { 1. } else { 7. }))
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(self.screens(p)),
            );
        div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x29254339))
            .p(px(15.))
            .on_mouse_down(
                MouseButton::Left,
                self.cx.listener(move |p, _, _, cx| {
                    p.act(
                        if compact {
                            command("cancel")
                        } else {
                            page("tabs")
                        },
                        cx,
                    )
                }),
            )
            .child(
                div()
                    .id("dialog")
                    .occlude()
                    .flex()
                    .max_w_full()
                    .max_h_full()
                    .rounded(px(21.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(0xffffff))
                    .bg(rgb(0xfcfbff))
                    .shadow_xl()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .when(!compact, |s| {
                        s.mt(px(20.)).w(px(864.)).h(px(606.)).child(nav)
                    })
                    .when(compact, |s| s.w(px(576.)).max_h(relative(0.87)))
                    .child(body),
            )
            .into_any_element()
    }
}
impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Ui {
            cx,
            serial: Cell::new(0),
        };
        let mode = if self.modal() {
            2
        } else {
            u32::from(self.home())
        };
        crate::MODES.with_borrow_mut(|m| m.insert(self.id, mode));
        let (a, b) = if self.win == 0 {
            (0xdadced, 0xe9e6ef)
        } else {
            THEMES[num(&self.room()["theme"]) as usize % 6]
        };
        div()
            .relative()
            .size_full()
            .flex()
            .bg(background(a, b))
            .font_family(".SystemUIFont")
            .text_color(rgb(INK))
            .text_size(px(13.5))
            .when(self.width > 0, |s| s.child(ui.sidebar(self)))
            .when(mode > 0, |s| s.child(ui.start(self)))
            .when(mode == 0 && self.footer > 20 && self.win != 0, |s| {
                s.child(ui.page_actions(self))
            })
            .when(!self.notice.is_empty() && mode != 2, |s| {
                s.child(
                    div()
                        .absolute()
                        .bottom(px(51.))
                        .left(px(9.))
                        .p_2()
                        .w(px(226.))
                        .bg(rgb(0xffffff))
                        .rounded(px(10.))
                        .shadow_sm()
                        .text_size(px(12.))
                        .child(clean(&self.notice)),
                )
            })
            .when(mode == 2, |s| s.child(ui.dialog(self)))
    }
}
