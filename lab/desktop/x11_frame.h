// Included in viewport.cpp after the shared command and frame types.
uint64_t now_ms() {
    timespec ts{};
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return static_cast<uint64_t>(ts.tv_sec) * 1000 + ts.tv_nsec / 1000000;
}

bool sibling(pid_t pid) {
    char path[64];
    snprintf(path, sizeof(path), "/proc/%d/status", pid);
    FILE *status = fopen(path, "r");
    if (!status) return false;
    char line[256];
    int parent = 0;
    char state = 0;
    while (fgets(line, sizeof(line), status)) {
        if (!state) sscanf(line, "State: %c", &state);
        if (!parent) sscanf(line, "PPid: %d", &parent);
        if (state && parent) break;
    }
    fclose(status);
    // The shell reaps the browser after the observer closes its pipe. A
    // zombie still answers kill(pid, 0), which would deadlock shutdown.
    return state && state != 'Z' && state != 'X' && pid != getpid() && parent == getppid();
}

struct XConnection {
    Display *display = nullptr;
    Window parent = None, child = None, root = None;
    Atom clients, type, normal, protocols, delete_window;
    pid_t browser = 0, shell = 0;

    ~XConnection() {
        if (display) XCloseDisplay(display);
    }

    // _NET_WM_PID is set by the client and can be forged. Ask the server for
    // the local process that owns this XID, including the parent XID.
    bool owned(Window window, pid_t expected) const {
        XResClientIdSpec spec{window, XRES_CLIENT_ID_PID_MASK};
        XResClientIdValue *ids = nullptr;
        long count = 0;
        XResQueryClientIds(display, 1, &spec, &count, &ids);
        if (!ids) return false;
        bool found = count == 1 && XResGetClientPid(ids) == expected;
        XResClientIdsDestroy(count, ids);
        return found;
    }

    const char *open(uintptr_t window, uint32_t pid) {
        if (window > UINT32_MAX || pid > INT32_MAX || !sibling(pid))
            return "invalid window or browser process";
        parent = window;
        browser = pid;
        shell = getppid();
        display = XOpenDisplay(nullptr);
        if (!display) return "cannot open X11 display";
        // Windows can disappear while enumerating the WM's client list.
        // Check the resulting ownership and geometry explicitly after changes.
        XSetErrorHandler([](Display *, XErrorEvent *) { return 0; });
        int major = 0, minor = 0;
        XResQueryVersion(display, &major, &minor);
        if (major < 1 || (major == 1 && minor < 2)) return "X-Resource 1.2 required";
        int event, error;
        if (!XShapeQueryExtension(display, &event, &error)) return "X11 Shape required";
        root = DefaultRootWindow(display);
        if (parent) {
            XWindowAttributes attr{};
            if (!XGetWindowAttributes(display, parent, &attr) || !owned(parent, shell))
                return "X11 parent ownership mismatch";
            root = attr.root;
            XSelectInput(display, parent, StructureNotifyMask);
        }
        clients = XInternAtom(display, "_NET_CLIENT_LIST", False);
        type = XInternAtom(display, "_NET_WM_WINDOW_TYPE", False);
        normal = XInternAtom(display, "_NET_WM_WINDOW_TYPE_NORMAL", False);
        protocols = XInternAtom(display, "WM_PROTOCOLS", False);
        delete_window = XInternAtom(display, "WM_DELETE_WINDOW", False);
        return nullptr;
    }

    // Xlib widens 32-bit properties to unsigned long on 64-bit hosts.
    unsigned long *property(Window window, Atom name, Atom expected, unsigned long &count) const {
        unsigned char *bytes = nullptr;
        unsigned long remaining = 0;
        Atom actual = None;
        int format = 0;
        if (XGetWindowProperty(display, window, name, 0, 4096, False, expected,
                               &actual, &format, &count, &remaining, &bytes) == Success &&
            actual == expected && format == 32 && count)
            return reinterpret_cast<unsigned long *>(bytes);
        XFree(bytes);
        count = 0;
        return nullptr;
    }

    std::string title(Window window) const {
        Atom actual;
        int format;
        unsigned long count, remaining;
        unsigned char *raw = nullptr;
        std::string result;
        if (XGetWindowProperty(display, window, XInternAtom(display, "_NET_WM_NAME", False),
                               0, 2048, False, AnyPropertyType, &actual, &format, &count,
                               &remaining, &raw) == Success && raw && format == 8 &&
            g_utf8_validate(reinterpret_cast<char *>(raw), count, nullptr))
            result.assign(reinterpret_cast<char *>(raw), count);
        XFree(raw);
        return result;
    }

