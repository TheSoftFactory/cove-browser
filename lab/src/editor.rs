use unicode_segmentation::UnicodeSegmentation;

pub(super) struct Edit {
    value: String,
    cursor: Option<usize>,
    anchor: Option<usize>,
    selected: bool,
}

impl Form {
    fn activate(&mut self, i: usize) {
        self.active = i;
        self.selected = true;
        self.cursor = None;
        self.anchor = None;
        self.undo.clear();
        self.redo.clear();
        self.marked.clear();
        self.dragging = false;
    }
    fn selection(&self) -> std::ops::Range<usize> {
        let len = self.fields[self.active].1.len();
        if self.selected {
            return 0..len;
        }
        let pos = self.cursor.unwrap_or(len);
        let start = self.anchor.unwrap_or(pos);
        start.min(pos)..start.max(pos)
    }
    fn snapshot(&self) -> Edit {
        Edit {
            value: self.fields[self.active].1.clone(),
            cursor: self.cursor,
            anchor: self.anchor,
            selected: self.selected,
        }
    }
    fn undo(&mut self, redo: bool) {
        let Some(previous) = (if redo { &mut self.redo } else { &mut self.undo }).pop() else {
            return;
        };
        let now = self.snapshot();
        (if redo { &mut self.undo } else { &mut self.redo }).push(now);
        self.fields[self.active].1 = previous.value;
        self.cursor = previous.cursor;
        self.anchor = previous.anchor;
        self.selected = previous.selected;
        self.choice = 0;
    }
    fn handle_key(&mut self, k: &str, mods: u32, cx: &mut Context<Panel>) {
        if mods == 64 {
            self.marked = k.chars().filter(|c| !c.is_control()).take(1024).collect();
            return;
        }
        self.marked.clear();
        if mods & 1 != 0 {
            match k {
                "a" => {
                    self.cursor = None;
                    self.anchor = None;
                    self.selected = true;
                }
                "z" => self.undo(mods & 2 != 0),
                "c" | "x" if self.msg["op"] != "pairDevices" && !self.selection().is_empty() => {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                        self.fields[self.active].1[self.selection()].to_string(),
                    ));
                    if k == "x" {
                        self.edit("", 32)
                    }
                }
                "\u{f702}" | "\u{f703}" | "\u{7f}" | "\u{8}" | "\u{f728}" => self.edit(k, mods),
                _ => {}
            }
        } else {
            self.edit(k, mods)
        }
    }
    fn edit(&mut self, k: &str, mods: u32) {
        let Some((_, value)) = self.fields.get(self.active) else {
            return;
        };
        let mut range = self.selection();
        let pos = self.cursor.unwrap_or(value.len());
        let movement = |left: bool| {
            if mods & 1 != 0 {
                if left { 0 } else { value.len() }
            } else if mods & 4 != 0 {
                if left {
                    value[..pos]
                        .unicode_word_indices()
                        .next_back()
                        .map_or(0, |(i, _)| i)
                } else {
                    value[pos..]
                        .unicode_word_indices()
                        .next()
                        .map_or(value.len(), |(i, w)| pos + i + w.len())
                }
            } else if left {
                value[..pos]
                    .grapheme_indices(true)
                    .next_back()
                    .map_or(0, |(i, _)| i)
            } else {
                pos + value[pos..].graphemes(true).next().map_or(0, str::len)
            }
        };
        if mods != 32 && matches!(k, "\u{f702}" | "\u{f703}" | "\u{f729}" | "\u{f72b}") {
            let left = matches!(k, "\u{f702}" | "\u{f729}");
            let extend = mods & 2 != 0;
            let dest = if matches!(k, "\u{f729}" | "\u{f72b}") {
                if left { 0 } else { value.len() }
            } else if !extend && !range.is_empty() && mods & 1 == 0 {
                if left { range.start } else { range.end }
            } else {
                movement(left)
            };
            self.anchor =
                extend.then_some(self.anchor.unwrap_or(if self.selected { 0 } else { pos }));
            self.cursor = Some(dest);
            self.selected = false;
            self.choice = 0;
            return;
        }
        let insert = if mods != 32 && matches!(k, "\u{7f}" | "\u{8}" | "\u{f728}") {
            if range.is_empty() {
                if k == "\u{f728}" {
                    range.end = movement(false)
                } else {
                    range.start = movement(true)
                }
            }
            String::new()
        } else if mods == 32 {
            if k.len() > 48000 {
                return;
            }
            k.chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .collect()
        } else if !k.is_empty()
            && k.chars()
                .all(|c| !c.is_control() && !(0xf700..=0xf8ff).contains(&(c as u32)))
        {
            k.to_string()
        } else {
            return;
        };
        if value.len() - range.len() + insert.len() > 48000 || range.is_empty() && insert.is_empty()
        {
            return;
        }
        if self.msg["op"] != "pairDevices" {
            if self.undo.len() >= 32 {
                self.undo.remove(0);
            }
            self.undo.push(self.snapshot());
            self.redo.clear();
        }
        let end = range.start + insert.len();
        let value = &mut self.fields[self.active].1;
        value.replace_range(range, &insert);
        // An edit may join two clusters. Snap to the next legal cursor stop.
        self.cursor = Some(
            value
                .grapheme_indices(true)
                .find(|(i, _)| *i >= end)
                .map_or(value.len(), |(i, _)| i),
        );
        self.selected = false;
        self.anchor = None;
        self.choice = 0;
    }
    fn point_at(&mut self, index: usize, extend: bool, clicks: usize) {
        let text = &self.fields[self.active].1;
        let index = text
            .grapheme_indices(true)
            .find(|(i, _)| *i >= index)
            .map_or(text.len(), |(i, _)| i);
        let previous = self.cursor.unwrap_or(text.len());
        self.anchor = extend.then_some(self.anchor.unwrap_or(previous));
        self.cursor = Some(index);
        self.selected = clicks >= 3;
        if clicks == 2
            && let Some((start, word)) = text
                .split_word_bound_indices()
                .find(|(i, w)| *i + w.len() > index)
        {
            self.anchor = Some(start);
            self.cursor = Some(start + word.len());
        }
    }
}

