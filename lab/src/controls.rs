//! Native sidebar, command editor and workspace tools. No document or JS bridge
//! can drive file pickers, pairing or other privileged workspace actions.
use super::*;
use gpui::{AnyElement, SharedString};
use std::cell::Cell;
fn page(to: &str) -> Value {
    json!({"op":"page","page":to})
}
fn command(op: &str) -> Value {
    json!({"op":op})
}
fn browser(op: &str, t: &Value) -> Value {
    json!({"op":"browser","action":op,"live":t["id"],"listing":t["listing"]})
}
fn ask(text: &str, next: Value) -> Value {
    json!({"op":"ask","text":text,"next":next})
}
fn form(title: &str, fields: Value, next: Value) -> Value {
    json!({"op":"form","title":title,"fields":fields,"next":next})
}
fn field(title: &str, value: &str, next: Value) -> Value {
    form(title, json!([[title, value]]), next)
}
fn nav(mode: &str, initial: &str) -> Value {
    field(
        if mode == "address" {
            "Edit address"
        } else {
            "Search or enter a URL"
        },
        initial,
        json!({"op":"navigate","mode":mode}),
    )
}
fn input(form: &Form, n: usize) -> String {
    form.fields
        .get(n)
        .map(|f| f.1.trim().to_owned())
        .unwrap_or_default()
}
impl Panel {
    fn go(&mut self, to: &str) {
        self.stop_drawing();
        self.form = None;
        self.confirm = None;
        self.secret.clear();
        self.notice.clear();
        self.route_focus = None;
        self.page = to.into();
        if to == "sync" && self.data["paired"] == true {
            self.send(command("syncNow"))
        }
    }
    fn submit(&mut self, cx: &mut Context<Self>) {
        let Some(f) = self.form.take() else { return };
        let mut m = f.msg.clone();
        m["text"] = json!(input(&f, 0));
        match name(&m["op"]) {
            "pairDevices" => m["key"] = json!(input(&f, 1)),
            "checkRoute" => m["source"] = json!(input(&f, 1)),
            "saveRule" => {
                m["rule"]["pattern"] = json!(input(&f, 0));
                m["rule"]["source"] = json!(input(&f, 1));
            }
            "card" => {
                m["url"] = json!(input(&f, 1));
            }
            "navigate" if input(&f, 0).is_empty() => {
                self.go("tabs");
                if self.window_only() {
                    crate::menu(self.id, 1)
                } else {
                    self.send(browser("new", self.here()))
                }
                return;
            }
            _ => {}
        }
        self.page = f.return_to;
        self.act(m, cx);
    }
    pub(super) fn act(&mut self, m: Value, cx: &mut Context<Self>) {
        #[cfg(feature = "visual-test")]
        eprintln!("COVE click {}", m["op"]);
        self.notice.clear();
        let id = num(&m["id"]);
        let text = name(&m["text"]);
        match name(&m["op"]) {
            "page" => match name(&m["page"]) {
                "command" => self.act(nav("new", ""), cx),
                "split" => self.send(browser("split", self.here())),
                other => self.go(other),
            },
            "menu" => crate::menu(self.id, id as u32),
            "toolbar" => {
                self.toolbar_action = Some(m);
                self.go("tabs")
            }
            "navigate" if self.window_only() => self.local_visit(&m),
            "navigate"
                if m["mode"] == "address"
                    && self.here()["local"].is_null()
                    && (self.here()["peek"] == true
                        || list(&self.data["windows"])
                            .iter()
                            .any(|w| w["id"] == self.win && w["type"] == "popup")) =>
            {
                self.local_visit(&m)
            }
            "ask" => self.confirm = Some((text.into(), m["next"].clone())),
            "cancel" => {
                if self
                    .confirm
                    .take()
                    .is_some_and(|(_, q)| q["op"] == "commit")
                {
                    self.send(command("cancelImport"))
                }
                self.form = None;
                self.secret.clear();
            }
            "accept" => {
                if let Some((_, next)) = self.confirm.take() {
                    self.act(next, cx)
                }
            }
            "form" => {
                let fields = list(&m["fields"])
                    .iter()
                    .map(|v| (name(&v[0]).to_owned(), name(&v[1]).to_owned()))
                    .collect();
                self.form = Some(Form {
                    fields,
                    selected: true,
                    cursor: None,
                    anchor: None,
                    choice: 0,
                    prompt: name(&m["title"]).into(),
                    active: 0,
                    msg: m["next"].clone(),
                    return_to: self.page.clone(),
                    ..Default::default()
                });
            }
            "submit" => self.submit(cx),
            "checkInput" => {
                self.route_focus = None;
                self.send(json!({"op":"checkRoute","text":input(&self.route,0),"source":input(&self.route,1)}))
            }
            "inspect" => {
                self.selected = id;
                self.go("tab")
            }
            "rule" => {
                self.selected = id;
                self.go("rule")
            }
            "renameBoard" => {
                self.board["title"] = json!(text);
                self.go("canvas")
            }
            "board" => {
                self.board = list(&self.s()["boards"])
                    .iter()
                    .find(|b| b["id"] == id)
                    .cloned()
                    .unwrap_or_else(|| json!({"id":0,"title":"Untitled","cards":[],"strokes":[]}));
                self.sketch = Sketch::load(&mut self.board);
                self.go("canvas")
            }
            "captureTab" => {
                let url = name(&self.here()["url"]);
                if crate::model::web(url).is_some() && !crate::security::transient(url) {
                    self.act(
                        json!({"op":"card","id":1000,"text":label(self.here()),"url":url}),
                        cx,
                    )
                } else {
                    self.notice = "Open a website to add a link.".into()
                }
            }
            "pencil" => self.sketch.pencil = !self.sketch.pencil,
            "penColor" => {
                self.sketch.ink = id as usize % 6;
                self.sketch.pencil = true;
            }
            "undoLine" => self.sketch.undo(),
            "cardColor" => {
                if let Some(card) = self.board["cards"].get_mut(id as usize) {
                    card["color"] = json!((num(&card["color"]) + 1) % 6);
                }
            }
            "card" => {
                if let Some(cards) = self.board["cards"].as_array_mut() {
                    let i = cards.len() as i32;
                    let card = json!({"x":25+(i%2)*260,"y":25+((i/2)%7)*230,"color":i%6,"text":text,"url":m["url"]});
                    if let Some(old) = cards.get_mut(id as usize) {
                        old["text"] = json!(text);
                        old["url"] = m["url"].clone()
                    } else if cards.len() < 150 {
                        cards.push(card)
                    }
                }
            }
            "removeCard" => {
                if let Some(cards) = self.board["cards"].as_array_mut()
                    && id < cards.len() as u64
                {
                    cards.remove(id as usize);
                }
            }
            "saveBoard" => {
                let mut draft = self.board.clone();
                draft["strokes"] = json!(*self.sketch.lines);
                self.send(json!({"op":"saveBoard","id":self.board["id"],"board":draft}));
                self.go("boards")
            }
            "select" | "navigate" | "restore" | "reset" | "space" | "close" | "remove"
            | "place" | "favorite" | "pin" | "unpin" | "clear" | "addSpace" => {
                self.send(m);
                self.go("tabs")
            }
            "browser" => {
                self.send(m);
                self.go("tabs")
            }
            "import" => {
                self.form = None;
                self.send(m);
            }
            "saveRule" => {
                self.send(m);
                self.go("traffic")
            }
            "saveBoost" => {
                self.send(m);
                self.notice = "Click the Cove extension icon on this site to grant access.".into();
            }
            "copy" => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.to_owned()));
                self.notice = "Copied link".into();
            }
            "hideKey" => self.secret.clear(),
            "reveal" => self.expanded = !self.expanded,
            "beginMove" => {
                self.drag = Some(id);
                self.go("move")
            }
            _ => self.send(m),
        }
        self.repaint(cx);
    }
    pub(crate) fn key(&mut self, k: &str, mods: u32, cx: &mut Context<Self>) -> bool {
        if mods == 16 {
            return self.form.is_some() || self.route_focus.is_some();
        }
        if mods == 8 {
            self.form = None;
            self.secret.clear();
            self.repaint(cx);
            return false;
        }
        if self.window_only() && self.form.is_none() {
            if k == "\u{1b}" && self.page == "extensions" {
                self.act(page("tabs"), cx);
                return true;
            }
            if mods == 1 && matches!(k, "l" | "t") {
                self.act(
                    if k == "l" {
                        nav("address", &self.address().1)
                    } else {
                        nav("new", "")
                    },
                    cx,
                );
                return true;
            }
            return false;
        }
        if k == "\u{1b}" && mods != 32 {
            if self.confirm.is_some() || self.form.is_some() {
                self.act(command("cancel"), cx)
            } else if self.page != "tabs" {
                self.go("tabs");
                self.repaint(cx)
            } else if self.here()["peek"] == true {
                self.act(browser("close", self.here()), cx)
            } else {
                return false;
            }
            return true;
        }
        if self.form.is_none() && self.route_focus.is_some() && self.confirm.is_none() {
            if k == "\r" && mods != 32 {
                self.act(command("checkInput"), cx)
            } else if k == "\t" && mods != 32 {
                let i = 1 - self.route.active;
                self.route_focus = Some(i);
                self.route.activate(i);
            } else {
                self.route.handle_key(k, mods, cx);
                self.route_result.clear();
            }
            self.repaint(cx);
            return true;
        }
        if let Some(f) = self.form.as_ref()
            && f.msg["op"] == "navigate"
            && mods != 32
            && matches!(k, "\u{f700}" | "\u{f701}" | "\r")
        {
            let choices = self.choices(f);
            let n = choices.len().max(1);
            let current = f.choice % n;
            if k == "\r" {
                if let Some(c) = choices.into_iter().nth(current) {
                    let mut action = c.3;
                    if mods & 2 != 0 && !self.window_only() {
                        if action["op"] == "submit" && !input(f, 0).is_empty() {
                            action = json!({"op":"navigate","text":input(f,0),"mode":"split"});
                        } else if action["op"] == "select" {
                            action["op"] = json!("split");
                        }
                    }
                    self.act(action, cx)
                }
            } else if let Some(f) = self.form.as_mut() {
                f.choice = (current + if k == "\u{f700}" { n - 1 } else { 1 }) % n;
                self.repaint(cx)
            }
            return true;
        }
        if let Some(f) = &mut self.form {
            if k == "\r" && mods != 32 && f.active + 1 >= f.fields.len() {
                self.submit(cx)
            } else if matches!(k, "\t" | "\r") && mods != 32 {
                let size = f.fields.len().max(1);
                f.activate((f.active + if mods & 2 != 0 { size - 1 } else { 1 }) % size);
            } else {
                f.handle_key(k, mods, cx);
            }
            self.repaint(cx);
            return true;
        }
        if mods & 1 == 0 {
            if self.home()
                && self.page == "tabs"
                && !k.is_empty()
                && k.chars().all(|ch| !ch.is_control() && (ch as u32) < 0xf700)
            {
                self.act(nav("address", k), cx);
                if let Some(f) = &mut self.form {
                    f.selected = false
                }
                return true;
            }
            return false;
        }
        let live = self.here();
        let action = match (k, mods & 2 != 0) {
            ("l", false) => nav("address", &self.address().1),
            ("t", false) => nav("new", ""),
            ("t", true) => json!({"op":"restore","id":0}),
            ("d", false) if num(&live["local"]) > 0 => json!({"op":"pin","id":live["local"]}),
            ("d", true) => browser("split", live),
            ("a", true) => page("archive"),
            ("k", true) => page("traffic"),
            (",", false) => page("prefs"),
            ("h", true) => browser("new", live),
            ("f", true) => field("New folder", "", command("addFolder")),
            ("n", true) => field(
                "New Space",
                "",
                json!({"op":"addSpace","theme":list(&self.s()["spaces"]).len()%6}),
            ),
            ("p", true) => nav("private", ""),
            _ => return false,
        };
        self.act(action, cx);
        true
    }
}

