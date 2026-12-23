// One parent, one browser process, one native child. Only geometry travels on
// the pipe. Chromium continues to own its renderer, input, and accessibility.
#include <stdint.h>
#include <stdio.h>

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <tlhelp32.h>
#include <wchar.h>
#else
#include <errno.h>
#include <poll.h>
#include <signal.h>
#include <time.h>
#include <unistd.h>
#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <X11/extensions/XRes.h>
#endif

namespace {
struct Bounds {
    int x, y, width, height;
    bool visible;
};

bool number(const char *&p, uint64_t limit, uint64_t &value) {
    if (*p < '0' || *p > '9') return false;
    value = 0;
    while (*p >= '0' && *p <= '9') {
        unsigned digit = *p++ - '0';
        if (value > (limit - digit) / 10) return false;
        value = value * 10 + digit;
    }
    return true;
}

// Buffer partial pipe writes and coalesce resize bursts. Apply only whole
// records with coordinates representable on both platforms.
struct Commands {
    Bounds bounds{};
    char line[80];
    size_t used = 0;

    bool accept(const char *data, int size) {
        for (int i = 0; i < size; ++i) {
            if (data[i] != '\n') {
                if (!data[i] || used == sizeof(line) - 1) return false;
                line[used++] = data[i];
                continue;
            }
            if (used && line[used - 1] == '\r') --used;
            line[used] = 0;
            used = 0;
            const char *p = line;
            int fields[5];
            for (int j = 0; j < 5; ++j) {
                uint64_t value;
                if (j && *p++ != ' ') return false;
                if (!number(p, 32767, value)) return false;
                fields[j] = static_cast<int>(value);
            }
            if (*p || !fields[2] || !fields[3] || fields[4] > 1) return false;
            bounds = {fields[0], fields[1], fields[2], fields[3], fields[4] == 1};
        }
        return true;
    }
};

#ifdef _WIN32

uint64_t now_ms() { return GetTickCount64(); }

DWORD owner(HWND window) {
    DWORD pid = 0;
    GetWindowThreadProcessId(window, &pid);
    return pid;
}

// The shell launches both processes directly. Reject a stale HWND or a PID
// referring to a browser that was already open on this desktop.
bool siblings(DWORD parent, DWORD browser) {
    HANDLE snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if (snapshot == INVALID_HANDLE_VALUE) return false;
    PROCESSENTRY32W entry{};
    entry.dwSize = sizeof(entry);
    bool found_self = false, found_browser = false;
    for (BOOL ok = Process32FirstW(snapshot, &entry); ok; ok = Process32NextW(snapshot, &entry)) {
        if (entry.th32ParentProcessID != parent) continue;
        if (entry.th32ProcessID == GetCurrentProcessId()) found_self = true;
        if (entry.th32ProcessID == browser) found_browser = true;
    }
    CloseHandle(snapshot);
    return parent && found_self && found_browser && browser != GetCurrentProcessId();
}

struct Viewport {
    HWND parent = nullptr, child = nullptr;
    DWORD shell = 0, browser = 0;
    HANDLE process = nullptr;

    ~Viewport() {
        if (process) CloseHandle(process);
    }

    const char *open(uintptr_t window, uint32_t pid) {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        parent = reinterpret_cast<HWND>(window);
        shell = owner(parent);
        browser = pid;
        process = OpenProcess(SYNCHRONIZE, FALSE, browser);
        if (!process || !siblings(shell, browser)) return "window or process ownership mismatch";
        return nullptr;
    }

    bool alive() const {
        return WaitForSingleObject(process, 0) == WAIT_TIMEOUT && owner(parent) == shell &&
               (!child || owner(child) == browser);
    }

    // Rust supplies a synchronous anonymous pipe. Keep resize latency low
    // without repeatedly querying (or moving) an unchanged window.
    int receive(char *data, DWORD capacity, bool ready) const {
        HANDLE pipe = GetStdHandle(STD_INPUT_HANDLE);
        for (int i = 0; i < (ready ? 12 : 1); ++i) {
            DWORD size = 0;
            if (!PeekNamedPipe(pipe, nullptr, 0, nullptr, &size, nullptr)) return -1;
            if (size) {
                DWORD received = 0;
                if (!ReadFile(pipe, data, capacity, &received, nullptr) || !received) return -1;
                return static_cast<int>(received);
            }
            if (WaitForSingleObject(process, 16) != WAIT_TIMEOUT) break;
        }
        return 0;
    }