    bool candidate(Window window, bool *mapped = nullptr) const {
        XWindowAttributes attr{};
        Window transient;
        if (!XGetWindowAttributes(display, window, &attr) || attr.override_redirect ||
            attr.c_class != InputOutput || attr.width < 64 || attr.height < 48 ||
            !owned(window, browser) || XGetTransientForHint(display, window, &transient))
            return false;
        if (mapped) *mapped = attr.map_state != IsUnmapped;
        unsigned long count = 0;
        auto types = property(window, type, XA_ATOM, count);
        bool main = types && types[0] == normal;
        XFree(types);
        if (!main) return false;
        // Floating video surfaces are always-on-top, sometimes of type NORMAL.
        auto states = property(window, XInternAtom(display, "_NET_WM_STATE", False), XA_ATOM, count);
        Atom above = XInternAtom(display, "_NET_WM_STATE_ABOVE", False);
        for (unsigned long i = 0; i < count; ++i)
            if (states[i] == above) main = false;
        XFree(states);
        return main;
    }
};

// Listen for creation as well as the WM's client list. Shape can conceal a
// client before its first presentation without changing its mapping state.
int watch(uint32_t browser) {
    XConnection x;
    if (x.open(0, browser)) return 1;
    Display *d = x.display;
    XSelectInput(d, x.root, SubstructureNotifyMask | PropertyChangeMask);
    std::set<Window> seen, concealed;
    auto inspect = [&](Window w) {
        if (seen.count(w)) return;
        bool mapped = false;
        if (!x.candidate(w, &mapped)) {
            // Transient and always-on-top hints can follow the type hint.
            if (concealed.erase(w) && x.owned(w, browser))
                XShapeCombineMask(d, w, ShapeBounding, 0, 0, None, ShapeSet);
            return;
        }
        XSelectInput(d, w, StructureNotifyMask);
        XShapeCombineRectangles(d, w, ShapeBounding, 0, 0, nullptr, 0, ShapeSet, Unsorted);
        XSync(d, False);
        if (!mapped) {
            concealed.insert(w);
            return;
        }
        if (!x.owned(w, browser)) return;
        concealed.erase(w);
        seen.insert(w);
        found(w);
    };
    bool scan = true;
    while (getppid() == x.shell && sibling(x.browser)) {
        while (XPending(d)) {
            XEvent e{};
            XNextEvent(d, &e);
            if (e.type == DestroyNotify) {
                Window w = e.xdestroywindow.window;
                seen.erase(w);
                concealed.erase(w);
            } else if (e.type == CreateNotify) {
                Window w = e.xcreatewindow.window;
                if (x.owned(w, browser) && !e.xcreatewindow.override_redirect) {
                    XSelectInput(d, w, StructureNotifyMask | PropertyChangeMask);
                    inspect(w);
                }
            } else if (e.type == MapNotify) {
                inspect(e.xmap.window);
            } else if (e.type == PropertyNotify) {
                if (e.xproperty.window == x.root) scan |= e.xproperty.atom == x.clients;
                else if (e.xproperty.atom == x.type) inspect(e.xproperty.window);
            }
        }
        if (scan) {
            scan = false;
            unsigned long count = 0;
            Window *list = x.property(x.root, x.clients, XA_WINDOW, count);
            if (!list) {
                Window root, parent;
                unsigned size = 0;
                if (XQueryTree(d, x.root, &root, &parent, &list, &size)) count = size;
            }
            for (unsigned long i = 0; i < count; ++i) inspect(list[i]);
            XFree(list);
        }
        pollfd fds[] = {{ConnectionNumber(d), POLLIN, 0}};
        if (poll(fds, 1, XPending(d) ? 0 : 400) < 0 && errno != EINTR) return 1;
    }
    return 0;
}

using Accessible = std::shared_ptr<AtspiAccessible>;
template <typename T> std::shared_ptr<T> retain_result(T *p) {
    return {p, [](T *v) { if (v) g_object_unref(v); }};
}

std::string label(const Accessible &item) {
    gchar *raw = atspi_accessible_get_name(item.get(), nullptr);
    std::string text = raw ? raw : "";
    g_free(raw);
    return text.size() <= 4096 ? text : "";
}

