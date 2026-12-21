use super::{EventLoopProxy, Message};
use muda::{
    accelerator::{Accelerator, Code::*, Modifiers},
    Menu, MenuEvent, MenuItem, PredefinedMenuItem as P, Submenu,
};

pub fn install(proxy: EventLoopProxy<Message>) -> muda::Result<Menu> {
    let cmd = Modifiers::META;
    let shift = cmd | Modifiers::SHIFT;
    let shortcut = |id, name, mods, code| {
        MenuItem::with_id(id, name, true, Some(Accelerator::new(mods, code)))
    };
    let app = Submenu::with_items(
        "Cove",
        true,
        &[
            &P::about(None, None),
            &MenuItem::with_id("updates", "Check for Updates…", true, None),
            &shortcut("settings", "Settings…", cmd, Comma),
            &P::separator(),
            &P::hide(None),
            &P::hide_others(None),
            &P::show_all(None),
            &P::separator(),
            &P::quit(None),
        ],
    )?;
    let file = Submenu::with_items(
        "File",
        true,
        &[
            &shortcut("private", "New Private Window…", shift, KeyP),
            &shortcut("new", "New Tab", cmd, KeyT),
            &shortcut("space", "New Space…", shift, KeyN),
            &shortcut("folder", "New Folder…", shift, KeyF),
            &shortcut("close", "Close Tab", cmd, KeyW),
            &shortcut("restore", "Reopen Closed Tab", shift, KeyT),
            &P::separator(),
            &MenuItem::with_id("import", "Import Arc or Bookmarks…", true, None),
            &MenuItem::with_id("export", "Export Links…", true, None),
        ],
    )?;
    let edit = Submenu::with_items(
        "Edit",
        true,
        &[
            &P::undo(None),
            &P::redo(None),
            &P::separator(),
            &P::cut(None),
            &P::copy(None),
            &P::paste(None),
            &P::select_all(None),
            &P::separator(),
            &shortcut("find", "Find on Page", cmd, KeyF),
        ],
    )?;
    let view = Submenu::with_items(
        "View",
        true,
        &[
            &shortcut("side", "Toggle Sidebar", cmd, KeyS),
            &shortcut("split", "Toggle Split View", shift, KeyD),
            &shortcut("tools", "Workspace Tools…", shift, KeyK),
            &MenuItem::with_id("traffic", "Air Traffic Control…", true, None),
            &MenuItem::with_id("boards", "Easels…", true, None),
            &MenuItem::with_id("boost", "Boosts…", true, None),
            &shortcut("archive", "View Archive", shift, KeyA),
            &P::separator(),
            &shortcut("zoomIn", "Zoom In", cmd, Equal),
            &shortcut("zoomOut", "Zoom Out", cmd, Minus),
            &shortcut("resetZoom", "Actual Size", cmd, Digit0),
            &P::separator(),
            &P::fullscreen(None),
        ],
    )?;
    let tab = Submenu::with_items(
        "Tab",
        true,
        &[
            &shortcut("address", "Edit Address", cmd, KeyL),
            &shortcut("pin", "Toggle Pin", cmd, KeyD),
            &shortcut("back", "Back", cmd, BracketLeft),
            &shortcut("forward", "Forward", cmd, BracketRight),
            &shortcut("reload", "Reload", cmd, KeyR),
            &shortcut("next", "Next Tab", shift, BracketRight),
            &shortcut("prev", "Previous Tab", shift, BracketLeft),
            &P::separator(),
            &shortcut("home", "Start Page", shift, KeyH),
        ],
    )?;
    let window = Submenu::with_items("Window", true, &[&P::minimize(None), &P::maximize(None)])?;
    let menu = Menu::with_items(&[&app, &file, &edit, &view, &tab, &window])?;
    menu.init_for_nsapp();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event| {
        let _ = proxy.send_event(Message::Key(event.id.0));
    })));
    Ok(menu)
}