    static BOOL CALLBACK candidate(HWND window, LPARAM param) {
        auto &self = *reinterpret_cast<Viewport *>(param);
        if (owner(window) != self.browser || !IsWindowVisible(window) ||
            GetWindow(window, GW_OWNER) || (GetWindowLongW(window, GWL_STYLE) & WS_CHILD) ||
            (GetWindowLongW(window, GWL_EXSTYLE) & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)))
            return TRUE;
        wchar_t name[64]{};
        RECT rect{};
        if (!GetClassNameW(window, name, 64) || wcscmp(name, L"Chrome_WidgetWin_1") ||
            !GetWindowRect(window, &rect) || rect.right - rect.left < 320 ||
            rect.bottom - rect.top < 180)
            return TRUE;
        self.child = window;
        return FALSE;
    }

    void discover() { EnumWindows(candidate, reinterpret_cast<LPARAM>(this)); }

    bool attach() const {
        if (!alive()) return false;
        LONG style = GetWindowLongW(child, GWL_STYLE);
        style &= ~(WS_POPUP | WS_OVERLAPPEDWINDOW | WS_MAXIMIZE | WS_MINIMIZE);
        style |= WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;
        LONG extended = GetWindowLongW(child, GWL_EXSTYLE);
        extended &= ~(WS_EX_APPWINDOW | WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE);
        SetLastError(0);
        if (!SetWindowLongW(child, GWL_STYLE, style) && GetLastError()) return false;
        SetLastError(0);
        if (!SetWindowLongW(child, GWL_EXSTYLE, extended) && GetLastError()) return false;
        SetParent(child, parent);
        return GetParent(child) == parent && IsChild(parent, child);
    }

    // Only change focus within the active Cove hierarchy on a visibility
    // transition. No keyboard hooks, global shortcuts, or synthetic clicks.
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

    bool matches(const Bounds &b) const {
        RECT rect{};
        if (!GetWindowRect(child, &rect)) return false;
        POINT origin{rect.left, rect.top};
        return ScreenToClient(parent, &origin) && origin.x == b.x && origin.y == b.y &&
               rect.right - rect.left == b.width && rect.bottom - rect.top == b.height &&
               !!(GetWindowLongW(child, GWL_STYLE) & WS_VISIBLE) == b.visible;
    }

    bool layout(const Bounds &b, bool first) const {
        if (GetParent(child) != parent || !IsChild(parent, child)) return false;
        if (!first && matches(b)) return true;
        bool was_visible = (GetWindowLongW(child, GWL_STYLE) & WS_VISIBLE) != 0;
        if (!b.visible && was_visible) focus(parent);
        UINT flags = SWP_NOACTIVATE | SWP_NOSENDCHANGING |
                     (b.visible ? SWP_SHOWWINDOW : SWP_HIDEWINDOW);
        if (first) flags |= SWP_FRAMECHANGED;
        if (!SetWindowPos(child, HWND_TOP, b.x, b.y, b.width, b.height, flags)) return false;
        if (b.visible && (first || !was_visible)) focus(child);
        return matches(b);
    }

    void close_browser() const {
        if (child && owner(child) == browser) PostMessageW(child, WM_CLOSE, 0, 0);
    }
};

#else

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
    while (fgets(line, sizeof(line), status)) {
        if (sscanf(line, "PPid: %d", &parent) == 1) break;
    }
    fclose(status);
    return pid != getpid() && parent == getppid();
}

struct Viewport {
    Display *display = nullptr;
    Window parent = None, child = None, root = None;
    Atom clients, type, normal, protocols, delete_window;
    pid_t browser = 0, shell = 0;