bool state(const Accessible &item, AtspiStateType which) {
    auto states = retain_result(atspi_accessible_get_state_set(item.get()));
    return states && atspi_state_set_contains(states.get(), which);
}

AtspiRect rectangle(const Accessible &item) {
    AtspiRect rect{};
    auto component = retain_result(atspi_accessible_get_component_iface(item.get()));
    if (component) {
        auto bounds = atspi_component_get_extents(component.get(), ATSPI_COORD_TYPE_SCREEN, nullptr);
        if (bounds) rect = *bounds;
        g_free(bounds);
    }
    return rect;
}

template<typename F> void children(const Accessible &item, int limit, F operation) {
    int count = std::min(limit, atspi_accessible_get_child_count(item.get(), nullptr));
    for (int i = 0; i < count; ++i) {
        auto node = retain_result(atspi_accessible_get_child_at_index(item.get(), i, nullptr));
        if (node) operation(node, atspi_accessible_get_role(node.get(), nullptr));
    }
}

std::string field_text(const Accessible &field) {
    auto text = retain_result(atspi_accessible_get_text_iface(field.get()));
    if (!text) return {};
    int count = atspi_text_get_character_count(text.get(), nullptr);
    if (count < 1 || count > 32768) return {};
    gchar *raw = atspi_text_get_text(text.get(), 0, count, nullptr);
    std::string result = raw ? raw : "";
    g_free(raw);
    return result;
}

bool group(AtspiRole role) {
    return role == ATSPI_ROLE_PANEL || role == ATSPI_ROLE_FILLER || role == ATSPI_ROLE_SECTION ||
           role == ATSPI_ROLE_GROUPING || role == ATSPI_ROLE_ROOT_PANE ||
           role == ATSPI_ROLE_LAYERED_PANE || role == ATSPI_ROLE_SCROLL_PANE;
}

bool button(AtspiRole role) {
    return role == ATSPI_ROLE_PUSH_BUTTON || role == ATSPI_ROLE_TOGGLE_BUTTON ||
           role == ATSPI_ROLE_PUSH_BUTTON_MENU;
}

// Walk only frame containers. A document contributes its rectangle, never
// names, links, editable content, controls or descendants.
struct FrameControls {
    Accessible address, site, extensions, menu;
    std::vector<Accessible> pins, tabs;
    AtspiRect frame{};
    int document = -1, toolbar = -1, budget = 200;
    bool incognito = false, diagnose = false;

    void trace(int depth, AtspiRole role, const Accessible &item) const {
        if (!diagnose || (role!=ATSPI_ROLE_TOOL_BAR && role!=ATSPI_ROLE_DOCUMENT_WEB)) return;
        AtspiRect r = rectangle(item);
        fprintf(stderr, "frame depth=%d role=%d rect=%d,%d,%d,%d\n",
                depth, static_cast<int>(role), r.x, r.y, r.width, r.height);
    }

    void read_bar(const Accessible &bar, int depth) {
        if (depth > 5 || --budget < 0) return;
        bool after_address = !!address;
        std::vector<Accessible> buttons;
        children(bar, 128, [&](const Accessible &item, AtspiRole role) {
            if (diagnose) {
                std::string n = button(role)?label(item):"";
                fprintf(stderr,"frame bar level=%d role=%d after=%d extensions=%d pin=%d\n",
                    depth, int(role), int(!!address), int(n.rfind("Extensions",0)==0), int(n.rfind("Cove",0)==0));
            }
            if (role == ATSPI_ROLE_ENTRY || role == ATSPI_ROLE_COMBO_BOX) {
                if (!address && retain_result(atspi_accessible_get_text_iface(item.get()))) {
                    address = item;
                    if (!buttons.empty()) site = buttons.back();
                }
            } else if (button(role)) {
                if (!depth && address) {
                    // An extension can choose any name. Only a direct toolbar
                    // button can identify the private profile or the app menu.
                    auto name = label(item);
                    if (name == "Incognito" || name == "Incognito mode" ||
                        name.rfind("Incognito (", 0) == 0 ||
                        name.find(" open Incognito windows") != std::string::npos)
                        incognito = true;
                    menu = item;
                }
                if (buttons.size() <= 100) buttons.push_back(item);
            } else if (group(role)) {
                read_bar(item, depth + 1);
            }
        });
        // Chromium keeps user-pinned actions and its menu together in a
        // separate group after the address field. The menu is always last.
        if (after_address && depth && !extensions && !buttons.empty()) {
            for (auto it=buttons.rbegin();it!=buttons.rend();++it) {
                auto name = label(*it);
                if (name == "Extensions" || name == "Extensions menu" ||
                    name.rfind("Extensions,",0)==0 || name.rfind("Extensions\n",0)==0 ||
                    name.rfind("Extensions allowed on this site", 0) == 0 ||
                    name.rfind("Extensions not allowed on this site", 0) == 0) {
                    extensions = *it;
                    pins.assign(buttons.begin(),it.base()-1);
                    break;
                }
            }
        }
    }