struct Ui<'a, 'b> {
    cx: &'a mut Context<'b, Panel>,
    serial: Cell<usize>,
}
impl Ui<'_, '_> {
    fn button(&self, title: impl Into<String>, msg: Value, kind: u8) -> AnyElement {
        let n = self.serial.get();
        self.serial.set(n + 1);
        let primary = kind == 2;
        div()
            .id(("control", n))
            .h(px(if kind == 3 { 38. } else { 30. }))
            .px(px(if kind == 0 { 7. } else { 10. }))
            .flex()
            .min_w_0()
            .items_center()
            .rounded(px(8.))
            .cursor_pointer()
            .text_size(px(if kind == 0 { 12. } else { 13. }))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(if primary {
                0xffffff
            } else if kind == 0 {
                MUTED
            } else {
                INK
            }))
            .when(primary, |s| s.bg(rgb(ACCENT)))
            .when(kind == 3, |s| s.bg(rgb(0xffffff)).shadow_sm())
            .when(kind != 0, |s| s.flex_1())
            .hover(move |s| s.bg(rgb(if primary { 0x413880 } else { HOVER })))
            .child(div().truncate().child(title.into()))
            .on_click(
                self.cx
                    .listener(move |view, _, _, cx| view.act(msg.clone(), cx)),
            )
            .into_any_element()
    }
    fn b(&self, label: impl Into<String>, msg: Value) -> AnyElement {
        self.button(label, msg, 0)
    }
    fn line(&self, label: impl Into<String>, msg: Value) -> AnyElement {
        self.button(label, msg, 1)
    }
    fn main(&self, label: impl Into<String>, msg: Value) -> AnyElement {
        self.button(label, msg, 2)
    }
    fn group(&self, items: Vec<AnyElement>) -> AnyElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .w_full()
            .children(items)
            .into_any_element()
    }
    fn title(&self, text: impl Into<String>) -> AnyElement {
        div()
            .pt_2()
            .px_1()
            .flex_none()
            .text_size(px(11.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(ACCENT))
            .child(text.into())
            .into_any_element()
    }
    fn note(&self, text: impl Into<String>) -> AnyElement {
        div()
            .px_1()
            .flex_none()
            .text_size(px(12.))
            .text_color(rgb(MUTED))
            .child(text.into())
            .into_any_element()
    }
    fn item(&self, text: impl Into<String>, next: Value) -> AnyElement {
        self.group(vec![self.line(text, next)])
    }
}
fn label_room(room: &Value) -> String {
    clean(name(&room["name"]))
}
impl Ui<'_, '_> {
    fn screens(&self, p: &Panel) -> Vec<AnyElement> {
        let mut v = Vec::new();
        let s = p.s();
        let room = p.room();
        let cur = num(&s["current"]);
        let here = p.here();
        let id = p.selected;
        if let Some((title, msg)) = &p.confirm {
            v.push(self.title("CONFIRM"));
            v.push(self.note(title.clone()));
            v.push(self.group(vec![
                self.line("Cancel", command("cancel")),
                self.main(
                    if msg["op"] == "commit" {
                        "Import"
                    } else {
                        "Continue"
                    },
                    command("accept"),
                ),
            ]));
            return v;
        }
        if let Some(f) = &p.form {
            if f.msg["op"] == "navigate" {
                return self.palette(p, f);
            }
            v.push(self.title(f.prompt.clone()));
            for (i, (hint, _)) in f.fields.iter().enumerate() {
                if f.fields.len() > 1 {
                    v.push(self.note(hint.clone()))
                }
                let active = f.active == i;
                v.push(
                    div()
                        .flex_none()
                        .bg(rgb(0xffffff))
                        .p_2()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(rgb(if active { ACCENT } else { HOVER }))
                        .child(self.editor(p, f, i, false, hint, 14.))
                        .into_any_element(),
                );
            }
            v.push(self.group(vec![
                self.line("Cancel", command("cancel")),
                self.main("Apply   ↵", command("submit")),
            ]));
            return v;
        }
        match p.page.as_str() {
            "spaces" => {
                v.push(self.item(
                    "＋   New folder",
                    field("New folder", "", command("addFolder")),
                ));
                for folder in list(&room["folders"]) {
                    v.push(self.group(vec![
                        self.line(
                            label_room(folder),
                            field(
                                "Rename folder",
                                name(&folder["name"]),
                                json!({"op":"editFolder","id":folder["id"]}),
                            ),
                        ),
                        self.b(
                            "Ungroup",
                            ask(
                                "Ungroup the links in this folder?",
                                json!({"op":"deleteFolder","id":folder["id"]}),
                            ),
                        ),
                    ]));
                }
                v.push(self.title("SPACES"));
                for r in list(&s["spaces"]) {
                    v.push(self.group(vec![self.button(
                        label_room(r),
                        json!({"op":"space","id":r["id"]}),
                        if r["id"] == cur { 3 } else { 1 },
                    )]))
                }
                v.push(self.item(
                    "＋   New Space",
                    field(
                        "New Space",
                        "",
                        json!({"op":"addSpace","theme":list(&s["spaces"]).len()%6}),
                    ),
                ));
                v.push(self.item(
                    "Rename this Space",
                    field(
                        "Edit Space",
                        name(&room["name"]),
                        json!({"op":"editSpace","theme":room["theme"]}),
                    ),
                ));
                v.push(self.title("COLOR"));
                for (idx, theme) in ["Iris", "Lagoon", "Apricot", "Moss", "Rose", "Fog"]
                    .iter()
                    .enumerate()
                {
                    v.push(self.item(
                        format!("{}  {theme}", if room["theme"] == idx { "◆" } else { "◇" }),
                        json!({"op":"editSpace","text":room["name"],"theme":idx}),
                    ));
                }
                v.push(self.item("Manage profiles", page("profiles")));
                if list(&s["spaces"]).len() > 1 {
                    v.push(self.item(
                        "Delete this Space",
                        ask(
                            "Remove this Space and archive its links?",
                            command("deleteSpace"),
                        ),
                    ))
                }
            }
            "tab" | "move" => {
                let t = p.tab(id);
                if t.is_null() {
                    v.push(self.note("This link was removed."));
                    return v;
                }
                let live = p
                    .live()
                    .iter()
                    .find(|l| l["local"] == id)
                    .unwrap_or(&Value::Null);
                v.push(self.title(label(t)));
                v.push(self.note(clean(name(&t["url"]))));
                if p.page == "tab" {
                    v.push(self.item(
                        "Rename",
                        field("Tab name", &label(t), json!({"op":"rename","id":id})),
                    ));
                    v.push(self.item("Copy address", json!({"op":"copy","text":t["url"]})));
                    v.push(self.item(
                        if t["pin"].is_string() {
                            "Unpin"
                        } else {
                            "Pin tab"
                        },
                        json!({"op":"pin","id":id}),
                    ));
                    v.push(self.item("Add to Favorites", json!({"op":"favorite","id":id})));
                    if t["pin"].is_string() {
                        v.push(self.item("Reset to pinned address", json!({"op":"reset","id":id})));
                        v.push(self.item("Update pinned address", json!({"op":"setPin","id":id})));
                    }
                    v.push(self.item("Move or reorder…", json!({"op":"beginMove","id":id})));
                    for (caption, mode) in [
                        ("Peek", "peek"),
                        ("Little Cove", "little"),
                        ("Private window", "private"),
                    ] {
                        v.push(self.item(
                            caption,
                            json!({"op":"navigate","mode":mode,"text":t["url"]}),
                        ));
                    }
                    v.push(self.item("Open alongside current tab", json!({"op":"split","id":id})));
                    if live["sleep"] == true {
                        v.push(self.item(
                            "Unload background page",
                            ask(
                                "Unload this tab? Unsaved changes may be lost.",
                                browser("sleep", live),
                            ),
                        ));
                    }
                    if !live.is_null() {
                        v.push(
                            self.group(
                                [75, 100, 125, 150]
                                    .into_iter()
                                    .map(|z| {
                                        self.b(
                                            format!("{z}%"),
                                            json!({"op":"zoom","id":id,"value":z}),
                                        )
                                    })
                                    .collect(),
                            ),
                        );
                    }
                    v.push(self.item(
                        "Remove and archive",
                        ask(
                            "Remove this tab from the workspace?",
                            json!({"op":"remove","id":id}),
                        ),
                    ));
                } else {
                    v.push(self.title("FOLDERS"));
                    for f in list(&room["folders"]) {
                        v.push(self.item(
                            label_room(f),
                            json!({"op":"place","id":id,"space":cur,"value":f["id"],"pin":true}),
                        ))
                    }
                    v.push(self.title("SPACES"));
                    for r in list(&s["spaces"]) {
                        v.push(self.item(label_room(r),json!({"op":"place","id":id,"space":r["id"],"pin":t["pin"].is_string()})))
                    }
                    v.push(self.title("MOVE BEFORE"));
                    for next in list(&s["tabs"]).iter().filter(|x| {
                        x["space"] == t["space"] && x["folder"] == t["folder"] && x["id"] != id
                    }) {
                        v.push(self.item(label(next),json!({"op":"place","id":id,"space":t["space"],"value":t["folder"],"before":next["id"],"pin":t["pin"].is_string()})))
                    }
                }
            }
            "archive" => {
                v.push(self.item(
                    "Clear inactive Today tabs",
                    ask("Archive other Today tabs in this Space?", command("clear")),
                ));
                if list(&s["archive"]).is_empty() {
                    v.push(self.note("Closed tabs will appear here."))
                }
                for t in list(&s["archive"]).iter().rev() {
                    v.push(self.item(
                        format!("↶   {}", label(t)),
                        json!({"op":"restore","id":t["id"]}),
                    ))
                }
                v.push(self.item(
                    "Empty archive",
                    ask("Permanently remove all archived links?", command("empty")),
                ))
            }
            "traffic" => return self.traffic(p),
            "rule" => {
                let rule = &s["rules"][id as usize];
                v.push(self.title("CHOOSE DESTINATION"));
                for (target, space, title) in [
                    ("current", 0, "Current Space".into()),
                    ("little", 0, "Little Cove".into()),
                    ("peek", 0, "Peek".into()),
                ]
                .into_iter()
                .chain(
                    list(&s["spaces"])
                        .iter()
                        .map(|r| ("space", num(&r["id"]), label_room(r))),
                ) {
                    v.push(self.title(title));
                    for (key, caption) in [
                        ("domain", "Domain and subdomains"),
                        ("host", "Exact host"),
                        ("prefix", "URL prefix"),
                        ("contains", "Contains"),
                        ("any", "Any URL"),
                    ] {
                        v.push(self.item(caption,form(caption,json!([["Pattern",rule["pattern"]],["Optional source",rule["source"]]]),
                         json!({"op":"saveRule","id":id,"edit":!rule.is_null(),"rule":{"target":target,"space":space,"enabled":true,"kind":key}}))));
                    }
                }
            }
            "profiles" => {
                v.push(self.title("LOGIN PROFILE"));
                v.push(self.note("Each profile has separate website data. Save your work before changing profiles."));
                for r in list(&s["profiles"]) {
                    v.push(self.item(
                        format!(
                            "{}   {}",
                            if r["id"] == room["profile"] {
                                "●"
                            } else {
                                "○"
                            },
                            label_room(r)
                        ),
                        ask(
                            "Assign this profile to the current Space?",
                            json!({"op":"changeIdentity","id":r["id"]}),
                        ),
                    ));
                }
                v.push(self.item(
                    "New profile",
                    field("Profile name", "", command("createIdentity")),
                ));
                v.push(self.item(
                    "Rename current profile",
                    field("Profile name", "", command("renameIdentity")),
                ));
            }
            "boosts" => {
                v.push(self.title("BOOSTS"));
                let host = name(&here["site"]);
                if num(&here["local"]) != 0 && !host.is_empty() {
                    let old = list(&s["boosts"])
                        .iter()
                        .find(|b| b["host"] == host && b["profile"] == room["profile"]);
                    v.push(self.item(
                        format!("Edit CSS for {host}"),
                        field(
                            "CSS",
                            old.map(|b| name(&b["css"])).unwrap_or_default(),
                            json!({"op":"saveBoost","profile":room["profile"],"host":host}),
                        ),
                    ));
                }
                v.push(self.note("Click the Cove toolbar icon on the site to authorize your CSS. Avoid sensitive sites."));
                for (i, b) in list(&s["boosts"])
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| b["profile"] == room["profile"])
                {
                    v.push(self.group(vec![
                        self.line(
                            format!(
                                "{}  {}",
                                if b["enabled"] == true { "●" } else { "○" },
                                name(&b["host"])
                            ),
                            json!({"op":"toggleBoost","id":i}),
                        ),
                        self.b("Remove", json!({"op":"deleteBoost","id":i})),
                    ]));
                }
            }
            "sync" => {
                v.push(self.title("ENCRYPTED DEVICE SYNC"));
                if p.data["paired"] == true {
                    v.push(self.item("Refresh shared folder", command("syncNow")));
                    if !p.secret.is_empty() {
                        v.push(self.note(p.secret.clone()));
                        v.push(self.item("Hide key", command("hideKey")));
                    } else {
                        v.push(self.item("Reveal pairing key", command("showKey")))
                    }
                    for who in list(&p.peers["peers"]) {
                        v.push(self.item(
                            format!("Merge {}", label_room(who)),
                            ask(
                                "Add this device’s links and Easels?",
                                json!({"op":"mergePeer","text":who["id"]}),
                            ),
                        ));
                    }
                    v.push(self.item("Disconnect", command("disconnect")));
                } else {
                    v.push(self.note("Choose a dedicated folder you already sync. Leave the key blank to create a new pairing. Keep your key private."));
                    v.push(self.item(
                        "Pair a device",
                        form(
                            "Pair devices",
                            json!([["Device name", ""], ["Pairing key", ""]]),
                            command("pairDevices"),
                        ),
                    ));
                }
            }
            "boards" => {
                v.push(self.title("EASELS"));
                v.push(self.item("＋   New Easel", command("board")));
                for b in list(&s["boards"]) {
                    v.push(self.group(vec![
                        self.line(name(&b["title"]), json!({"op":"board","id":b["id"]})),
                        self.b("Export", json!({"op":"exportBoard","id":b["id"]})),
                        self.b(
                            "×",
                            ask(
                                "Delete this Easel?",
                                json!({"op":"removeBoard","id":b["id"]}),
                            ),
                        ),
                    ]))
                }
            }
            "canvas" => return self.easel(p),
            "prefs" => {
                let protection = &here["protection"];
                if let Some(enabled) = protection["enabled"].as_bool() {
                    let host = name(&protection["host"]);
                    let exception = name(&protection["exception"]);
                    let change = |op: &str| {
                        json!({"op":"protection","action":op,"live":here["id"],
                            "site":host,"exception":exception})
                    };
                    v.push(self.title("THIRD-PARTY TRACKING SCRIPTS"));
                    v.push(if enabled {
                        self.item(
                            "Blocking on · Turn off for this profile",
                            change("trackingOff"),
                        )
                    } else {
                        self.item(
                            "Blocking off · Turn on for this profile",
                            change("trackingOn"),
                        )
                    });
                    if enabled && !host.is_empty() {
                        if exception.is_empty() {
                            v.push(self.item(format!("Allow on {host}"), ask(
                                &format!("Allow tracking scripts on {host} and its subdomains in this profile?"),
                                change("allowTrackers"),
                            )));
                        } else {
                            v.push(self.item(
                                format!("Remove exception for {exception}"),
                                change("blockTrackers"),
                            ));
                        }
                    }
                    v.push(self.note(
                        "Applies to regular windows. Reload open pages for changes to take effect.",
                    ));
                }
                let pref = |engine: &Value, hours: &Value| json!({"op":"preferences","text":engine,"value":hours,"clock":s["clock24"]});
                v.push(self.title("SEARCH ENGINE"));
                for engine in ["DuckDuckGo", "Google", "Bing"] {
                    v.push(self.item(
                        format!(
                            "{}  {engine}",
                            if s["engine"] == engine { "●" } else { "○" }
                        ),
                        pref(&json!(engine), &s["hours"]),
                    ))
                }
                v.push(self.title("CLOCK"));
                v.push(self.item(if s["clock24"]==true{"Use 12-hour clock"}else{"Use 24-hour clock"},json!({"op":"preferences","text":s["engine"],"value":s["hours"],"clock":s["clock24"]!=true})));
                v.push(self.title("ARCHIVE INACTIVE TABS"));
                for (hours, title) in [
                    (0, "Never"),
                    (12, "12 hours"),
                    (24, "One day"),
                    (168, "One week"),
                    (720, "30 days"),
                ] {
                    v.push(self.item(
                        format!("{}   {title}", if s["hours"] == hours { "●" } else { "○" }),
                        pref(&s["engine"], &json!(hours)),
                    ));
                }
                v.push(self.title(concat!(
                    "COVE LAB ",
                    env!("CARGO_PKG_VERSION"),
                    " · UPDATES"
                )));
                let update = &p.data["updates"];
                if let Some(enabled) = update["enabled"].as_bool() {
                    v.push(self.note(name(&update["status"]).to_owned()));
                    v.push(self.item(
                        if enabled {
                            "Turn off automatic updates"
                        } else {
                            "Enable automatic updates"
                        },
                        json!({"op":"updatesToggle","value":!enabled}),
                    ));
                    if enabled && update["busy"] == false {
                        v.push(self.item("Check for updates", command("checkUpdate")));
                    }
                } else {
                    v.push(
                        self.note("Managed in the main profile of a packaged Chromium preview."),
                    );
                }
            }
            "extensions" => {
                if !list(&p.browser["actions"]).is_empty() {
                    v.push(self.title("PINNED ACTIONS"));
                    for (i, t) in list(&p.browser["actions"]).iter().enumerate() {
                        let title = name(t)
                            .lines()
                            .map(clean)
                            .filter(|line| !line.is_empty())
                            .collect::<Vec<_>>()
                            .join(" · ");
                        v.push(
                            self.control(pinned_action(i, t))
                                .h(px(38.))
                                .px(px(10.))
                                .gap(px(10.))
                                .bg(rgb(0xffffff))
                                .child(p.action_icon(t))
                                .child(div().truncate().child(title))
                                .into_any_element(),
                        );
                    }
                }
                if p.browser["extensions"] == true {
                    v.push(self.item("All extensions and pin settings", native("extensions")));
                }
                if p.window_only() {
                    v.push(self.note("Only extensions available in this window appear here. Manage extensions and private access from a regular window."));
                    return v;
                }
                v.push(self.title("EXTENSION LIBRARY"));
                v.push(self.item("Manage extensions", browser("extensions", here)));
                v.push(self.item("Browse the Chrome Web Store", browser("store", here)));
                if !name(&here["listing"]).is_empty() {
                    v.push(self.item("Download extension package", browser("package", here)))
                }
            }
            "activity" => {
                for (title, op) in [
                    ("History", "history"),
                    ("Downloads", "downloads"),
                    ("Bookmarks", "bookmarks"),
                    ("Clear site data", "privacy"),
                ] {
                    v.push(self.item(title, browser(op, here)))
                }
            }
            _ => {
                v.push(self.title("WORKSPACE"));
                for (title, dest) in [
                    ("Spaces & themes", "spaces"),
                    ("Air Traffic Control", "traffic"),
                    ("Login profiles", "profiles"),
                    ("Boosts", "boosts"),
                    ("Easels", "boards"),
                    ("Device sync", "sync"),
                    ("Archive", "archive"),
                    ("Preferences", "prefs"),
                ] {
                    v.push(self.item(title, page(dest)));
                }
                v.push(self.group(vec![
                    self.line("Import links", command("import")),
                    self.line("Export", command("export")),
                ]));
                v.push(self.title("BROWSER"));
                for (title, op) in [
                    ("New window", "window"),
                    ("New private window", "private"),
                    ("Extensions", "extensions"),
                    ("Web Store", "store"),
                    ("Downloads", "downloads"),
                    ("History", "history"),
                    ("Bookmarks", "bookmarks"),
                    ("Clear site data", "privacy"),
                    ("Memory saver", "performance"),
                    ("Chromium settings", "settings"),
                ] {
                    v.push(self.item(title, browser(op, here)));
                }
                v.push(self.item("Little Cove", nav("little", "")));
                v.push(self.item("Peek", nav("peek", "")));
            }
        }
        v
    }
}

#[cfg(not(target_os = "macos"))]
include!("desktop_panel.rs");
#[cfg(not(target_os = "macos"))]
include!("desktop_input.rs");
include!("shell.rs");
include!("toolbar.rs");
include!("palette.rs");
include!("editor.rs");
include!("routing.rs");
include!("drag.rs");
include!("easel.rs");