    ~Viewport() {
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
        XWindowAttributes attr{};
        if (!XGetWindowAttributes(display, parent, &attr) || !owned(parent, shell))
            return "X11 parent ownership mismatch";
        root = attr.root;
        clients = XInternAtom(display, "_NET_CLIENT_LIST", False);
        type = XInternAtom(display, "_NET_WM_WINDOW_TYPE", False);
        normal = XInternAtom(display, "_NET_WM_WINDOW_TYPE_NORMAL", False);
        protocols = XInternAtom(display, "WM_PROTOCOLS", False);
        delete_window = XInternAtom(display, "WM_DELETE_WINDOW", False);
        XSelectInput(display, parent, StructureNotifyMask);
        return nullptr;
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
        int status = poll(fds, 2, XPending(display) ? 0 : (ready ? 1000 : 40));
        if (status < 0) return errno == EINTR ? 0 : -1;
        if (!fds[0].revents) return 0;
        ssize_t size = read(STDIN_FILENO, data, capacity);
        return size > 0 ? static_cast<int>(size) : -1;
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

    bool candidate(Window window) const {
        XWindowAttributes attr{};
        Window transient = None;
        if (!XGetWindowAttributes(display, window, &attr) || attr.override_redirect ||
            attr.map_state != IsViewable || attr.c_class != InputOutput ||
            attr.width < 320 || attr.height < 180 || !owned(window, browser) ||
            XGetTransientForHint(display, window, &transient))
            return false;
        unsigned long count = 0;
        auto types = property(window, type, XA_ATOM, count);
        bool main = types && types[0] == normal;
        XFree(types);
        return main;
    }

    void discover() {
        unsigned long count = 0;
        auto windows = property(root, clients, XA_WINDOW, count);
        if (!windows) {
            // Plain X servers without an EWMH window manager have no client list.
            Window top, ancestor;
            unsigned int size = 0;
            if (!XQueryTree(display, root, &top, &ancestor, &windows, &size)) return;
            count = size;
        }
        for (unsigned long i = 0; i < count; ++i) {
            if (candidate(windows[i])) {
                child = windows[i];
                break;
            }
        }
        XFree(windows);
    }

    Window ancestor() const {
        Window top, owner, *children = nullptr;
        unsigned int count;
        if (!XQueryTree(display, child, &top, &owner, &children, &count)) return None;
        XFree(children);
        return owner;
    }

    bool embedded() const { return ancestor() == parent; }

    bool attach() const {
        if (!owned(parent, shell) || !owned(child, browser)) return false;
        XSelectInput(display, child, StructureNotifyMask);
        // A reparenting window manager may still be installing its frame.
        // Request withdrawal first and let it return the client to the root.
        // Otherwise it can steal the child back during the first resize.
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
            XReparentWindow(display, child, parent, 0, 0);
            XSync(display, False);
            if (embedded()) return true;
        }
        return false;
    }

    void focus(Window from, Window to) const {
        Window current;
        int revert;
        XGetInputFocus(display, &current, &revert);
        if (current == from) XSetInputFocus(display, to, RevertToParent, CurrentTime);
    }

    bool layout(const Bounds &b, bool first) const {
        XWindowAttributes attr{};
        if (!embedded() || !XGetWindowAttributes(display, child, &attr)) return false;
        bool visible = attr.map_state != IsUnmapped;
        if (!first && visible == b.visible && attr.width == b.width && attr.height == b.height &&
            attr.x == b.x && attr.y == b.y)
            return true;
        if (!owned(child, browser) || !owned(parent, shell)) return false;
        if (!b.visible && visible) {
            focus(child, parent);
            XUnmapWindow(display, child);
        }
        XMoveResizeWindow(display, child, b.x, b.y, b.width, b.height);
        if (b.visible && (first || !visible)) {
            XMapRaised(display, child);
            focus(parent, child);
        }
        return XGetWindowAttributes(display, child, &attr) && embedded() &&
               attr.x == b.x && attr.y == b.y && attr.width == b.width && attr.height == b.height &&
               (attr.map_state != IsUnmapped) == b.visible;
    }

    void close_browser() const {
        if (!child || !owned(child, browser)) return;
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

#endif

int fail(const char *message) {
    printf("error %s\n", message);
    fflush(stdout);
    return 1;
}
} // namespace

int main(int argc, char **argv) {
    if (argc != 3) return fail("expected parent window and browser PID");
    const char *window = argv[1], *pid = argv[2];
    uint64_t parent, browser;
    if (!number(window, UINTPTR_MAX, parent) || *window || !parent ||
        !number(pid, UINT32_MAX, browser) || *pid || !browser)
        return fail("invalid parent window or browser PID");

    Viewport viewport;
    if (auto error = viewport.open(parent, static_cast<uint32_t>(browser))) return fail(error);

    const uint64_t deadline = now_ms() + 15000;
    Commands commands;
    bool ready = false;
    for (;;) {
        char buffer[2048];
        int size = viewport.receive(buffer, sizeof(buffer), ready);
        if (size < 0) {
            viewport.close_browser();
            return 0;
        }
        if (!commands.accept(buffer, size)) {
            viewport.close_browser();
            return fail("invalid viewport geometry");
        }
        if (!viewport.alive()) return ready ? 0 : fail("parent or browser closed");
        if (!ready) {
            if (now_ms() >= deadline) return fail("timed out waiting for main window and geometry");
            if (!commands.bounds.width) continue;
            viewport.discover();
            if (!viewport.child) continue;
            if (!viewport.attach()) {
                viewport.close_browser();
                return fail("could not attach browser window");
            }
        }
        if (!viewport.layout(commands.bounds, !ready)) {
            viewport.close_browser();
            return fail("could not verify embedded window geometry");
        }
        if (!ready) {
            ready = true;
            puts("ready");
            fflush(stdout);
        }
    }
}
