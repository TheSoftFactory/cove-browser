//! Chromium owns NSApplication. Each browser surface owns a GPUI root view.
mod art;
pub mod desk;
#[cfg(not(target_os = "macos"))]
mod desktop_engine;
#[cfg(not(target_os = "macos"))]
pub mod desktop_host;
mod extensions;
#[cfg(target_os = "macos")]
mod host;
mod panel;
#[cfg(target_os = "macos")]
pub mod updates;
#[cfg(not(target_os = "macos"))]
#[path = "desktop_updates.rs"]
pub mod updates;
#[rustfmt::skip]
#[allow(clippy::collapsible_if, reason = "Shared modules must compile with the preview’s 2021 edition")]
#[path = "../../src/import.rs"]
mod import;
#[rustfmt::skip]
#[allow(clippy::collapsible_if, reason = "Shared modules must compile with the preview’s 2021 edition")]
#[path = "../../src/model.rs"]
pub mod model;
#[rustfmt::skip]
#[allow(clippy::collapsible_if, reason = "Shared modules must compile with the preview’s 2021 edition")]
#[path = "../../src/profile.rs"]
#[allow(dead_code)]
pub mod profile;
#[rustfmt::skip]
#[allow(clippy::collapsible_if, reason = "Shared modules must compile with the preview’s 2021 edition")]
#[path = "../../src/security.rs"]
#[allow(dead_code)]
pub mod security;
mod wire;
#[rustfmt::skip]
#[allow(clippy::collapsible_if, reason = "Shared modules must compile with the preview’s 2021 edition")]
#[path = "../../src/workspace.rs"]
pub mod workspace;


use gpui::{App, ApplicationHandle, WindowHandle};
use panel::Panel;
use serde_json::Value;
use std::{
    cell::{OnceCell, RefCell},
    collections::{HashMap, HashSet},
    rc::Rc,
};

