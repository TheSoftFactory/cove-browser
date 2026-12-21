# Design and verification

Cove uses the concepts of Spaces, Favorites, pinned tabs and a daily tab list familiar to Arc users. The original feature study used the public interface and static metadata of Arc for macOS 1.178.2, build 93916, along with [Arc’s export guide](https://resources.arc.net/hc/en-us/articles/25583851606039-How-Do-I-Export-My-Data-from-Arc). The import parser handles a subset of Markdown and HTML. Keep a backup of your original data.

## Design choices

The Rust model maps the three sidebar locations to global favorites, per-Space pins and Today. Each page is an independent native webview. Wry uses WKWebView on macOS, WebView2 on Windows and WebKitGTK on Linux. Tao drives the window. The local UI is embedded at compile time. Page event messages are handled separately from local commands. All graphics, layout and session logic were created for Cove. The two-pane limit, flat folder paths, archived-link limit, starter shortcuts, colors and illustrated offline start page are Cove choices.

## Verification for 0.2

The new features are independent implementations. No Arc code, private service or session data was needed. The URL routing semantics, preview promotion behavior, manifest subset, encryption format and notes canvas are Cove designs.

- All 22 Rust tests passed on an Apple silicon Mac. Rust formatting and Clippy with warnings denied, JavaScript syntax checks, Windows MSVC type checking, macOS plist validation and local signature verification passed.
- An instrumented Mac build ran 27 checks using a disposable session and a loopback HTTP server. These included a profile cookie present in Personal and absent in Work, route setup and testing, Boost style injection, Easel creation, Peek, promotion, a separate Little Cove window, profile switching, split, archive, restore, history controls and a private window. The server saw no regular cookie in the private request. The private URL was absent from Cove history. The extension check covered the chooser action, not a live install. The folder pairing check substituted a temporary directory for the native picker and verified key creation, disconnect and reconnection. A separate test checked saved data across launches.
- The signed Mac release handled an incoming labeled URL from a second process, selected the expected Space and loaded the test page. Default-browser registration, native file dialogs, gallery extensions and physical keyboard events still need manual testing. The two screenshots are local WebKit snapshots from the test app, so native window controls are outside the image.
- Windows x64 GNU and Linux x64 release builds were cross-linked on macOS with Zig. The Windows loader DLL is bundled. Linux linked against Debian 13 system libraries. The cross-linker reported an ignored deprecated optimization setting. These builds have passed file-format and native dependency checks. These cross-built binaries and optional registration scripts still need native desktop testing.
