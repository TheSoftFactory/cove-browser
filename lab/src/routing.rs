impl Ui<'_, '_> {
    fn traffic(&self, p: &Panel) -> Vec<AnyElement> {
        let s = p.s();
        let mut out = vec![];
        let heading = |caption: &'static str| {
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(caption)
        };
        let badge = |active| {
            div()
                .py(px(5.))
                .px(px(10.))
                .rounded_full()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .bg(rgb(if active { 0xd9f2e5 } else { 0xedecf6 }))
                .text_color(rgb(if active { 0x156947 } else { MUTED }))
                .child(if active { "On" } else { "Off" })
        };
        let card = || {
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .flex_none()
                .w_full()
                .h(px(62.))
                .px(px(12.))
                .bg(rgb(0xffffff))
                .rounded(px(13.))
                .border_1()
                .border_color(rgb(0xe6e5f3))
        };
        let line = |a: String, b: String| {
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .flex_1()
                .gap(px(3.))
                .child(div().truncate().font_weight(FontWeight::SEMIBOLD).child(a))
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .child(b),
                )
        };
        out.push(div().my(px(5.)).text_size(px(13.)).text_color(rgb(MUTED)).child("New tabs and incoming links use the first matching rule. Editing the current address keeps you in this Space.").into_any_element());
        out.push(
            card()
                .child(line(
                    "Use Little Cove for incoming links".into(),
                    "When no rule matches".into(),
                ))
                .child(
                    self.control(command("littleDefault"))
                        .child(badge(s["little"] == true)),
                )
                .into_any_element(),
        );
        out.push(
            div()
                .flex()
                .flex_none()
                .justify_between()
                .items_center()
                .my(px(5.))
                .child(heading("Rules in order"))
                .child(
                    self.control(json!({"op":"rule","id":1000}))
                        .h(px(34.))
                        .bg(rgb(ACCENT))
                        .hover(|s| s.bg(rgb(0x40387c)))
                        .px(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xffffff))
                        .child("＋  New rule"),
                )
                .into_any_element(),
        );
        if list(&s["rules"]).is_empty() {
            out.push(self.note("No routing rules yet."));
        }
        for (i, r) in list(&s["rules"]).iter().enumerate() {
            let action = |op| json!({"op":op,"id":i});
            let kind = match name(&r["kind"]) {
                "domain" => "Domain",
                "host" => "Host",
                "contains" => "URL contains",
                "prefix" => "URL prefix",
                _ => "Any URL",
            };
            let target = match name(&r["target"]) {
                "space" => list(&s["spaces"])
                    .iter()
                    .find(|x| x["id"] == r["space"])
                    .map_or_else(|| "Space".into(), |x| format!("Space · {}", label_room(x))),
                "peek" => "Peek".into(),
                "little" => "Little Cove".into(),
                _ => "Current Space".into(),
            };
            let label = format!("{}   {}", i + 1, name(&r["pattern"]));
            out.push(
                card()
                    .child(line(label, format!("{kind} → {target}")))
                    .child(
                        self.control(action("ruleToggle"))
                            .child(badge(r["enabled"] == true)),
                    )
                    .child(self.glyph("up", action("ruleUp")))
                    .child(self.glyph("down", action("ruleDown")))
                    .child(self.glyph("edit", action("rule")))
                    .child(self.glyph("x", ask("Remove this routing rule?", action("ruleRemove"))))
                    .into_any_element(),
            );
        }
        out.push(
            heading("Test an incoming link")
                .mt(px(13.))
                .into_any_element(),
        );
        let test = |i| json!({"op":"routeField","id":i});
        let input = |i: usize, caption: &'static str| {
            let active = p.route_focus == Some(i);
            let mut value = p.route[i].clone();
            if active {
                value.push('▏')
            } else if value.is_empty() {
                value = caption.into()
            }
            self.control(test(i))
                .bg(rgb(0xf4f3f9))
                .h(px(39.))
                .min_w_0()
                .border_1()
                .cursor_text()
                .border_color(rgb(if active { ACCENT } else { 0xeae9f1 }))
                .px(px(10.))
                .child(div().truncate().child(value))
        };
        out.push(self.group(vec![
                input(0, "https://example.org/").flex_1().into_any_element(),
                input(1, "Source label").w(relative(0.3)).into_any_element(),
                self.control(command("checkInput"))
                    .h(px(39.))
                    .bg(rgb(HOVER))
                    .px(px(14.))
                    .child("Test")
                    .into_any_element(),
            ]));
        if !p.route_result.is_empty() {
            out.push(self.note(p.route_result.clone()))
        }
        out
    }
}
