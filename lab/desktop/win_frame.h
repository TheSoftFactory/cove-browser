// Included by viewport.cpp. All HWNDs belong to one launch of this profile.
uint64_t now_ms() { return GetTickCount64(); }

DWORD owner(HWND window) {
    DWORD pid = 0;
    GetWindowThreadProcessId(window, &pid);
    return pid;
}

DWORD launcher(DWORD browser) {
    HANDLE snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if (snapshot == INVALID_HANDLE_VALUE) return 0;
    PROCESSENTRY32W entry{};
    entry.dwSize = sizeof(entry);
    DWORD ours = 0, theirs = 0;
    for (BOOL ok = Process32FirstW(snapshot, &entry); ok; ok = Process32NextW(snapshot, &entry)) {
        if (entry.th32ProcessID == GetCurrentProcessId()) ours = entry.th32ParentProcessID;
        else if (entry.th32ProcessID == browser) theirs = entry.th32ParentProcessID;
    }
    CloseHandle(snapshot);
    return ours == theirs ? ours : 0;
}

bool browser_window(HWND window, DWORD browser) {
    if (!window || owner(window) != browser || GetWindow(window, GW_OWNER) ||
        (GetWindowLongW(window, GWL_STYLE) & WS_CHILD) ||
        (GetWindowLongW(window, GWL_EXSTYLE) &
         (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_DLGMODALFRAME))) return false;
    wchar_t name[64]{};
    // A browser or popup has a normal system menu. This excludes tooltips,
    // extension bubbles, menus and always-on-top picture-in-picture windows.
    return (GetWindowLongW(window, GWL_STYLE) & WS_SYSMENU) &&
           GetClassNameW(window, name, 64) && !wcscmp(name, L"Chrome_WidgetWin_1");
}

bool crop(HWND window, const RECT &bounds) {
    HRGN region = CreateRectRgnIndirect(&bounds);
    if (!region) return false;
    if (SetWindowRgn(window, region, TRUE)) return true; // Windows owns the region.
    DeleteObject(region);
    return false;
}

