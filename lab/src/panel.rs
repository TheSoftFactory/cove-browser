use crate::wire;
use gpui::{
    App, Bounds, Context, FontWeight, TitlebarOptions, Window, WindowBounds, WindowOptions, div,
    point, prelude::*, px, rgb, size,
};
use serde_json::{Value, json};
use std::{io, thread};

const INK: u32 = 0x172e37;
const PAPER: u32 = 0xecf3f1;
const MUTED: u32 = 0x547174;
const TEAL: u32 = 0x0d675f;
const HOVER: u32 = 0xd6e7e3;

#[derive(PartialEq)]
struct Tab {
    id: u32,
    title: String,
    site: String,
    listing: String,
    active: bool,
    pinned: bool,
    loading: bool,
}
impl Tab {
    fn parse(v: &Value) -> Option<Self> {
        let name = |key: &str| {
            v[key]
                .as_str()
                .unwrap_or_default()
                .chars()
                .filter(|ch| {
                    !ch.is_control()
                        && !matches!(ch,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                })
                .take(100)
                .collect::<String>()
        };
        let mut title = name("title");
        if title.is_empty() {
            title = "New tab".to_owned();
        }
        Some(Self {
            id: u32::try_from(v["id"].as_u64()?).ok()?,
            title,
            site: name("site"),
            listing: name("listing"),
            active: v["active"] == true,
            pinned: v["pinned"] == true,
            loading: v["loading"] == true,
        })
    }
}

struct Panel {
    tabs: Vec<Tab>,
    total: usize,
    layout: Value,
    positioned: bool,
    tx: async_channel::Sender<Value>,
}

impl Panel {
    fn handle(&mut self, state: Value, cx: &mut Context<Self>) {
        let Some(rows) = state["tabs"].as_array() else {
            return;
        };
        let mut tabs: Vec<_> = rows.iter().take(800).filter_map(Tab::parse).collect();
        tabs.sort_by_key(|t| !t.pinned);
        if !tabs.is_empty() && !self.positioned {
            self.positioned = true;
            let _ = self.tx.try_send(self.layout.clone());
        }
        let total = state["total"].as_u64().unwrap_or(tabs.len() as u64) as usize;
        if tabs != self.tabs || self.total != total {
            self.tabs = tabs;
            self.total = total;
            cx.notify();
        }
    }

    fn button(&self, label: &'static str, op: &'static str, id: u32) -> impl IntoElement {
        let tx = self.tx.clone();
        let primary = op == "new";
        div()
            .id((op, id as usize))
            .flex()
            .justify_center()
            .items_center()
            .px(px(7.))
            .h(px(if primary { 36. } else { 28. }))
            .rounded(px(7.))
            .cursor_pointer()
            .text_size(px(if id == 0 { 13. } else { 16. }))
            .font_weight(FontWeight::MEDIUM)
            .when(primary, |s| s.bg(rgb(TEAL)).text_color(rgb(0xffffff)))
            .when(!primary, |s| s.text_color(rgb(MUTED)))
            .hover(move |s| s.bg(rgb(if primary { 0x06544f } else { 0xc8ded9 })))
            .child(label)
            .on_click(move |_, _, _| {
                let _ = tx.try_send(json!({"op":op,"id":id}));
            })
    }