thread_local! {
    static LINKS:RefCell<std::collections::VecDeque<Value>>=RefCell::default();
    static APP:OnceCell<ApplicationHandle>=const{OnceCell::new()};
    static REQUESTED:RefCell<HashSet<u32>>=RefCell::default();
    static WINDOWS:RefCell<HashMap<u32,WindowHandle<Panel>>>=RefCell::default();
    static DIRTY:RefCell<HashSet<u32>>=RefCell::default();
    static MODES:RefCell<HashMap<u32,u32>>=RefCell::default();
    static COMMANDS:RefCell<HashMap<u32,u32>>=RefCell::default();
    static SNAPSHOT:RefCell<Rc<Value>>=RefCell::default();
    static TX:OnceCell<async_channel::Sender<Value>>=const{OnceCell::new()};
}
pub fn take_panel_damage(id: u32) -> bool {
    DIRTY.with_borrow_mut(|d| d.remove(&id))
}
pub fn take_menu_action(id: u32) -> u32 {
    COMMANDS.with_borrow_mut(|m| m.remove(&id).unwrap_or_default())
}
fn changed(id: u32) {
    DIRTY.with_borrow_mut(|d| d.insert(id));
}
fn menu(id: u32, action: u32) {
    COMMANDS.with_borrow_mut(|m| m.insert(id, action));
    changed(id)
}
/// Web URLs only. Hold early launch events in memory until a regular
/// browser window is known, so a private window cannot receive these links.
pub fn incoming_link(address: &str, source: &str) {
    let Some(url) = model::web(address) else {
        return;
    };
    LINKS.with_borrow_mut(|q| {
        if q.len() < 32 {
            q.push_back(
                serde_json::json!({"op":"external","text":url,"source":model::label(source)}),
            );
        }
    });
    send_links();
}
fn send_links() {
    if LINKS.with_borrow(|q| q.is_empty()) {
        return;
    }
    let window = SNAPSHOT.with_borrow(|s| {
        s["windows"]
            .as_array()?
            .iter()
            .filter(|w| w["type"] == "normal")
            .max_by_key(|w| w["focused"] == true)?["id"]
            .as_u64()
    });
    let Some(win) = window else { return };
    TX.with(|slot| {
        let Some(tx) = slot.get() else { return };
        LINKS.with_borrow_mut(|q| {
            while let Some(m) = q.front_mut() {
                m["win"] = win.into();
                if tx.try_send(m.clone()).is_err() {
                    break;
                }
                q.pop_front();
            }
        })
    });
}
fn deliver(event: Value, cx: &mut App) {
    if event["event"] == "update" {
        SNAPSHOT.with_borrow_mut(|s| *s = Rc::new(event["value"].clone()));
        send_links();
    }
    let handles: Vec<_> = WINDOWS.with_borrow(|views| views.values().copied().collect());
    for h in handles {
        let _ = h.update(cx, |p, _, cx| p.receive(&event, cx));
    }
}
fn with_panel<T: Default>(
    id: u32,
    call: impl FnOnce(&mut Panel, &mut gpui::Window, &mut gpui::Context<Panel>) -> T,
) -> T {
    let handle = WINDOWS.with_borrow(|m| m.get(&id).copied());
    APP.with(|slot| {
        slot.get()
            .zip(handle)
            .and_then(|(app, h)| app.update(|cx| h.update(cx, call).ok()))
            .unwrap_or_default()
    })
}
#[cfg(target_os = "macos")]
pub fn attach_panel(id: u32) {
    APP.with(|app| {
        let app = app.get_or_init(panel::run);
        if !REQUESTED.with_borrow_mut(|set| set.insert(id)) {
            return;
        }
        app.update(|cx| {
            let task = panel::open(id, cx);
            cx.spawn(async move |cx| {
                if let Ok(handle) = task.await {
                    if REQUESTED.with_borrow(|set| set.contains(&id)) {
                        WINDOWS.with_borrow_mut(|m| m.insert(id, handle));
                        changed(id);
                    } else {
                        let _ = handle.update(cx, |_, w, _| w.remove_window());
                    }
                }
            })
            .detach()
        });
    });
}
pub fn detach_panel(id: u32) {
    REQUESTED.with_borrow_mut(|set| set.remove(&id));
    with_panel(id, |_, w, cx| {
        art::show_scene(id, false, cx);
        w.remove_window()
    });
    WINDOWS.with_borrow_mut(|m| m.remove(&id));
    take_panel_damage(id);
    take_menu_action(id);
    MODES.with_borrow_mut(|m| m.remove(&id));
}
#[allow(
    clippy::too_many_arguments,
    reason = "AppKit passes the window and inset geometry as plain integers through the bridge"
)]
pub fn panel_geometry(
    id: u32,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    sidebar: i32,
    footer: i32,
    key: bool,
) {
    with_panel(id, |p, _, cx| {
        p.geometry([left, top, width, height], [sidebar, footer], key, cx)
    });
}
pub fn panel_caret(id: u32) -> u64 {
    with_panel(id, |p, _, _| {
        let [x, y] = p.caret.get();
        ((x.max(0) as u64) << 32) | y.max(0) as u64
    })
}
pub fn panel_key(id: u32, text: &str, mods: u32) -> bool {
    with_panel(id, |p, _, cx| p.key(text, mods, cx))
}
pub fn toolbar_state(id: u32, json: &str) {
    if json.len() > 1_048_576 {
        return;
    }
    if let Ok(state) = serde_json::from_str::<Value>(json) {
        with_panel(id, |p, _, cx| p.toolbar_state(state, cx));
    }
}
pub fn take_toolbar_action(id: u32) -> String {
    with_panel(id, |p, _, _| {
        p.toolbar_action
            .take()
            .map(|v| v.to_string())
            .unwrap_or_default()
    })
}
pub fn rendered_tabs(id: u32) -> usize {
    with_panel(id, |p, _, _| p.count())
}

pub fn panel_mode(id: u32) -> u32 {
    MODES.with_borrow(|m| m.get(&id).copied().unwrap_or_default())
}
pub fn set_clock(id: u32, short: &str, long: &str, date: &str) {
    with_panel(id, |p, _, cx| {
        p.time = [short.into(), long.into(), date.into()];
        if panel_mode(id) != 0 {
            p.repaint(cx)
        }
    });
}
pub fn render_fixture(_id: u32, _path: &str) -> bool {
    #[cfg(feature = "visual-test")]
    return with_panel(_id, |_, w, _| match w.render_to_image() {
        Ok(img) => img.save(_path).is_ok(),
        Err(e) => {
            eprintln!("Render failed: {e}");
            false
        }
    });
    #[cfg(not(feature = "visual-test"))]
    false
}