void pump() {
    MSG msg;
    while (PeekMessageW(&msg, nullptr, 0, 0, PM_REMOVE)) {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}

struct Windows {
    DWORD pid;
    std::vector<HWND> reported;
    static inline Windows *observer = nullptr;

    void inspect(HWND window, bool creating) {
        if (!browser_window(window, pid)) return;
        if (creating) {
            // Suppress the first paint without removing the WS_VISIBLE bit
            // that Chromium uses to lay out the renderer and its frame.
            crop(window, {});
            return;
        }
        if (!IsWindowVisible(window) ||
            std::find(reported.begin(), reported.end(), window) != reported.end()) return;
        if (!crop(window, {})) return;
        reported.push_back(window);
        found(reinterpret_cast<uintptr_t>(window));
    }

    static void CALLBACK event(HWINEVENTHOOK, DWORD kind, HWND window, LONG object,
                               LONG id, DWORD, DWORD) {
        if (!observer || !window || object != OBJID_WINDOW || id != CHILDID_SELF) return;
        if (kind == EVENT_OBJECT_DESTROY) {
            auto &v = observer->reported;
            v.erase(std::remove(v.begin(), v.end(), window), v.end());
        } else {
            observer->inspect(window, kind == EVENT_OBJECT_CREATE);
        }
    }

    static BOOL CALLBACK candidate(HWND window, LPARAM param) {
        reinterpret_cast<Windows *>(param)->inspect(window, false);
        return TRUE;
    }
};

int watch(uint32_t browser) {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    HANDLE process = OpenProcess(SYNCHRONIZE, FALSE, browser);
    if (!process) return 1;
    HANDLE shell = OpenProcess(SYNCHRONIZE, FALSE, launcher(browser));
    if (!shell) {
        CloseHandle(process);
        return 1;
    }
    HANDLE handles[]{process, shell};
    Windows windows{browser, {}};
    Windows::observer = &windows;
    HWINEVENTHOOK hook = SetWinEventHook(EVENT_OBJECT_CREATE, EVENT_OBJECT_SHOW, nullptr,
                                         Windows::event, browser, 0, WINEVENT_OUTOFCONTEXT);
    uint64_t next_scan = 0;
    while (WaitForMultipleObjects(2, handles, FALSE, 0) == WAIT_TIMEOUT) {
        pump();
        if (now_ms() >= next_scan) {
            EnumWindows(Windows::candidate, reinterpret_cast<LPARAM>(&windows));
            next_scan = now_ms() + (hook ? 500 : 20);
        }
        MsgWaitForMultipleObjects(2, handles, FALSE, hook ? 500 : 20, QS_ALLINPUT);
    }
    if (hook) UnhookWinEvent(hook);
    Windows::observer = nullptr;
    CloseHandle(shell);
    CloseHandle(process);
    return 0;
}

std::string utf8(const wchar_t *text, int size) {
    if (!text || size <= 0 || size > 32768) return {};
    const int n = WideCharToMultiByte(CP_UTF8, 0, text, size, nullptr, 0, nullptr, nullptr);
    std::string result(n, '\0');
    if (n) WideCharToMultiByte(CP_UTF8, 0, text, size, result.data(), n, nullptr, nullptr);
    return result;
}

VARIANT child_id(LONG id = CHILDID_SELF) {
    VARIANT v{};
    v.vt = VT_I4;
    v.lVal = id;
    return v;
}

struct Accessible {
    IAccessible *node = nullptr;
    Accessible() = default;
    Accessible(const Accessible &other) : node(other.node) { if (node) node->AddRef(); }
    Accessible &operator=(const Accessible &other) {
        if (other.node) other.node->AddRef();
        if (node) node->Release();
        node = other.node;
        return *this;
    }
    ~Accessible() { if (node) node->Release(); }

    LONG attribute(bool state) const {
        VARIANT value{};
        if (state) node->get_accState(child_id(), &value);
        else node->get_accRole(child_id(), &value);
        LONG result = value.vt == VT_I4 ? value.lVal : 0;
        VariantClear(&value);
        return result;
    }

    std::string label(bool value = false) const {
        BSTR text = nullptr;
        if (value) node->get_accValue(child_id(), &text);
        else node->get_accName(child_id(), &text);
        std::string result = utf8(text, SysStringLen(text));
        SysFreeString(text);
        // Use the same representation for both the transmitted caption and
        // the later identity check. Action names can include a second line.
        if (!value) {
            for (char &c : result)
                if (static_cast<unsigned char>(c) < 32 && c != '\n' && c != '\r') c = ' ';
        }
        return result;
    }

    bool address_focus() const {
        if (!node) return false;
        if (attribute(true)&STATE_SYSTEM_FOCUSED) return true;
        // A combo box can expose focus on its embedded editor. Restrict
        // queries to the address control, never the page or whole desktop.
        VARIANT value{};
        bool ok = false;
        if (SUCCEEDED(node->get_accFocus(&value))) {
            if (value.vt==VT_I4 && value.lVal==CHILDID_SELF) ok=true;
            if (value.vt==VT_DISPATCH && value.pdispVal) {
                Accessible field;
                value.pdispVal->QueryInterface(IID_IAccessible,reinterpret_cast<void**>(&field.node));
                if (field.node && (field.attribute(false)==ROLE_SYSTEM_TEXT ||
                    field.attribute(false)==ROLE_SYSTEM_COMBOBOX) &&
                    field.label().find("Address and search bar")==0) ok=true;
            }
        }
        VariantClear(&value);
        return ok;
    }

    void invoke() const {
        if (node && !(attribute(true) & STATE_SYSTEM_UNAVAILABLE))
            node->accDoDefaultAction(child_id());
    }
};

// Only descend through frame containers. In particular, never enter a web
// view (CLIENT), document, menu, flyout, dialog, or autocomplete list.
struct Controls {
    Frame frame;
    Accessible address, site, extensions, bar;
    std::vector<Accessible> actions, tabs;
    int frame_budget = 220, tab_budget = 1200;
    bool saw_tabs = false;

    void scan(const Accessible &item, int depth, bool toolbar, bool tab_list, bool direct = false) {
        LONG count = 0;
        if (depth > 13 || FAILED(item.node->get_accChildCount(&count))) return;
        std::vector<Accessible> buttons;
        int &budget = tab_list ? tab_budget : frame_budget;
        for (LONG i = 1; i <= count && --budget >= 0; ++i) {
            IDispatch *dispatch = nullptr;
            if (FAILED(item.node->get_accChild(child_id(i), &dispatch)) || !dispatch) continue;
            Accessible next;
            dispatch->QueryInterface(IID_IAccessible, reinterpret_cast<void **>(&next.node));
            dispatch->Release();
            if (!next.node) continue;
            LONG role = next.attribute(false);
            if (tab_list && role == ROLE_SYSTEM_PAGETAB && tabs.size() < 1000) {
                tabs.push_back(next);
                frame.tabs.emplace_back(next.label(), (next.attribute(true) & STATE_SYSTEM_SELECTED) != 0);
            } else if (role == ROLE_SYSTEM_PAGETABLIST && !saw_tabs && !toolbar) {
                saw_tabs = true;
                scan(next, depth + 1, false, true);
            } else if (role == ROLE_SYSTEM_TOOLBAR && !tab_list && !address.node) {
                scan(next, depth + 1, true, false, true);
                if (address.node) bar=next;
            } else if (role == ROLE_SYSTEM_GROUPING || role == ROLE_SYSTEM_PANE ||
                       role == ROLE_SYSTEM_APPLICATION) {
                scan(next, depth + 1, toolbar, tab_list);
            } else if (toolbar && !address.node &&
                       (role == ROLE_SYSTEM_COMBOBOX || role == ROLE_SYSTEM_TEXT)) {
                if (next.label().find("Address and search bar") != 0) continue;
                address = next;
                frame.url = address.label(true);
            } else if (toolbar && (role == ROLE_SYSTEM_PUSHBUTTON ||
                       role == ROLE_SYSTEM_BUTTONMENU || role == ROLE_SYSTEM_BUTTONDROPDOWN)) {
                std::string name = next.label();
                // Pinned extensions choose their own labels. A profile
                // indicator must be a direct child of the native toolbar.
                if (direct && address.node && (name == "Incognito" || name.find("Incognito (") == 0 ||
                    name.find(" open Incognito windows") != std::string::npos))
                    frame.private_mode = true;
                if (!address.node && name.find("View site information") == 0) site = next;
                if (name == "Extensions" || name == "Extensions menu" ||
                    name.find("Extensions,") == 0 ||
                    name.find("Extensions allowed on this site") == 0 ||
                    name.find("Extensions not allowed on this site") == 0) {
                    extensions = next;
                    actions = buttons;
                }
                buttons.push_back(next);
            }
        }
    }

    explicit Controls(HWND window) {
        wchar_t title[2048]{};
        int size = GetWindowTextW(window, title, 2048);
        frame.caption = utf8(title, size);
        Accessible root;
        if (SUCCEEDED(AccessibleObjectFromWindow(window, OBJID_CLIENT, IID_IAccessible,
                                                reinterpret_cast<void **>(&root.node))) && root.node)
            scan(root, 0, false, false);
        // The renderer HWND may be hidden or replaced while switching pages.
        // Measure the bottom of the actual address toolbar as a second bound.
        RECT rect{};
        LONG x=0,y=0,width=0,height=0;
        if (bar.node && GetWindowRect(window,&rect) &&
            SUCCEEDED(bar.node->accLocation(&x,&y,&width,&height,child_id())) &&
            width>0 && height>0 && y>=rect.top && y+height<(rect.bottom+rect.top)/2)
            frame.inset=y+height-rect.top;
        frame.site = site.node != nullptr;
        frame.extensions = extensions.node != nullptr;
        frame.menu = address.node != nullptr;
        for (auto &button : actions) {
            if (frame.actions.size() == 100) break;
            frame.actions.push_back(button.label());
        }
    }
};

struct Viewport {
    HWND parent = nullptr, child = nullptr, clip = nullptr;
    DWORD shell = 0, browser = 0;
    HANDLE process = nullptr;
    int toolbar_top=-1,visit_stage=0;
    bool initialized = false, visible = false, private_mode = false, location = false;
    HWINEVENTHOOK changes = nullptr;

    ~Viewport() {
        if (changes) UnhookWinEvent(changes);
        if (clip && IsWindow(clip)) DestroyWindow(clip);
        if (process) CloseHandle(process);
        if (initialized) CoUninitialize();
    }

    const char *open(uintptr_t window, uint32_t pid) {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        parent = reinterpret_cast<HWND>(window);
        shell = owner(parent);
        browser = pid;
        process = OpenProcess(SYNCHRONIZE, FALSE, browser);
        if (!process || !shell || launcher(browser) != shell)
            return "window or process ownership mismatch";
        initialized = SUCCEEDED(CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED));
        return initialized ? nullptr : "could not initialize frame accessibility";
    }

    bool alive() const {
        return WaitForSingleObject(process, 0) == WAIT_TIMEOUT && owner(parent) == shell &&
               (!child || owner(child) == browser);
    }

    bool select_window(uintptr_t handle) {
        HWND window = reinterpret_cast<HWND>(handle);
        if (child || !alive() || !browser_window(window, browser)) return false;
        child = window;
        return true;
    }

    bool exists() const {return child && owner(child)==browser;}
    bool embedded() const {
        return child && clip && alive() && GetParent(clip) == parent &&
               GetParent(child) == clip && IsChild(parent, child);
    }

    int receive(char *data, DWORD capacity, bool ready) const {
        HANDLE pipe = GetStdHandle(STD_INPUT_HANDLE);
        for (int i = 0; i < (ready ? 5 : 1); ++i) {
            pump();
            DWORD size = 0;
            if (!PeekNamedPipe(pipe, nullptr, 0, nullptr, &size, nullptr)) return -1;
            if (size) {
                DWORD received = 0;
                if (!ReadFile(pipe, data, capacity, &received, nullptr) || !received) return -1;
                return static_cast<int>(received);
            }
            if (MsgWaitForMultipleObjects(1, &process, FALSE, 16, QS_ALLINPUT) != WAIT_TIMEOUT)
                break;
        }
        return 0;
    }

    // Wake the layout loop immediately when Chromium changes geometry, even
    // when the parent is stationary (e.g. F11 or returning from a video).
    static void CALLBACK changed(HWINEVENTHOOK, DWORD, HWND, LONG, LONG, DWORD, DWORD) {}

    bool attach() {
        if (!alive() || !browser_window(child, browser) || !crop(child, {})) return false;
        // A second child is the clipping boundary. Chromium can reset its own
        // window region on a frame change, but cannot reset this one.
        WNDCLASSW wc{};
        wc.hInstance = GetModuleHandleW(nullptr);
        wc.lpszClassName = L"CoveDocument";
        wc.lpfnWndProc = DefWindowProcW;
        if (!RegisterClassW(&wc)) return false;
        clip = CreateWindowExW(0, wc.lpszClassName, L"", WS_CHILD | WS_CLIPCHILDREN |
                               WS_CLIPSIBLINGS, 0, 0, 1, 1, parent, nullptr, wc.hInstance, nullptr);
        if (!clip || !crop(clip, {})) return false;
        const bool minimized = IsIconic(child);
        const bool activating = GetForegroundWindow()==child;
        LONG style = GetWindowLongW(child, GWL_STYLE);
        style &= ~(WS_POPUP | WS_OVERLAPPEDWINDOW | WS_MAXIMIZE | WS_MINIMIZE);
        style |= WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;
        LONG extended = GetWindowLongW(child, GWL_EXSTYLE);
        extended &= ~(WS_EX_APPWINDOW | WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE);
        SetLastError(0);
        if (!SetWindowLongW(child, GWL_STYLE, style) && GetLastError()) return false;
        SetLastError(0);
        if (!SetWindowLongW(child, GWL_EXSTYLE, extended) && GetLastError()) return false;
        SetParent(child, clip);
        if (!embedded()) return false;
        if (minimized) ShowWindow(child, SW_SHOWNOACTIVATE);
        if (!SetWindowRgn(child, nullptr, TRUE)) return false;
        ShowWindow(clip, SW_SHOWNA);
        if (activating && (GetForegroundWindow()==child || !GetForegroundWindow()))
            SetForegroundWindow(parent);
        changes = SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE,
                                  nullptr, changed, browser, GetWindowThreadProcessId(child, nullptr),
                                  WINEVENT_OUTOFCONTEXT);
        return embedded();
    }

    void focus(HWND target) const {
        if (GetForegroundWindow() != parent) return;
        MSG message;
        PeekMessageW(&message, nullptr, 0, 0, PM_NOREMOVE);
        DWORD from = GetCurrentThreadId(), to = GetWindowThreadProcessId(target, nullptr);
        if (to && AttachThreadInput(from, to, TRUE)) {
            if (GetForegroundWindow() == parent) SetFocus(target);
            AttachThreadInput(from, to, FALSE);
        }
    }

    // Chromium keeps a browser-owned HWND over the live WebContents. Its
    // physical bounds follow DPI, bookmark bars, popups and fullscreen changes.
    // Never inspect its accessible object or descend into the document.
    int document_top() const {
        RECT outer{};
        if (!GetWindowRect(child, &outer)) return -1;
        HWND renderer = nullptr;
        int top = -1;
        int64_t area = 0;
        while ((renderer = FindWindowExW(child, renderer, L"Chrome_RenderWidgetHostHWND", nullptr))) {
            RECT page{}, within{};
            if (owner(renderer) != browser || !(GetWindowLongW(renderer, GWL_STYLE) & WS_VISIBLE) ||
                !GetWindowRect(renderer, &page) || page.top < outer.top ||
                !IntersectRect(&within, &page, &outer)) continue;
            const auto pixels = int64_t(within.right - within.left) * (within.bottom - within.top);
            if (pixels > area && within.bottom > (outer.top + outer.bottom) / 2) {
                if (within.top==outer.top && (within.bottom<outer.bottom-1 ||
                    within.right<outer.right-1 || within.left>outer.left+1)) continue;
                area = pixels;
                top = within.top - outer.top;
            }
        }
        return top;
    }

    Frame read_frame() {
        if (!embedded()) return {};
        Controls controls(child);
        private_mode |= controls.frame.private_mode;
        controls.frame.private_mode = private_mode;
        const bool focused = controls.address.address_focus();
        if (focused && !location && visible && GetForegroundWindow() == parent) {
            focus(parent);
            controls.frame.location_focus = true;
        }
        location = focused;
        if (controls.frame.inset>0) toolbar_top=controls.frame.inset;
        int top=document_top();
        controls.frame.inset=std::max(top,toolbar_top);
        if(getenv("COVE_TEST_DESKTOP")) {
            char info[120];
            snprintf(info,sizeof(info),"visibility=%d,%d,%d focus=%d,%d top=%d,%d visit=%d",
                int(visible),int(!!IsIconic(child)),int(!!IsWindowVisible(child)),int(focused),
                int(GetForegroundWindow()==parent),top,toolbar_top,visit_stage);
            controls.frame.signal=info;
        }
        return std::move(controls.frame);
    }

    static bool matches(HWND window, HWND container, int x, int y, int width, int height) {
        RECT rect{};
        if (!GetWindowRect(window, &rect)) return false;
        POINT origin{rect.left, rect.top};
        return ScreenToClient(container, &origin) && origin.x == x && origin.y == y &&
               rect.right - rect.left == width && rect.bottom - rect.top == height &&
               (GetWindowLongW(window, GWL_STYLE) & WS_VISIBLE);
    }

    bool layout(const Bounds &b, bool first) {
        if (!embedded()) return false;
        int top = std::max(document_top(),toolbar_top);
        if (!b.visible && visible) focus(parent);
        // A zero-area region conceals the browser while leaving it mapped for
        // address, title and geometry updates even when GPUI has a panel open.
        int offset = std::max(top, 0);
        if (first || !matches(clip, parent, b.x, b.y, b.width, b.height) ||
            !matches(child, clip, 0, -offset, b.width, b.height + offset)) {
            if (!crop(clip, {})) return false;
            UINT flags = SWP_NOACTIVATE | SWP_NOSENDCHANGING | SWP_SHOWWINDOW;
            if (!SetWindowPos(clip, HWND_TOP, b.x, b.y, b.width, b.height, flags)) return false;
            if (first) flags |= SWP_FRAMECHANGED;
            if (!SetWindowPos(child, HWND_TOP, 0, -offset, b.width, b.height + offset, flags))
                return false;
            if (!embedded()) return false;
            if (!matches(clip, parent, b.x, b.y, b.width, b.height) ||
                !matches(child, clip, 0, -offset, b.width, b.height + offset) ||
                std::max(document_top(),toolbar_top) != top) return true;
        }
        RECT desired{}, current{};
        bool show = b.visible && top >= 0;
        if (show) desired = {0, 0, b.width, b.height};
        if (GetWindowRgnBox(clip, &current) == ERROR || !EqualRect(&current, &desired)) {
            if (!crop(clip, desired)) return false;
        }
        if (show && !visible) {
            focus(child);
            RedrawWindow(child,nullptr,nullptr,RDW_ALLCHILDREN|RDW_INVALIDATE|RDW_FRAME);
        }
        visible = show;
        return true;
    }

    // Chromium routes WM_COMMAND to BrowserView::ExecuteWindowsCommand.
    // IDs are from chrome/app/chrome_command_ids.h in the pinned engine.
    // Accept only local, fixed commands directed at this exact browser.
    bool command(WORD id) const {
        return embedded() && IsWindowEnabled(child) &&
               SendMessageTimeoutW(child, WM_COMMAND, MAKEWPARAM(id, 0), 0,
                                   SMTO_ABORTIFHUNG | SMTO_BLOCK, 1500, nullptr);
    }

    bool select_address(const Controls &controls) const {
        const auto &field = controls.address;
        if (field.address_focus()) return true;
        // Some child HWNDs expose the address value but not MSAA focus.
        // Target the edit control inside the clipped toolbar, strictly
        // above the document. No pointer movement or global input.
        LONG x=0,y=0,width=0,height=0;
        RECT frame{};
        if (controls.frame.inset<1 || !GetWindowRect(child,&frame) ||
            FAILED(field.node->accLocation(&x,&y,&width,&height,child_id())) ||
            width<10 || height<4 || y<frame.top || y+height>frame.top+controls.frame.inset ||
            x<frame.left || x+width>frame.right) return false;
        POINT point{x+width/2,y+height/2};
        if (!ScreenToClient(child,&point) || point.x<0 || point.y<0 || point.x>32767 ||
            point.y>=controls.frame.inset || !embedded() || GetForegroundWindow()!=parent) return false;
        LPARAM position = MAKELPARAM(point.x,point.y);
        if (!SendMessageTimeoutW(child, WM_LBUTTONDOWN, MK_LBUTTON, position, SMTO_ABORTIFHUNG|SMTO_BLOCK,500,nullptr)) return false;
        if (!embedded()) return false;
        return SendMessageTimeoutW(child, WM_LBUTTONUP, 0, position, SMTO_ABORTIFHUNG|SMTO_BLOCK,500,nullptr)!=0;
    }

    void visit(const Action &a) {
        if ((a.text.rfind("https://", 0) && a.text.rfind("http://", 0)) ||
            a.text.size() > 32768 || a.text.find_first_of("\r\n\0", 0, 3) != std::string::npos) return;
        const int length = static_cast<int>(a.text.size());
        int n = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, a.text.data(), length, nullptr, 0);
        if (n <= 0 || GetForegroundWindow() != parent) return;
        visit_stage=1;
        focus(child);
        // Activation is normally delivered to the top-level HWND only.
        // Forward it strictly to the current foreground window's child.
        if (!embedded() || GetForegroundWindow()!=parent) return;
        SendMessageTimeoutW(child,WM_ACTIVATE,WA_ACTIVE,0,SMTO_ABORTIFHUNG|SMTO_BLOCK,500,nullptr);
        if ((a.op == "visitNew" && !command(34014)) || !command(39001)) return;
        Controls controls(child);
        auto &field = controls.address;
        if (!field.node || !embedded() || (field.attribute(true) & STATE_SYSTEM_READONLY)) return;
        // A hosted Chromium window doesn't always expose the MSAA focused
        // bit. Check focus on this exact browser HWND and explicitly select
        // its native address editor before writing the web address.
        location=true;
        visit_stage=2;
        if (!select_address(controls)) return;
        visit_stage=3;
        const auto owns_focus = [&] {
            GUITHREADINFO gui{sizeof(GUITHREADINFO)};
            return embedded() && IsWindowEnabled(child) && GetForegroundWindow()==parent &&
                GetGUIThreadInfo(GetWindowThreadProcessId(child,nullptr),&gui) &&
                gui.hwndFocus==child && !gui.hwndMenuOwner;
        };
        if (!owns_focus()) return;
        visit_stage=4;
        BSTR value = SysAllocStringLen(nullptr, n);
        if (!value) return;
        bool changed = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, a.text.data(), length,
                                           value, n) == n &&
                       SUCCEEDED(field.node->put_accValue(child_id(), value));
        SysFreeString(value);
        visit_stage=5;
        if (!changed || field.label(true)!=a.text || !owns_focus()) return;
        for(int i=0;i<6;++i) {Sleep(10); pump();}
        // Reacquire the live frame. Never send the URL as keystrokes. The
        // only key sent to the owned HWND is Return after an exact readback.
        visit_stage=6;
        Controls current(child);
        if (!current.address.node || current.address.label(true)!=a.text ||
            current.frame.private_mode!=controls.frame.private_mode || !owns_focus()) return;
        LPARAM scan = static_cast<LPARAM>(MapVirtualKeyW(VK_RETURN, MAPVK_VK_TO_VSC)) << 16;
        visit_stage = current.address.address_focus()?8:7;
        if (SendMessageTimeoutW(child,WM_KEYDOWN,VK_RETURN,scan|1,
                                SMTO_ABORTIFHUNG|SMTO_BLOCK,1200,nullptr) && embedded()) {
            PostMessageW(child,WM_KEYUP,VK_RETURN,scan|0xc0000001);
            visit_stage+=10;
        }
    }

    void perform(const Action &a) {
        if (!embedded() || !IsWindowEnabled(child)) return;
        if (a.op == "new") command(34014);
        else if (a.op == "close") command(34015);
        else if (a.op == "window") command(34000);
        else if (a.op == "private") command(34001);
        else if (a.op == "back") command(33000);
        else if (a.op == "forward") command(33001);
        else if (a.op == "reload") command(33002);
        else if (a.op == "menu") command(40021);
        else if (a.op == "visit" || a.op == "visitNew") visit(a);
        else {
            Controls current(child);
            if (!embedded()) return;
            if (a.op == "site") current.site.invoke();
            else if (a.op == "extensions") current.extensions.invoke();
            else if (a.op == "pinned" || a.op == "activate") {
                auto &items = a.op == "pinned" ? current.actions : current.tabs;
                if (a.index < items.size() && items[a.index].label() == a.text)
                    items[a.index].invoke();
            }
        }
    }

    void close_browser() const {
        if (child && alive()) PostMessageW(child, WM_CLOSE, 0, 0);
    }
};