    fn row(&self, t: &Tab) -> impl IntoElement {
        let id = t.id;
        let tx = self.tx.clone();
        let symbol = if t.loading {
            "·".into()
        } else {
            t.site
                .chars()
                .next()
                .unwrap_or('◌')
                .to_uppercase()
                .collect::<String>()
        };
        div()
            .id(("row", id as usize))
            .flex()
            .items_center()
            .px(px(5.))
            .py(px(4.))
            .rounded(px(9.))
            .when(t.active, |s| s.bg(rgb(0xffffff)).shadow_sm())
            .when(!t.active, |s| s.hover(|s| s.bg(rgb(HOVER))))
            .child(
                div()
                    .id(("select", id as usize))
                    .flex()
                    .flex_1()
                    .overflow_hidden()
                    .gap_2()
                    .items_center()
                    .cursor_pointer()
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(8.))
                            .size(px(28.))
                            .bg(rgb(if t.active { TEAL } else { 0xd5e6e2 }))
                            .text_size(px(13.))
                            .text_color(rgb(if t.active { 0xffffff } else { TEAL }))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(symbol),
                    )
                    .child(
                        div()
                            .flex_col()
                            .flex()
                            .overflow_hidden()
                            .flex_1()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(t.title.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_color(rgb(MUTED))
                                    .text_size(px(11.))
                                    .child(t.site.clone()),
                            ),
                    )
                    .on_click(move |_, _, _| {
                        let _ = tx.try_send(json!({"op":"select","id":id}));
                    }),
            )
            .child(self.button(if t.pinned { "★" } else { "☆" }, "pin", id))
            .child(self.button("×", "close", id))
    }
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let caption = if self.total > self.tabs.len() {
            format!("FIRST {} OF {}", self.tabs.len(), self.total)
        } else {
            format!("OPEN TABS     {}", self.tabs.len())
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .bg(rgb(PAPER))
            .text_color(rgb(INK))
            .p_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px_1()
                    .py_1()
                    .child(
                        div()
                            .text_size(px(23.))
                            .font_weight(FontWeight::BOLD)
                            .child("Cove"),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(TEAL))
                            .child("CHROMIUM   /   LAB"),
                    ),
            )
            .child(self.button("＋   New tab", "new", 0))
            .when_some(
                self.tabs.iter().find(|t| t.active && !t.listing.is_empty()),
                |s, t| {
                    let tx = self.tx.clone();
                    let request = json!({"op":"package","id":t.id,"listing":t.listing});
                    s.child(
                        div()
                            .id("package")
                            .bg(rgb(HOVER))
                            .rounded(px(8.))
                            .p_2()
                            .cursor_pointer()
                            .text_color(rgb(TEAL))
                            .text_size(px(13.))
                            .child("Download CRX from Google  ↗")
                            .on_click(move |_, _, _| {
                                let _ = tx.try_send(request.clone());
                            }),
                    )
                },
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_1()
                    .text_size(px(11.))
                    .text_color(rgb(MUTED))
                    .child(caption)
                    .when_some(self.tabs.iter().find(|t| t.active), |s, t| {
                        s.child(self.button("↻", "reload", t.id))
                    }),
            )
            .child(
                div()
                    .id("tabs")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .flex_1()
                    .overflow_y_scroll()
                    .children(
                        self.tabs
                            .iter()
                            .map(|tab| div().flex_none().child(self.row(tab))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .pt_2()
                    .border_t_1()
                    .border_color(rgb(0xc9dcda))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(self.button("Bookmarks", "bookmarks", 0))
                            .child(self.button("History", "history", 0))
                            .child(self.button("Downloads", "downloads", 0)),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(self.button("Extensions", "extensions", 0))
                            .child(self.button("Web Store", "store", 0))
                            .child(self.button("Settings", "settings", 0)),
                    ),
            )
    }
}

pub fn run() {
    let (tx, output) = async_channel::bounded(128);
    let (input, rx) = async_channel::bounded(8);
    thread::spawn(move || {
        let mut stdout = io::stdout().lock();
        while let Ok(value) = output.recv_blocking() {
            if wire::send(&mut stdout, &value).is_err() {
                break;
            }
        }
    });
    thread::spawn(move || {
        let mut stdin = io::stdin().lock();
        while let Ok(value) = wire::read(&mut stdin) {
            if input.send_blocking(value).is_err() {
                break;
            }
        }
    });
    gpui_platform::application().run(move |cx: &mut App| {
        let Some(screen) = cx.primary_display() else {
            cx.quit();
            return;
        };
        let visible = screen.visible_bounds();
        let width = if visible.size.width < px(1220.) {
            268.
        } else {
            292.
        };
        let bounds = Bounds::new(
            visible.origin + point(px(8.), px(8.)),
            size(px(width), visible.size.height - px(16.)),
        );
        let layout = json!({
            "op":"layout",
            "left":f32::from(visible.origin.x) as i32 + width as i32 + 16,
            "top":f32::from(visible.origin.y) as i32 + 8,
            "width":f32::from(visible.size.width) as i32 - width as i32 - 24,
            "height":f32::from(visible.size.height) as i32 - 16
        });
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Cove Lab".into()),
                ..Default::default()
            }),
            window_min_size: Some(size(px(264.), px(360.))),
            focus: false,
            ..Default::default()
        };
        cx.open_window(options, move |_, cx| {
            cx.new(move |cx| {
                cx.spawn(async move |this, cx| {
                    while let Ok(state) = rx.recv().await {
                        if this
                            .update(cx, |p: &mut Panel, cx| p.handle(state, cx))
                            .is_err()
                        {
                            return;
                        }
                    }
                    cx.update(|app| app.quit());
                })
                .detach();
                Panel {
                    tabs: Vec::new(),
                    total: 0,
                    layout,
                    positioned: false,
                    tx,
                }
            })
        })
        .detach_and_log_err(cx);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sanitize_and_bound_labels() {
        assert!(Tab::parse(&json!({"id":-1})).is_none());
        assert!(Tab::parse(&json!({"id":4294967296_u64})).is_none());
        let tab =
            Tab::parse(&json!({"id":4,"title":"a\u{202e}b\n","site":"x".repeat(1000)})).unwrap();
        assert_eq!(tab.title, "ab");
        assert_eq!(tab.site.len(), 100);
    }
}
