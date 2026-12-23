// Native text services speak UTF-16. The shared editor stores UTF-8 offsets.
// Never expose pairing fields through the platform's surrounding-text API.
use std::ops::Range;
fn byte_at(text: &str, offset: usize) -> Option<usize> {
    let mut n = 0;
    for (i, c) in text.char_indices() {
        if n == offset {
            return Some(i);
        }
        n += c.len_utf16();
        if n > offset {
            return None;
        }
    }
    (n == offset).then_some(text.len())
}
impl Panel {
    fn active_editor(&mut self) -> Option<&mut Form> {
        if let Some(form) = self.form.as_mut() {
            return Some(form);
        }
        self.route_focus.map(|_| &mut self.route)
    }
}
impl gpui::EntityInputHandler for Panel {
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let f = self.active_editor()?;
        if f.msg["op"] == "pairDevices" {
            return None;
        }
        let text = &f.fields.get(f.active)?.1;
        text.get(byte_at(text, r.start)?..byte_at(text, r.end)?)
            .map(String::from)
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<gpui::UTF16Selection> {
        let f = self.active_editor()?;
        let t = &f.fields.get(f.active)?.1;
        let r = f.selection();
        let start = t[..r.start].encode_utf16().count();
        let end = t[..r.end].encode_utf16().count();
        Some(gpui::UTF16Selection {
            range: start..end,
            reversed: f.cursor == Some(r.start),
        })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let f = self
            .form
            .as_ref()
            .or_else(|| self.route_focus.map(|_| &self.route))?;
        if f.marked.is_empty() {
            return None;
        }
        let start = f.fields.get(f.active)?.1[..f.selection().start]
            .encode_utf16()
            .count();
        Some(start..start + f.marked.encode_utf16().count())
    }
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(f) = self.active_editor() {
            f.marked.clear();
            cx.notify()
        }
    }
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(f) = self.active_editor() else {
            return;
        };
        if let Some(r) = range
            && f.marked.is_empty()
        {
            let raw = &f.fields[f.active].1;
            let (Some(a), Some(b)) = (byte_at(raw, r.start), byte_at(raw, r.end)) else {
                return;
            };
            if a > b {
                return;
            }
            f.selected = false;
            f.anchor = Some(a);
            f.cursor = Some(b);
        }
        if !text.is_empty() && text.chars().all(char::is_control) {
            return;
        }
        self.key(text, 32, cx);
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.key(text, 64, cx);
    }
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        bounds: Bounds<gpui::Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<gpui::Pixels>> {
        let [x, y] = self.caret.get();
        Some(Bounds::new(
            point(px(x as f32), px(y as f32)),
            size(px(1.), bounds.size.height),
        ))
    }
    fn character_index_for_point(
        &mut self,
        _: gpui::Point<gpui::Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

#[test]
fn native_offsets_preserve_surrogate_pairs() {
    let text = "a🚲è";
    assert_eq!(byte_at(text, 2), None);
    assert_eq!(byte_at(text, 3), Some(5));
    assert_eq!(byte_at(text, 4), Some(text.len()));
    assert_eq!(byte_at(text, 5), None);
}
