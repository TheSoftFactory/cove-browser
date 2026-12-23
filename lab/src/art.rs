//! Raster assets exported from Cove's offline scene and icon paths.
//! Share icons across windows. Release the much larger Start Page image
//! after the last window displaying it has switched to a document.
use gpui::{App, Img, RenderImage, Task, img};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

thread_local! {
    static ART:RefCell<HashMap<&'static str,Arc<RenderImage>>>=RefCell::default();
    static SCENE: RefCell<Scene> = RefCell::default();
}

#[derive(Default)]
struct Scene {
    windows: HashSet<u32>,
    release: Option<Task<()>>,
}

impl Scene {
    fn last_hidden(&mut self, id: u32, visible: bool) -> bool {
        if visible {
            self.windows.insert(id);
            // Dropping a pending task cancels the release on rapid switches.
            self.release = None;
            false
        } else {
            self.windows.remove(&id) && self.windows.is_empty()
        }
    }
}

pub(super) fn show_scene(id: u32, visible: bool, cx: &App) {
    SCENE.with_borrow_mut(|scene| {
        if scene.last_hidden(id, visible) {
            scene.release = Some(cx.spawn(async move |cx| {
                cx.background_executor().timer(Duration::from_secs(5)).await;
                cx.update(|cx| {
                    if SCENE.with_borrow(|scene| scene.windows.is_empty())
                        && let Some(image) = ART.with_borrow_mut(|cache| cache.remove("landscape"))
                    {
                        cx.drop_image(image, None);
                        #[cfg(feature = "visual-test")]
                        eprintln!("COVE scene released");
                    }
                });
            }));
        }
    });
}
pub(super) fn art(key: &'static str) -> Img {
    ART.with_borrow_mut(|cache| {
        img(cache
            .entry(key)
            .or_insert_with(|| {
                #[cfg(feature = "visual-test")]
                if key == "landscape" {
                    eprintln!("COVE scene decoded");
                }
                let bytes: &[u8] = match key {
                    "archive" => include_bytes!("../art/archive.png"),
                    "back" => include_bytes!("../art/back.png"),
                    "boards" => include_bytes!("../art/boards.png"),
                    "boost" => include_bytes!("../art/boost.png"),
                    "calendar.google.com" => include_bytes!("../art/calendar.google.com.png"),
                    "check" => include_bytes!("../art/check.png"),
                    "clock" => include_bytes!("../art/clock.png"),
                    "copy" => include_bytes!("../art/copy.png"),
                    "cove-light" => include_bytes!("../art/cove-light.png"),
                    "cove" => include_bytes!("../art/cove.png"),
                    "devices" => include_bytes!("../art/devices.png"),
                    "down" => include_bytes!("../art/down.png"),
                    "edit" => include_bytes!("../art/edit.png"),
                    "export" => include_bytes!("../art/export.png"),
                    "folder" => include_bytes!("../art/folder.png"),
                    "forward" => include_bytes!("../art/forward.png"),
                    "github.com" => include_bytes!("../art/github.com.png"),
                    "globe" => include_bytes!("../art/globe.png"),
                    "home" => include_bytes!("../art/home.png"),
                    "import-light" => include_bytes!("../art/import-light.png"),
                    "import" => include_bytes!("../art/import.png"),
                    "landscape" => include_bytes!("../art/landscape.png"),
                    "little" => include_bytes!("../art/little.png"),
                    "lock" => include_bytes!("../art/lock.png"),
                    "mail.google.com" => include_bytes!("../art/mail.google.com.png"),
                    "minus" => include_bytes!("../art/minus.png"),
                    "more" => include_bytes!("../art/more.png"),
                    "news.ycombinator.com" => include_bytes!("../art/news.ycombinator.com.png"),
                    "open" => include_bytes!("../art/open.png"),
                    "pin" => include_bytes!("../art/pin.png"),
                    "plus" => include_bytes!("../art/plus.png"),
                    "profile" => include_bytes!("../art/profile.png"),
                    "reload" => include_bytes!("../art/reload.png"),
                    "right" => include_bytes!("../art/right.png"),
                    "search-light" => include_bytes!("../art/search-light.png"),
                    "search" => include_bytes!("../art/search.png"),
                    "side" => include_bytes!("../art/side.png"),
                    "sliders-light" => include_bytes!("../art/sliders-light.png"),
                    "sliders" => include_bytes!("../art/sliders.png"),
                    "split" => include_bytes!("../art/split.png"),
                    "star" => include_bytes!("../art/star.png"),
                    "tools-light" => include_bytes!("../art/tools-light.png"),
                    "tools" => include_bytes!("../art/tools.png"),
                    "traffic" => include_bytes!("../art/traffic.png"),
                    "undo" => include_bytes!("../art/undo.png"),
                    "up" => include_bytes!("../art/up.png"),
                    "wikipedia.org" => include_bytes!("../art/wikipedia.org.png"),
                    "work" => include_bytes!("../art/work.png"),
                    "x-light" => include_bytes!("../art/x-light.png"),
                    "x" => include_bytes!("../art/x.png"),
                    "youtube.com" => include_bytes!("../art/youtube.com.png"),
                    _ => include_bytes!("../art/globe.png"),
                };
                let mut rgba = image::load_from_memory(bytes)
                    .expect("valid Cove graphic")
                    .into_rgba8();
                for pixel in rgba.as_chunks_mut::<4>().0 {
                    pixel.swap(0, 2);
                }
                Arc::new(RenderImage::new(vec![image::Frame::new(rgba)]))
            })
            .clone())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_only_after_last_scene_leaves() {
        let mut s = Scene::default();
        assert!(!s.last_hidden(7, true));
        assert!(!s.last_hidden(7, true));
        assert!(!s.last_hidden(9, true));
        assert!(!s.last_hidden(7, false));
        assert!(!s.last_hidden(7, false));
        assert!(s.last_hidden(9, false));
        assert!(!s.last_hidden(9, false));
        assert!(!s.last_hidden(7, true));
        assert!(s.last_hidden(7, false));
    }
}
