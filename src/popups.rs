//! Related native webviews preserve the browser's real WindowProxy, origin
//! checks, cookie store and native postMessage delivery.
use super::*;
use std::{cell::RefCell, rc::Rc};
use tao::{event_loop::EventLoopWindowTarget, window::WindowId};
use wry::NewWindowFeatures;

const LIMIT: usize = 3;
const COOLDOWN: Duration = Duration::from_secs(2);

#[derive(Default)]
struct Queue {
    spare: Option<Host>,
    pending: Option<Popup>,
    allowed: Vec<Id>,
    last: Option<Instant>,
    serial: u64,
}
#[derive(Default)]
pub struct Pool {
    queue: Rc<RefCell<Queue>>,
    windows: Vec<Popup>,
}
struct Popup {
    view: WebView,
    host: Host,
    source: Id,
    serial: u64,
    private: bool,
    origin: String,
}
fn allowed(url: &str) -> bool {
    url.is_empty() || url == "about:blank" || security::may_navigate(url)
}
fn origin(url: &str) -> String {
    if security::may_navigate(url) {
        if let Ok(u) = url::Url::parse(url) {
            return u.origin().ascii_serialization();
        }
    }
    "Blank window".into()
}
fn make_host(target: &EventLoopWindowTarget<Message>) -> Option<Host> {
    WindowBuilder::new()
        .with_visible(false)
        .with_title("Cove · Opening window…")
        .with_inner_size(LogicalSize::new(640, 720))
        .with_min_inner_size(LogicalSize::new(430, 300))
        .build(target)
        .ok()
        .map(Host::new)
}

