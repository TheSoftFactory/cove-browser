//! Native, event-driven panel. Chrome owns the main run loop.
mod host;
mod panel;
mod wire;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
static DIRTY: AtomicBool = AtomicBool::new(true);
pub fn take_panel_damage() -> bool {
    DIRTY.swap(false, Ordering::AcqRel)
}
fn changed() {
    DIRTY.store(true, Ordering::Release);
}
static TABS: AtomicUsize = AtomicUsize::new(0);
pub fn rendered_tabs() -> usize {
    TABS.load(Ordering::Relaxed)
}

thread_local! {
    static APP:std::cell::OnceCell<gpui::ApplicationHandle>=const {std::cell::OnceCell::new()};
}
pub fn attach_panel() {
    APP.with(|app| {
        app.get_or_init(panel::run);
    });
}
