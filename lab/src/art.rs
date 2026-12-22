//! Raster assets exported from Cove's offline scene and icon paths.
//! Decode once per UI thread and reuse the texture across all windows.
use gpui::{Img, RenderImage, img};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

thread_local! {
    static ART:RefCell<HashMap<&'static str,Arc<RenderImage>>>=RefCell::default();
}
pub(super) fn art(key: &'static str) -> Img {
    ART.with_borrow_mut(|cache| {
        img(cache
            .entry(key)
            .or_insert_with(|| {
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