    void read_rows(const Accessible &list, int depth) {
        if (depth > 4 || --budget < 0) return;
        children(list, 1000, [&](const Accessible &node, AtspiRole role) {
            if (role == ATSPI_ROLE_PAGE_TAB && tabs.size() < 1000) tabs.push_back(node);
            else if (group(role)) read_rows(node, depth + 1);
        });
    }

    void read(const Accessible &node, int depth = 0) {
        if (depth > 16 || --budget < 0) return;
        children(node, 128, [&](const Accessible &item, AtspiRole role) {
            trace(depth + 1, role, item);
            if (role == ATSPI_ROLE_DOCUMENT_WEB || role == ATSPI_ROLE_DOCUMENT_FRAME) {
                AtspiRect r = rectangle(item);
                if (r.width > frame.width / 2 && r.height > 0 && r.y >= frame.y &&
                    r.y < frame.y + frame.height / 2)
                    document = std::max(document, r.y - frame.y);
            } else if (role == ATSPI_ROLE_PAGE_TAB_LIST && tabs.empty()) {
                read_rows(item, 0);
            } else if (role == ATSPI_ROLE_TOOL_BAR && !address) {
                read_bar(item, 0);
                auto r = rectangle(item);
                if (address && r.height > 0 && r.y >= frame.y)
                    toolbar = r.y + r.height - frame.y;
            } else if (group(role)) {
                read(item, depth + 1);
            }
        });
    }
};

struct Viewport : XConnection {
    Window clip = None;
    Accessible frame, pending;
    int pending_width = 0;
    int inset = -1;
    bool private_mode = false;
    bool accessibility = false, was_focused = false, shown = false;
    int missing = 0;

    bool select_window(uintptr_t handle) {
        if (!parent || !handle || handle > UINT32_MAX || !candidate(handle)) return false;
        child = handle;
        return true;
    }

    bool alive() const {
        while (XPending(display)) {
            XEvent event{};
            XNextEvent(display, &event);
            if (event.type == DestroyNotify &&
                (event.xdestroywindow.window == parent || event.xdestroywindow.window == child))
                return false;
        }
        return getppid() == shell && kill(browser, 0) == 0;
    }

    int receive(char *data, size_t capacity, bool ready) const {
        // After attachment, wake on stdin or window lifecycle events.
        pollfd fds[] = {{STDIN_FILENO, POLLIN, 0}, {ConnectionNumber(display), POLLIN, 0}};
        int status = poll(fds, 2, XPending(display) ? 0 : (ready ? 200 : 40));
        if (status < 0) return errno == EINTR ? 0 : -1;
        if (!fds[0].revents) return 0;
        ssize_t size = read(STDIN_FILENO, data, capacity);
        return size > 0 ? static_cast<int>(size) : -1;
    }

    Window ancestor() const {
        Window top, owner, *children = nullptr;
        unsigned int count;
        if (!XQueryTree(display, child, &top, &owner, &children, &count)) return None;
        XFree(children);
        return owner;
    }

    bool exists() const {
        XWindowAttributes attr{};
        return XGetWindowAttributes(display,child,&attr) && owned(child,browser);
    }
    bool embedded() const { return clip && ancestor() == clip; }

