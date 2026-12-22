#[derive(Clone)]
struct TabDrag {
    id: u64,
    title: String,
}
impl Render for TabDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(185.))
            .truncate()
            .rounded(px(9.))
            .bg(rgb(0xffffff))
            .shadow_md()
            .text_size(px(13.))
            .px(px(12.))
            .py(px(7.))
            .child(self.title.clone())
    }
}
type Control = gpui::Stateful<gpui::Div>;
impl Ui<'_, '_> {
    fn destination(
        &self,
        button: Control,
        space: u64,
        folder: u64,
        pin: bool,
        before: u64,
    ) -> Control {
        button.drag_over::<TabDrag>(|s,_,_,_|s.bg(rgb(0xeae8ff)).border_1().border_color(rgb(ACCENT)))
            .on_drop(self.cx.listener(move|p,drag:&TabDrag,_,cx|{
                let t=p.tab(drag.id);
                if before==drag.id || t.is_null(){return}
                let profile=|id:u64|list(&p.s()["spaces"]).iter().find(|r|r["id"]==id).map_or(0,|r|num(&r["profile"]));
                let change=json!({"op":"place","id":drag.id,"space":space,"value":folder,"pin":pin,"before":before});
                if profile(num(&t["space"]))!=profile(space) {
                    p.act(ask("Move this link to a different login profile? Cove will close the live page and keep its link. Save any work first.",change),cx)
                }else{p.act(change,cx)}
            }))
    }
    fn sortable(&self, button: Control, t: &Value) -> Control {
        let id = num(&t["id"]);
        if id == 0 {
            return button;
        }
        self.destination(
            button,
            num(&t["space"]),
            num(&t["folder"]),
            t["pin"].is_string(),
            id,
        )
        .on_drag(
            TabDrag {
                id,
                title: label(t),
            },
            |drag, _, _, cx| cx.new(|_| drag.clone()),
        )
    }
}
