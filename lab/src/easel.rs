// Easel coordinates are the same points used by Cove's standalone HTML export.
use crate::workspace::Drawing;
const INKS: [u32; 6] = [0xaa6400, 0x1766a8, 0xb33a6e, 0x167240, 0x6440be, 0x262136];
const PAPER: [u32; 6] = [0xffe390, 0xb8dff7, 0xfac2d1, 0xb6e7c9, 0xd6cefb, 0xffffff];
#[derive(Default)]
pub(super) struct Sketch {
    ink: usize,
    pencil: bool,
    drawing: bool,
    lines: Rc<Vec<Drawing>>,
    moving: Option<(usize, [i32; 2])>,
    origin: Rc<Cell<gpui::Point<gpui::Pixels>>>,
    count: usize,
}
impl Sketch {
    fn load(source: &mut Value) -> Self {
        let lines: Vec<Drawing> =
            serde_json::from_value(source["strokes"].take()).unwrap_or_default();
        Self {
            count: lines.iter().map(|l| l.points.len()).sum(),
            lines: Rc::new(lines),
            ..Self::default()
        }
    }
    fn undo(&mut self) {
        self.drawing = false;
        if let Some(line) = Rc::make_mut(&mut self.lines).pop() {
            self.count = self.count.saturating_sub(line.points.len());
        }
    }
    fn position(&self, point: gpui::Point<gpui::Pixels>) -> [i32; 2] {
        let d = point - self.origin.get();
        [
            (f32::from(d.x).round() as i32).clamp(0, 2560),
            (f32::from(d.y).round() as i32).clamp(0, 1900),
        ]
    }
    fn draw(&mut self, [x, y]: [i32; 2], start: bool) {
        if start {
            self.drawing = self.pencil && self.lines.len() < 500 && self.count < 60000;
            if self.drawing {
                Rc::make_mut(&mut self.lines).push(Drawing {
                    color: self.ink as u8,
                    points: vec![],
                });
            }
        }
        if self.drawing
            && self.count < 60000
            && let Some(line) = Rc::make_mut(&mut self.lines).last_mut()
        {
            let pt = [x as u16, y as u16];
            if line.points.len() < 2000 && line.points.last() != Some(&pt) {
                line.points.push(pt);
                self.count += 1;
            }
        }
    }
}
impl Panel {
    fn stop_drawing(&mut self) {
        self.sketch.drawing = false;
        self.sketch.moving = None;
    }
}
impl Ui<'_, '_> {
    fn easel(&self, p: &Panel) -> Vec<AnyElement> {
        let mut buttons = vec![
            self.b(
                "＋ Note",
                form(
                    "New card",
                    json!([["Note", ""], ["Optional URL", ""]]),
                    json!({"op":"card","id":1000}),
                ),
            ),
            self.b("＋ Current tab", command("captureTab")),
            self.b(
                if p.sketch.pencil {
                    "✓ Pencil"
                } else {
                    "Pencil"
                },
                command("pencil"),
            ),
            self.b("Undo", command("undoLine")),
        ];
        for (i, color) in INKS.into_iter().enumerate() {
            buttons.push(
                self.control(json!({"op":"penColor","id":i}))
                    .size(px(20.))
                    .rounded_full()
                    .justify_center()
                    .bg(rgb(color))
                    .text_color(rgb(0xffffff))
                    .hover(move |s| s.bg(rgb(color)).opacity(0.8))
                    .when(p.sketch.ink == i, |s| s.child("✓"))
                    .into_any_element(),
            )
        }
        let origin = p.sketch.origin.clone();
        let lines = p.sketch.lines.clone();
        let mut board = div()
            .id("easel-paper")
            .relative()
            .w(px(2560.))
            .h(px(1900.))
            .bg(rgb(0xf3f2fa))
            .child(
                gpui::canvas(
                    move |bounds, _, _| {
                        origin.set(bounds.origin);
                    },
                    move |bounds, _, window, _| {
                        for line in lines.iter().filter(|l| l.points.len() > 1) {
                            let mut path = gpui::PathBuilder::stroke(px(3.));
                            for (i, [x, y]) in line.points.iter().enumerate() {
                                let pt = bounds.origin + point(px(*x as f32), px(*y as f32));
                                if i == 0 {
                                    path.move_to(pt)
                                } else {
                                    path.line_to(pt)
                                }
                            }
                            if let Ok(path) = path.build() {
                                window.paint_path(path, rgb(INKS[line.color as usize % 6]));
                            }
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                self.cx.listener(|p, e: &gpui::MouseDownEvent, _, cx| {
                    let pos = p.sketch.position(e.position);
                    p.sketch.draw(pos, true);
                    p.repaint(cx);
                }),
            )
            .on_mouse_move(self.cx.listener(|p, e: &gpui::MouseMoveEvent, _, cx| {
                if !e.dragging() {
                    p.stop_drawing();
                    return;
                }
                let [x, y] = p.sketch.position(e.position);
                if let Some((i, [dx, dy])) = p.sketch.moving {
                    if let Some(card) = p.board["cards"].get_mut(i) {
                        card["x"] = json!((x - dx).clamp(0, 2300));
                        card["y"] = json!((y - dy).clamp(0, 1650));
                    }
                } else if p.sketch.drawing {
                    p.sketch.draw([x, y], false)
                } else {
                    return;
                }
                p.repaint(cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                self.cx.listener(|p, _, _, _| p.stop_drawing()),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                self.cx.listener(|p, _, _, _| p.stop_drawing()),
            );
        for (i, c) in list(&p.board["cards"]).iter().enumerate() {
            let (x, y) = (num(&c["x"]) as i32, num(&c["y"]) as i32);
            let handle = div()
                .flex_1()
                .cursor_move()
                .text_size(px(12.))
                .text_color(rgb(MUTED))
                .child("⠿   Move")
                .on_mouse_down(
                    MouseButton::Left,
                    self.cx.listener(move |p, e: &gpui::MouseDownEvent, _, cx| {
                        let [mx, my] = p.sketch.position(e.position);
                        p.sketch.moving = Some((i, [mx - x, my - y]));
                        cx.stop_propagation()
                    }),
                );
            let mut actions = vec![
                self.b(
                    "Edit",
                    form(
                        "Edit card",
                        json!([["Note", c["text"]], ["Optional URL", c["url"]]]),
                        json!({"op":"card","id":i}),
                    ),
                ),
                self.b("Color", json!({"op":"cardColor","id":i})),
            ];
            if !name(&c["url"]).is_empty() {
                actions.push(self.b("Open", json!({"op":"navigate","text":c["url"]})))
            }
            board = board.child(
                div()
                    .absolute()
                    .left(px(x as f32))
                    .top(px(y as f32))
                    .w(px(234.))
                    .rounded(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(12.))
                    .bg(rgb(PAPER[num(&c["color"]) as usize % 6]))
                    .shadow_sm()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div().flex().items_center().child(handle).child(
                            self.glyph("x", json!({"op":"removeCard","id":i}))
                                .size(px(21.)),
                        ),
                    )
                    .child(
                        div()
                            .max_h(px(140.))
                            .overflow_hidden()
                            .child(name(&c["text"]).to_owned()),
                    )
                    .child(self.group(actions)),
            );
        }
        vec![
            self.group(vec![
                self.line(
                    format!("{}    ✎", name(&p.board["title"])),
                    field(
                        "Easel name",
                        name(&p.board["title"]),
                        command("renameBoard"),
                    ),
                ),
                self.b("Cancel", page("boards")),
                self.main("Save Easel", command("saveBoard")),
            ]),
            self.group(buttons),
            div()
                .id("easel-viewport")
                .overflow_scroll()
                .w_full()
                .h(px(380.))
                .rounded(px(13.))
                .flex_none()
                .child(board)
                .into_any_element(),
        ]
    }
}
#[cfg(test)]
mod sketch_tests {
    use super::*;
    #[test]
    fn preserves_strokes_and_limits_on_undo() {
        let mut board = json!({"strokes":[{"color":5,"points":[[10,10],[20,20]]}]});
        let mut pen = Sketch::load(&mut board);
        pen.pencil = true;
        pen.draw([0, 0], true);
        for i in 1..2400 {
            pen.draw([i, 20], false)
        }
        assert_eq!(pen.count, 2002);
        pen.undo();
        assert_eq!(pen.lines[0].color, 5);
        assert_eq!(pen.count, 2);
        assert_eq!(pen.lines.len(), 1);
    }
}