    bool attach() {
        if (!owned(parent, shell) || !owned(child, browser)) return false;
        XSelectInput(display, child, StructureNotifyMask);
        clip = XCreateSimpleWindow(display, parent, 0, 0, 1, 1, 0, 0, 0);
        // Only this connection may reposition the embedded child. In particular,
        // a fullscreen request cannot move it down and expose its controls.
        XSelectInput(display, clip, SubstructureRedirectMask);
        // Empty shape keeps the browser invisible but mapped. This lets
        // the active shell open a window or submit a URL from its Start Page.
        XShapeCombineRectangles(display, clip, ShapeBounding, 0, 0, nullptr, 0, ShapeSet, Unsorted);
        XMapRaised(display, clip);
        // Withdraw from the WM before reparenting, then restore the normal
        // bounding shape only inside the concealed clipping window.
        const uint64_t deadline = now_ms() + 2000;
        for (int attempt = 0; attempt < 3; ++attempt) {
            if (!owned(parent, shell) || !owned(child, browser)) return false;
            if (!XWithdrawWindow(display, child, DefaultScreen(display))) return false;
            XSync(display, False);
            while (ancestor() != root) {
                if (now_ms() >= deadline || !owned(child, browser)) return false;
                usleep(10000);
            }
            if (!owned(parent, shell) || !owned(child, browser)) return false;
            XReparentWindow(display, child, clip, 0, 0);
            if (!embedded()) continue;
            XShapeCombineMask(display, child, ShapeBounding, 0, 0, None, ShapeSet);
            // Confirm which accessibility frame follows this XID. Several
            // windows of one PID can show the very same title and content.
            XResizeWindow(display, child, 1019 + child % 171, 721 + (child / 171) % 127);
            XMapWindow(display, child);
            XSync(display, False);
            accessibility = atspi_init() == 0;
            if (accessibility) atspi_set_timeout(250, 500);
            return embedded();
        }
        return false;
    }

    void focus(Window from, Window to) const {
        Window current;
        int revert;
        XGetInputFocus(display, &current, &revert);
        if (current == from) XSetInputFocus(display, to, RevertToParent, CurrentTime);
    }

    bool layout(const Bounds &b, bool) {
        XWindowAttributes outer{}, inner{};
        if (!embedded() || !XGetWindowAttributes(display, clip, &outer) ||
            !XGetWindowAttributes(display, child, &inner)) return false;
        // Keep the clip closed until there is a trusted upper boundary.
        bool visible = b.visible && inset > 0;
        if (!visible && shown) {
            focus(child, parent);
            XShapeCombineRectangles(display, clip, ShapeBounding, 0, 0, nullptr, 0, ShapeSet, Unsorted);
            shown = false;
        }
        if (inset <= 0) return true;
        if (outer.x != b.x || outer.y != b.y || outer.width != b.width || outer.height != b.height)
            XMoveResizeWindow(display, clip, b.x, b.y, b.width, b.height);
        if (inner.x || inner.y != -inset || inner.width != b.width ||
            inner.height != b.height + inset)
            XMoveResizeWindow(display, child, 0, -inset, b.width, b.height + inset);
        if (inner.map_state == IsUnmapped) XMapWindow(display, child);
        if (visible && !shown) {
            XShapeCombineMask(display, clip, ShapeBounding, 0, 0, None, ShapeSet);
            focus(parent, child);
            shown = true;
        }
        XFlush(display);
        return embedded() && XGetWindowAttributes(display, child, &inner) &&
               inner.y == -inset && inner.width == b.width && inner.height == b.height + inset &&
               XGetWindowAttributes(display, clip, &outer) &&
               outer.x == b.x && outer.y == b.y && outer.width == b.width && outer.height == b.height &&
               outer.map_state != IsUnmapped;
    }

    bool bind(const XWindowAttributes &attr, bool diagnose) {
        if (diagnose) fprintf(stderr,"frame binding\n");
        if (frame) return !state(frame, ATSPI_STATE_DEFUNCT);
        auto desktop = retain_result(atspi_get_desktop(0));
        if (diagnose) fprintf(stderr,"frame desktop=%d\n",int(bool(desktop)));
        if (!desktop) return false;
        int candidates = 0;
        Accessible match;
        if (diagnose) fprintf(stderr, "frame apps=%d window=%d,%d\n",
                              atspi_accessible_get_child_count(desktop.get(), nullptr),
                              attr.width, attr.height);
        children(desktop, 512, [&](const Accessible &app, AtspiRole) {
            if (diagnose) fprintf(stderr,"frame checking app\n");
            if (atspi_accessible_get_process_id(app.get(), nullptr) != static_cast<unsigned>(browser))
                return;
            if (diagnose) fprintf(stderr,"frame checking windows\n");
            children(app, 256, [&](const Accessible &item, AtspiRole role) {
                auto r = rectangle(item);
                if (diagnose)
                    fprintf(stderr, "frame root role=%d rect=%d,%d,%d,%d\n",
                            static_cast<int>(role), r.x, r.y, r.width, r.height);
                if (role != ATSPI_ROLE_FRAME && role != ATSPI_ROLE_WINDOW) return;
                if (r.width < 64 || r.height < 48) return;
                // Use the aspect ratio as a check across physical and logical coordinates.
                if (std::abs(int64_t(r.width) * attr.height - int64_t(r.height) * attr.width)
                    > attr.width + attr.height) return;
                ++candidates;
                match = item;
            });
        });
        if (!match) return false;
        // The first ratio alone may coincide with a sibling while the new
        // frame is still starting. Require this exact AT-SPI object to
        // follow a second, distinct resize before reading any control.
        if (candidates == 1 && match == pending && pending_width != attr.width) {
            frame = std::move(match);
            pending.reset();
            return true;
        }
        pending = std::move(match);
        pending_width = attr.width;
        int width = 1000 + (attr.width + 113) % 233;
        XResizeWindow(display, child, width, attr.height);
        XFlush(display);
        return false;
    }

