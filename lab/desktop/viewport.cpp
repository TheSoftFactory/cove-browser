// One observer per browser process, one clipped child per GPUI window.
// Commands travel on anonymous pipes. Never expose a desktop control port.
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include <algorithm>
#include <vector>
#include <string>
#include <utility>
#include <memory>
#include <set>
#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <tlhelp32.h>
#include <wchar.h>
#include <oleacc.h>
#include <oleauto.h>
#include <objbase.h>
#else
#include <errno.h>
#include <poll.h>
#include <signal.h>
#include <time.h>
#include <unistd.h>
#include <atspi/atspi.h>
#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/keysym.h>
#include <X11/extensions/XRes.h>
#include <X11/extensions/shape.h>
#endif

namespace {
struct Bounds { int x, y, width, height; bool visible; };
struct Frame {
    bool location_focus=false;
    bool private_mode=false, site=false, extensions=false, menu=false;
    std::string url, caption;
    std::vector<std::string> actions;
    std::vector<std::pair<std::string,bool>> tabs;
    int inset=-1;
    std::string signal;
};
struct Action { std::string op, text; unsigned index=0; };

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

int nibble(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    return -1;
}
bool parse_action(const std::string &line, Action &a) {
    size_t split = line.find(' ');
    if (split == std::string::npos || split < 2 || split > 16) return false;
    a.op = line.substr(1, split - 1);
    const char *p = line.c_str() + split + 1;
    uint64_t index = 0;
    if (!number(p, 4096, index) || *p++ != ' ') return false;
    a.index = static_cast<unsigned>(index);
    while (*p) {
        int high = nibble(*p++), low = nibble(*p++);
        if (high < 0 || low < 0 || !(high | low) || a.text.size() >= 32768) return false;
        a.text.push_back(static_cast<char>(high * 16 + low));
    }
    return true;
}
bool geometry(const std::string &line, Bounds &b) {
    const char *p = line.c_str();
    int fields[5]{};
    for (int j = 0; j < 5; ++j) {
        uint64_t f;
        if (j && *p++ != ' ') return false;
        if (!number(p, 32767, f)) return false;
        fields[j] = static_cast<int>(f);
    }
    if (*p || !fields[2] || !fields[3] || fields[4] > 1) return false;
    b = {fields[0], fields[1], fields[2], fields[3], fields[4] == 1};
    return true;
}
void found(uintptr_t child) {
    printf("%llu\n", static_cast<unsigned long long>(child));
    fflush(stdout);
}
std::string quoted(const std::string &s, size_t limit) {
    if (s.size() > limit) return "\"\"";
    std::string result = "\"";
    for (unsigned char c : s) {
        if (c == '\n') { result += "\\n"; continue; }
        if (c == '\r') { result += "\\r"; continue; }
        if (c == '\t') { result += "\\t"; continue; }
        if (c == '"' || c == '\\') result += '\\';
        result += static_cast<char>(c < 32 ? ' ' : c);
    }
    return result + '"';
}
std::string describe(const Frame &f) {
    std::string out = "{\"caption\":" + quoted(f.caption,8192) + ",\"url\":" + quoted(f.url,32768);
    out += f.location_focus ? ",\"locationFocus\":true" : ",\"locationFocus\":false";
    out += f.private_mode ? ",\"private\":true" : ",\"private\":false";
    out += f.site ? ",\"site\":true" : ",\"site\":false";
    out += f.extensions ? ",\"extensions\":true" : ",\"extensions\":false";
    out += f.menu ? ",\"menu\":true" : ",\"menu\":false";
    out += ",\"inset\":" + std::to_string(f.inset) + ",\"actions\":[";
    for (size_t i=0; i<f.actions.size() && i<100; ++i) {
        if (i) out += ',';
        out += quoted(f.actions[i],1024);
    }
    out += "],\"tabs\":[";
    for (size_t i=0; i<f.tabs.size() && i<1000 && out.size()<800000; ++i) {
        if (i) out += ',';
        out += "{\"title\":" + quoted(f.tabs[i].first,1024);
        out += f.tabs[i].second ? ",\"active\":true}" : ",\"active\":false}";
    }
    return out + "],\"signal\":" + quoted(f.signal,256) + "}";
}
#ifdef _WIN32
#include "win_frame.h"
#else
#include "x11_frame.h"
#endif

int fail(const char *message) {
    printf("error %s\n", message);
    fflush(stdout);
    return 1;
}
bool argument(const char *p, uint64_t limit, uint64_t &n) {
    return number(p, limit, n) && !*p && n;
}
} // namespace

int main(int argc, char **argv) {
    uint64_t parent=0, pid=0, child=0;
    if (argc==3 && !strcmp(argv[1],"watch") && argument(argv[2],UINT32_MAX,pid))
        return watch(static_cast<uint32_t>(pid));
    if (argc!=4 || !argument(argv[1], UINTPTR_MAX, parent) ||
        !argument(argv[2], UINT32_MAX, pid) || !argument(argv[3], UINTPTR_MAX, child))
        return fail("invalid viewport arguments");
    Viewport view;
    if (auto error = view.open(parent, static_cast<uint32_t>(pid))) return fail(error);
    if (!view.select_window(child) || !view.attach()) return fail("could not attach browser window");
    Bounds bounds{};
    bool ready=false;
    std::string line, previous;
    uint64_t refresh=0;
    for (;;) {
        char data[4096];
        int count = view.receive(data,sizeof(data),ready);
        if (count < 0) { view.close_browser(); return 0; }
        if (!view.alive()) return 0;
        std::vector<Action> actions;
        for (int i=0; i<count; ++i) {
            if (!data[i] || line.size()>65600) return fail("invalid control frame");
            if (data[i]!='\n') { line += data[i]; continue; }
            if (!line.empty() && line.back()=='\r') line.pop_back();
            if (!line.empty() && line.front()=='@') {
                Action action;
                if (!parse_action(line,action)) return fail("invalid control command");
                if (action.op=="closeWindow") view.close_browser();
                else if (ready) actions.push_back(std::move(action));
                refresh=0;
            } else if (!geometry(line,bounds)) return fail("invalid viewport geometry");
            line.clear();
        }
        if (!bounds.width) continue;
        std::string state;
        if (now_ms()>=refresh) {
            state = describe(view.read_frame());
            refresh=now_ms()+400;
        }
        if (!view.layout(bounds,!ready)) {
            // A user close can destroy the child between the lifecycle poll
            // and the final geometry query. Recheck ownership after that query.
            if (!view.alive() || !view.exists()) return 0;
            view.close_browser();
            return fail("could not verify embedded window geometry");
        }
        // A popup panel can cover the child until its command is committed.
        // Apply the new layout before focusing the action's browser control.
        for (auto &action : actions) {
            view.perform(action);
            refresh=0;
        }
        if (!ready) { puts("ready"); fflush(stdout); ready=true; }
        if (!state.empty() && state!=previous) {
            puts(state.c_str());
            fflush(stdout);
            previous=std::move(state);
        }
    }
}