impl Pool {
    // The engine requires a synchronous response. Reserve an empty native
    // window while the event loop owns its target, but create no idle webview.
    pub fn handler(
        &self,
        proxy: &Proxy,
        source: Id,
        private: bool,
    ) -> impl Fn(String, NewWindowFeatures) -> NewWindowResponse + 'static {
        let queue = Rc::downgrade(&self.queue);
        let proxy = proxy.clone();
        move |url, features| {
            if !allowed(&url) {
                return NewWindowResponse::Deny;
            }
            let Some(queue) = queue.upgrade() else {
                return NewWindowResponse::Deny;
            };
            let (host, serial) = {
                let Ok(mut state) = queue.try_borrow_mut() else {
                    return NewWindowResponse::Deny;
                };
                if !state.allowed.contains(&source)
                    || state.pending.is_some()
                    || state.last.is_some_and(|t| t.elapsed() < COOLDOWN)
                {
                    return NewWindowResponse::Deny;
                }
                let Some(host) = state.spare.take() else {
                    return NewWindowResponse::Deny;
                };
                state.last = Some(Instant::now());
                state.serial += 1;
                (host, state.serial)
            };
            let (w, h) = host.size();
            let load = proxy.clone();
            // No initial URL. The engine must perform the original request
            // itself, including redirects, POST bodies and opener policy.
            let builder = WebViewBuilder::new()
                .with_bounds(rect(0, 0, w, h))
                .with_devtools(false)
                .with_clipboard(false)
                .with_download_started_handler(|_, _| false)
                .with_permission_handler(|_| wry::PermissionResponse::Deny)
                .with_navigation_handler(|url| allowed(&url))
                .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
                .with_on_page_load_handler(move |event, _| {
                    let _ = load.send_event(Message::PopupLoad(
                        serial,
                        matches!(event, PageLoadEvent::Started),
                    ));
                });
            #[cfg(target_os = "macos")]
            let builder = {
                use wry::WebViewBuilderExtMacos;
                builder.with_webview_configuration(features.opener.target_configuration)
            };
            #[cfg(target_os = "windows")]
            let builder = {
                use wry::WebViewBuilderExtWindows;
                builder
                    .with_environment(features.opener.environment)
                    .with_incognito(private)
            };
            #[cfg(target_os = "linux")]
            let builder = {
                use wry::WebViewBuilderExtUnix;
                builder.with_related_view(features.opener.webview)
            };
            let Ok(view) = host.child(builder) else {
                let _ = proxy.send_event(Message::PopupLoad(serial, false));
                return NewWindowResponse::Deny;
            };
            #[cfg(target_os = "macos")]
            let webview = {
                use wry::WebViewExtMacOS;
                view.webview().into_super()
            };
            #[cfg(target_os = "windows")]
            let webview = {
                use wry::WebViewExtWindows;
                view.webview()
            };
            #[cfg(target_os = "linux")]
            let webview = {
                use gtk::prelude::WidgetExt;
                use wry::WebViewExtUnix;
                let child = view.webview();
                let end = proxy.clone();
                child.connect_destroy(move |_| {
                    let _ = end.send_event(Message::PopupEnd(serial));
                });
                child
            };
            queue.borrow_mut().pending = Some(Popup {
                view,
                host,
                source,
                serial,
                private,
                origin: String::new(),
            });
            let _ = proxy.send_event(Message::PopupLoad(serial, true));
            NewWindowResponse::Create { webview }
        }
    }
    pub fn changed(&mut self, serial: u64, loading: bool) {
        if let Some(p) = self.windows.iter_mut().find(|p| p.serial == serial) {
            p.refresh(loading);
        }
    }
    #[cfg(not(target_os = "windows"))]
    pub fn close(&mut self, serial: u64) {
        self.windows.retain(|p| p.serial != serial)
    }
    pub fn destroy(&mut self, id: WindowId) {
        self.windows.retain(|p| p.host.window.id() != id);
    }
    pub fn resize(&self, id: WindowId) {
        if let Some(p) = self.windows.iter().find(|p| p.host.window.id() == id) {
            let (w, h) = p.host.size();
            let _ = p.view.set_bounds(rect(0, 0, w, h));
        }
    }
    #[cfg(target_os = "macos")]
    pub fn shortcut(&mut self, key: &str) -> bool {
        let Some(index) = self.windows.iter().position(|p| p.host.window.is_focused()) else {
            return false;
        };
        match key {
            "close" | "escape" => {
                self.windows.remove(index);
            }
            "back" => {
                let _ = self.windows[index].view.go_back();
            }
            "forward" => {
                let _ = self.windows[index].view.go_forward();
            }
            "reload" => {
                let _ = self.windows[index].view.reload();
            }
            _ => return false,
        }
        true
    }
    pub fn tick(&mut self, proxy: &Proxy) {
        for p in &mut self.windows {
            p.refresh(false);
            #[cfg(target_os = "macos")]
            {
                let serial = p.serial;
                let done = proxy.clone();
                let _ = p
                    .view
                    .evaluate_script_with_callback("window.closed", move |result| {
                        if result == "true" {
                            let _ = done.send_event(Message::PopupEnd(serial));
                        }
                    });
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = proxy;
    }
}
impl Popup {
    fn refresh(&mut self, loading: bool) {
        let text = if loading {
            "Opening site…".into()
        } else {
            origin(&self.view.url().unwrap_or_default())
        };
        if text != self.origin {
            let mode = if self.private { "Private" } else { "Cove" };
            self.host.window.set_title(&format!("{mode} · {text}"));
            self.origin = text;
        }
    }
}
impl Browser {
    pub fn service_popups(&mut self, target: &EventLoopWindowTarget<Message>) {
        let pending = self.popups.queue.borrow_mut().pending.take();
        if let Some(mut p) = pending {
            p.refresh(false);
            p.host.window.set_visible(true);
            p.host.window.set_focus();
            let _ = p.view.focus();
            self.popups.windows.push(p);
        }
        let pages = &self.pages;
        let previews = &self.previews;
        self.popups.windows.retain(|p| {
            previews.contains_key(&p.source) || pages.values().any(|v| v.source == p.source)
        });
        let need = {
            let mut q = self.popups.queue.borrow_mut();
            q.allowed.clear();
            if self.popups.windows.len() < LIMIT {
                if !self.overlay && !self.peeking() {
                    for id in [self.session.active(), self.second] {
                        if let Some(p) = self.pages.get(&id) {
                            q.allowed.push(p.source)
                        }
                    }
                }
                for (id, p) in &self.previews {
                    if p.window.is_some() || !self.overlay {
                        q.allowed.push(*id)
                    }
                }
            }
            !q.allowed.is_empty() && q.spare.is_none()
        };
        if need {
            let spare = make_host(target);
            self.popups.queue.borrow_mut().spare = spare;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_only_blank_or_existing_navigation_policy() {
        for url in [
            "",
            "about:blank",
            "https://example.com/login",
            "http://localhost:4567/",
        ] {
            assert!(allowed(url))
        }
        for url in [
            "about:config",
            "http://example.com",
            "https://user@example.com",
            "file:///tmp/a",
            "javascript:void(0)",
            "data:text/html,hello",
        ] {
            assert!(!allowed(url))
        }
    }
    #[test]
    fn title_never_includes_callback_data() {
        assert_eq!(
            origin("https://example.org:9090/cb?code=demo#token"),
            "https://example.org:9090"
        );
        assert_eq!(origin("about:blank"), "Blank window");
    }
}