    Frame read_frame(FrameControls &bar) {
        Frame result;
        if (!embedded() || !owned(child, browser)) return result;
        result.caption = title(child);
        result.private_mode = private_mode;
        result.inset = inset;
        // Disposable smoke profiles can report one numerical snapshot if
        // measurement stalls. Labels, addresses and page contents stay private.
        if (inset < 0 && (++missing <= 2 || missing == 10)) {
            const char *root_path = g_getenv("COVE_LAB_ROOT");
            bar.diagnose = root_path && *root_path &&
                           g_strcmp0(g_getenv("COVE_TEST_DESKTOP"), "1") == 0;
            if (bar.diagnose) fprintf(stderr, "frame bridge=%d\n", int(accessibility));
        }
        if (!accessibility) return result;
        for (int i = 0; i < 16 && g_main_context_iteration(nullptr, FALSE); ++i) {}
        if (bar.diagnose) fprintf(stderr,"frame events done\n");
        XWindowAttributes attr{};
        if (!XGetWindowAttributes(display, child, &attr) || !bind(attr, bar.diagnose)) return result;
        bar.frame = rectangle(frame);
        if (bar.frame.width <= 0 || bar.frame.height <= 0) return result;
        bar.read(frame);
        int top = std::max(bar.document, bar.toolbar);
        if (top > 0 && top < bar.frame.height / 2 &&
            std::abs(int64_t(bar.frame.width) * attr.height -
                     int64_t(bar.frame.height) * attr.width) <= attr.width + attr.height)
            inset = (top * attr.height + bar.frame.height - 1) / bar.frame.height;
        result.inset = inset;
        private_mode |= bar.incognito;
        result.private_mode = private_mode;
        result.menu = !!bar.menu;
        result.site = !!bar.site;
        result.extensions = !!bar.extensions;
        if (bar.address) result.url = field_text(bar.address);
        for (const auto &node : bar.pins) result.actions.push_back(label(node));
        for (const auto &node : bar.tabs)
            result.tabs.emplace_back(label(node), state(node, ATSPI_STATE_SELECTED));
        return result;
    }

    Frame read_frame() {
        FrameControls bar;
        Frame result = read_frame(bar);
        bool focused = bar.address && state(bar.address, ATSPI_STATE_FOCUSED) && active();
        if (focused && !was_focused) {
            focus(child, parent);
            result.location_focus = true;
        }
        was_focused = focused;
        return result;
    }

    // XSendEvent is addressed exclusively to the selected child. No input
    // injection into the desktop, root window or another application's focus.
    KeyCode lookup(KeySym symbol) const {
        int first, last;
        XDisplayKeycodes(display, &first, &last);
        XKeyEvent event{};
        event.display = display;
        for (int level = 0; level <= 1; ++level) {
            for (int code = first; code <= last; ++code) {
                event.keycode = code;
                if (XLookupKeysym(&event, level) == symbol) return code;
            }
        }
        return 0;
    }

    bool key(KeySym symbol, unsigned modifiers = 0) const {
        XEvent e{};
        e.xkey.display = display;
        e.xkey.window = child;
        e.xkey.root = root;
        e.xkey.same_screen = True;
        e.xkey.keycode = lookup(symbol);
        e.xkey.state = modifiers;
        if (!e.xkey.keycode) return false;
        e.type = KeyPress;
        if (!XSendEvent(display, child, False, KeyPressMask, &e)) return false;
        e.type = KeyRelease;
        XSendEvent(display, child, False, KeyReleaseMask, &e);
        XFlush(display);
        return true;
    }