impl Panel {
    fn edit_at(
        &mut self,
        i: usize,
        route: bool,
        layout: &std::cell::RefCell<Option<(gpui::Pixels, gpui::ShapedLine)>>,
        x: gpui::Pixels,
        press: Option<(bool, usize)>,
        cx: &mut Context<Self>,
    ) {
        let Some(f) = (if route {
            Some(&mut self.route)
        } else {
            self.form.as_mut()
        }) else {
            return;
        };
        let binding = layout.borrow();
        let Some((left, line)) = binding.as_ref() else {
            return;
        };
        if i >= f.fields.len() || !f.marked.is_empty() {
            return;
        }
        if press.is_none() && (!f.dragging || i != f.active) {
            return;
        }
        if route {
            self.route_focus = Some(i)
        }
        if f.active != i {
            f.activate(i)
        }
        if press.is_some() {
            f.dragging = true;
        }
        let (extend, clicks) = press.unwrap_or((true, 1));
        let index = if f.msg["op"] == "pairDevices" && i == 1 {
            f.fields[i].1.len()
        } else {
            line.closest_index_for_x(x - *left)
        };
        f.point_at(index, extend, clicks);
        self.repaint(cx);
    }
    fn end_selection(&mut self) {
        if let Some(f) = self.form.as_mut() {
            f.dragging = false
        }
        self.route.dragging = false;
    }
}
impl Ui<'_, '_> {
    fn editor(
        &self,
        p: &Panel,
        f: &Form,
        i: usize,
        route: bool,
        hint: &str,
        font: f32,
    ) -> gpui::Stateful<gpui::Div> {
        let active = i == f.active && (!route || p.route_focus == Some(i));
        let mut text = f.fields[i].1.clone();
        let mut range = if active { f.selection() } else { 0..0 };
        let mut cursor = if active {
            f.cursor.unwrap_or(text.len())
        } else {
            0
        };
        let composing = active && !f.marked.is_empty();
        if composing {
            text.replace_range(range.clone(), &f.marked);
            range.end = range.start + f.marked.len();
            cursor = range.end;
        }
        if f.msg["op"] == "pairDevices" && i == 1 {
            let mask = |idx| text[..idx].graphemes(true).count() * "•".len();
            cursor = mask(cursor);
            range = mask(range.start)..mask(range.end);
            text = "•".repeat(text.graphemes(true).count());
        }
        let placeholder = text.is_empty();
        if placeholder {
            text = hint.into()
        }
        let layout = Rc::new(std::cell::RefCell::new(None));
        let down = layout.clone();
        let drag = layout.clone();
        let caret = p.caret.clone();
        #[cfg(not(target_os = "macos"))]
        let target = p
            .desktop
            .as_ref()
            .filter(|_| active)
            .map(|v| (v.focus.clone(), self.cx.entity()));
        let height = px(font + 8.);
        let canvas = gpui::canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                #[cfg(not(target_os = "macos"))]
                if let Some((focus, entity)) = target {
                    window.handle_input(&focus, gpui::ElementInputHandler::new(bounds, entity), cx);
                }
                let run = gpui::TextRun {
                    len: text.len(),
                    font: window.text_style().font(),
                    color: rgb(if placeholder { MUTED } else { INK }).into(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let line = window
                    .text_system()
                    .shape_line(text.into(), px(font), &[run], None);
                let stop = line.x_for_index(cursor);
                let scroll =
                    if active && range.start == 0 && range.end == line.text.len() && !composing {
                        px(0.)
                    } else {
                        (stop - bounds.size.width + px(4.)).max(px(0.))
                    };
                let left = bounds.left() - scroll;
                let at = left + stop;
                if active {
                    caret.set([
                        f32::from(at.min(bounds.right())) as i32,
                        f32::from(bounds.bottom()) as i32,
                    ]);
                    if !range.is_empty() {
                        let from = left + line.x_for_index(range.start);
                        let to = left + line.x_for_index(range.end);
                        let top = if composing {
                            bounds.bottom() - px(2.)
                        } else {
                            bounds.top() + px(1.)
                        };
                        window.paint_quad(gpui::fill(
                            Bounds::from_corners(
                                point(from.min(to), top),
                                point(from.max(to), bounds.bottom() - px(1.)),
                            ),
                            rgb(if composing { ACCENT } else { 0xd8d5fa }),
                        ));
                    }
                    if range.is_empty() || composing {
                        window.paint_quad(gpui::fill(
                            Bounds::new(
                                point(at, bounds.top() + px(2.)),
                                size(px(1.5), height - px(4.)),
                            ),
                            rgb(ACCENT),
                        ));
                    }
                }
                let _ = line.paint(
                    point(left, bounds.top()),
                    height,
                    gpui::TextAlign::Left,
                    None,
                    window,
                    cx,
                );
                layout.replace(Some((left, line)));
            },
        )
        .w_full()
        .h(height);
        div()
            .id(("text-field", i))
            .min_w_0()
            .flex_1()
            .overflow_hidden()
            .cursor_text()
            .on_mouse_down(
                MouseButton::Left,
                self.cx.listener(move |p, e: &gpui::MouseDownEvent, _, cx| {
                    p.edit_at(
                        i,
                        route,
                        &down,
                        e.position.x,
                        Some((e.modifiers.shift, e.click_count)),
                        cx,
                    );
                    cx.stop_propagation()
                }),
            )
            .on_mouse_move(self.cx.listener(move |p, e: &gpui::MouseMoveEvent, _, cx| {
                if e.dragging() {
                    p.edit_at(i, route, &drag, e.position.x, None, cx)
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                self.cx.listener(|p, _, _, _| p.end_selection()),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                self.cx.listener(|p, _, _, _| p.end_selection()),
            )
            .child(canvas)
    }
}

#[cfg(test)]
mod editor_tests {
    use super::*;
    #[test]
    fn graphemes_delete_and_restore_as_a_unit() {
        let mut f = Form {
            fields: vec![("".into(), "👩‍👩‍👦e\u{301}🇨🇦".into())],
            ..Default::default()
        };
        f.edit("\u{7f}", 0);
        f.edit("\u{7f}", 0);
        assert_eq!(f.fields[0].1, "👩‍👩‍👦");
        f.edit("\u{f702}", 2);
        assert_eq!(f.selection(), 0..f.fields[0].1.len());
        f.edit("x", 32);
        f.undo(false);
        assert_eq!(f.fields[0].1, "👩‍👩‍👦");
        f.undo(true);
        assert_eq!(f.fields[0].1, "x");
    }
    #[test]
    fn double_click_paste_and_delete_by_word() {
        let mut f = Form {
            fields: vec![("".into(), "hello world".into())],
            ..Default::default()
        };
        f.point_at(1, false, 2);
        f.edit("new\nline", 32);
        assert_eq!(f.fields[0].1, "new line world");
        f.edit("\u{f72b}", 0);
        f.edit("\u{7f}", 4);
        assert_eq!(f.fields[0].1, "new line ");
        f.edit("\u{7f}", 1);
        assert!(f.fields[0].1.is_empty());
    }
}