    bool active() const {
        if (!owned(child, browser) || !owned(parent, shell) || !embedded()) return false;
        Window target;
        int revert;
        XGetInputFocus(display, &target, &revert);
        return target == child;
    }

    void visit(const Accessible &address, const std::string &url) const {
        if (!address || (url.rfind("https://", 0) && url.rfind("http://", 0))) return;
        if (!key(XK_l, ControlMask)) return;
        for (int i = 0; i < 25 && !state(address, ATSPI_STATE_FOCUSED); ++i) usleep(10000);
        if (!active() || !state(address, ATSPI_STATE_FOCUSED)) return;
        auto edit = retain_result(atspi_accessible_get_editable_text_iface(address.get()));
        if (!edit || !atspi_editable_text_set_text_contents(edit.get(), url.c_str(), nullptr)) {
            // Some ATK providers expose the omnibox as Text only. Resolve
            // printable URL characters against this display's keyboard map.
            if (url.size() > 4096) return;
            for (unsigned char c : url) {
                if (c < 32 || c > 126) return;
                XKeyEvent e{};
                e.display = display;
                e.keycode = lookup(c);
                if (!e.keycode) return;
                unsigned mask = XLookupKeysym(&e, 0) == c ? 0 : ShiftMask;
                if (XLookupKeysym(&e, mask ? 1 : 0) != c || !key(c, mask)) return;
            }
        }
        for (int i = 0; i < 25 && field_text(address) != url; ++i) usleep(10000);
        if (active() && state(address, ATSPI_STATE_FOCUSED) && field_text(address) == url)
            key(XK_Return);
    }

    void perform(const Action &a) {
        if (inset <= 0) return;
        struct RestoreFocus {
            const Viewport &view;
            ~RestoreFocus() {
                if (!view.shown) view.focus(view.child, view.parent);
            }
        } restore{*this};
        focus(parent, child);
        if (!active()) return;
        if (a.op == "new") { key(XK_t, ControlMask); return; }
        if (a.op == "window") { key(XK_n, ControlMask); return; }
        if (a.op == "private") { key(XK_n, ControlMask | ShiftMask); return; }
        if (a.op == "close") { key(XK_w, ControlMask); return; }
        if (a.op == "reload") { key(XK_r, ControlMask); return; }
        if (a.op == "back") { key(XK_Left, Mod1Mask); return; }
        if (a.op == "forward") { key(XK_Right, Mod1Mask); return; }
        FrameControls bar;
        auto value = read_frame(bar);
        if (!active()) return;
        if (a.op == "visit" || a.op == "visitNew") {
            if (a.op == "visitNew") {
                if (!key(XK_t, ControlMask)) return;
                for (int i = 0; i < 20; ++i) {
                    usleep(15000);
                    FrameControls next;
                    if (read_frame(next).tabs.size() > value.tabs.size()) {
                        if (active()) visit(next.address, a.text);
                        return;
                    }
                }
            } else visit(bar.address, a.text);
            return;
        }
        Accessible target;
        if (a.op == "site") target = bar.site;
        if (a.op == "menu") target = bar.menu;
        if (a.op == "extensions") target = bar.extensions;
        if (a.op == "activate" && a.index < bar.tabs.size() &&
            value.tabs[a.index].first == a.text) target = bar.tabs[a.index];
        if (a.op == "pinned" && a.index < bar.pins.size() &&
            value.actions[a.index] == a.text) target = bar.pins[a.index];
        if (!target) return;
        auto action = retain_result(atspi_accessible_get_action_iface(target.get()));
        if (action && active()) atspi_action_do_action(action.get(), 0, nullptr);
    }

    void close_browser() const {
        if (!child || !owned(child, browser)) return;
        if (test_run()) fprintf(stderr,"frame requesting close\n");
        if (active() && key(XK_w,ControlMask|ShiftMask)) return;
        XEvent event{};
        event.xclient.type = ClientMessage;
        event.xclient.window = child;
        event.xclient.message_type = protocols;
        event.xclient.format = 32;
        event.xclient.data.l[0] = delete_window;
        event.xclient.data.l[1] = CurrentTime;
        XSendEvent(display, child, False, NoEventMask, &event);
        XFlush(display);
    }
};
