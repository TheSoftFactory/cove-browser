# Cove Lab 0.2.0 for Apple silicon

Cove Lab combines a native Rust/GPUI sidebar and desktop Chromium in one Mac window. It uses the [ungoogled Chromium 159.0.8154.112 distribution](https://github.com/ungoogled-software/ungoogled-chromium-macos/releases/tag/159.0.8154.112-1.1) and the Cove 0.4.2 workspace model. No account or subscription is required. The WebKit preview and Lab have separate application IDs and data folders.

**Use disposable data only.** The app is ad hoc signed and has no Apple notarization or automatic security updates. Builds can trigger a macOS request for Chromium Safe Storage and page loads can wait on that request. Do not grant this experimental build access to another browser's credentials. Quit if an unexpected prompt appears. Keep sensitive work in an updated browser. The dependency audit flags two unmaintained packages. GPUI uses ttf-parser on this Mac. The other package, paste, appears only in the lockfile for this target. Read [test coverage and measurements](RESULTS.md).

## Try the single window

1. Open **Cove Lab.app**. The GPUI panel shares the first regular browser window with Chromium. Use ⌘S to toggle the panel. It hides in full screen and below 834 points. Chromium keeps its address bar, tab strip, native permission dialogs and extension toolbar.
2. **New tab** opens a Chromium tab. Choose its row to focus it. The star toggles a Chromium pin. **Zz** asks to unload an eligible background page. Reopening it reloads the site. Save any unsent work first. Active, pinned, audible, private, loading, split and non-discardable tabs are excluded.
3. Select **Save tab** to keep a regular web link in the current Personal-profile Space. Select **Spaces** to switch Spaces and launch Favorites, pinned links or Today items in the panel. **Live tabs** lists regular tabs across browser windows. Private browsing is excluded. Lists show up to 800 rows.
4. Open **Workspace** to organize saved items, drag links between folders, rename pins, edit Space themes, change the workspace search engine or use the command bar. **Archive** shows removed workspace links. Use **+** inside Workspace to import Arc Markdown or bookmarks and export links. Check the preview before applying an import.
5. **Tools** or ⇧⌘K opens Air Traffic Control. Add and test rules, assign profiles, make Easels, pair a shared folder for encrypted device sync or grant a site permission for CSS Boosts. A paired workspace checks for changes about every 30 seconds. Anyone with workspace access can view saved links and notes. Keep pairing codes private.
6. **Split** beside a live tab creates a second pane or ends a split. The workspace can open a second link alongside a recent web page. Peek uses a split and Little Cove opens a popup. Use Chromium's standard page controls for find, downloads, site permissions, history and browsing data.

## Where this differs from 0.4.2

| Area | Current behavior |
|---|---|
| Tabs and Spaces | The saved workspace and live Chromium strip are separate. Save tab links them for the current session. Chromium pins, closing a live tab, moving it or following links do not automatically edit the saved workspace. Archive and sync cover workspace items. |
| Browser UI | Native GPUI owns the panel. The detailed organizer uses the bundled 0.4.2 HTML, CSS and scripts in a local extension tab. Secondary windows lack their own GPUI panels. Chromium handles its usual shortcuts, page menus and private windows. |
| Profiles | Personal and Work use separate Chromium data directories. Opening a Work link launches another browser instance with its own windows, data and workspace. Changing a Space's assigned profile does not migrate or close open sites. The ordinary Chromium address bar keeps its current browser identity. |
| Routing | Workspace searches and links use the 0.4.2 rule model. Launcher web links can include `--from=Mail` to choose a destination profile. It rejects mixed-profile batches. Launcher routing does not reproduce Peek or Little Cove. There is no OS default-browser registration. Native site links and scripted sign-in flows stay with Chromium. |
| Privacy | Chromium maintains regular browsing history by default. Clearing a workspace archive does not clear browser data. HTTP supplied to the launcher or workspace is upgraded outside loopback. Chromium governs subsequent page navigation, downloads, popups and permissions. |
| Security updates | 0.4.2's signed update channel installs a different engine and is deliberately disconnected. Rebuild Lab manually with a verified engine. There is no dedicated Lab update feed. |
| Other systems | This host uses AppKit on Apple silicon. Windows and Linux need their own window integration. The WebKit preview is unchanged. |

## Chrome extensions

- **Extensions** opens Chromium's own extension manager. Use **Developer mode → Load unpacked** only with reviewed folders from trusted publishers. The runtime reads the contents of those folders after installation.
- **Web Store** opens Google's catalog. On a detail page, click **Download CRX from Google** to request a package. The sidebar rechecks the current listing and uses a fixed HTTPS endpoint. This sends Google the requested extension ID, browser version and normal connection metadata. The action does not install code silently. Chromium decides whether it can install the file. Check the publisher, requested permissions and updates yourself.
- This is the full Chromium extension system with its own toolbar. [Upstream documents differences from Google's store](https://github.com/ungoogled-software/ungoogled-chromium-wiki/blob/master/faq.md). Automatic store updates, one-click installation, Google identity services, vendor-specific password manager integrations and every third-party extension are not guaranteed. No third-party extensions ship in the lab package.

## Browser boundary

The launcher uses `~/Library/Application Support/CoveChromiumLab2`. Lab uses its own subdirectories for isolated identities. The experimental profile stores the workspace, browser history, cookies and extension settings. Saved workspace links are local plain text. For clean development profiles, `COVE_LAB_ROOT` specifies an absolute parent directory. Use an app path without commas.

The browser entry point in `mac/main.mm` calls the upstream framework with the Chromium event loop. GPUI renders through Metal in an AppKit view next to the browser's own content view. A hidden backing window supplies the GPUI view. Only one main window is visible. AppKit observes resize, close and input events. It services pending redraws before the run loop sleeps. The AppKit class names and framework entry points depend on the pinned engine and GPUI versions. Retest them after every upgrade.

The application and inner launcher use local ad hoc signatures. The framework and helper executables retain upstream signatures. The inner host lacks the outer launcher's hardened runtime. Browser sandboxing, site isolation and certificate checks remain enabled. The Rust app forbids unsafe code. The small bridge crate permits generated linker exports on the cxx bridge declaration. The app also includes native Objective-C++ and third-party code.

The bundled Manifest V3 worker uses tabs, native messaging, scripting, local storage and alarms. The panel receives bounded titles, hostnames, flags, local IDs and sanitized workspace labels. An owner-only temporary directory holds a Unix socket. There is no remote debugging endpoint. The worker accepts workspace requests only from its own top-level extension page. Saving a page sends its URL and title to Rust. Login callback detection is best effort. The worker requests optional site access for Boosts. Avoid granting site access on sensitive origins. Third-party extensions may have their own network traffic and permissions.

No analytics service is included. Launch settings request disabled background networking, sync and crash reporting. The browser still contacts sites, search providers and services used by enabled extensions. An idle network check cannot establish zero traffic for every feature.

## Build

Use an Apple silicon Mac with macOS 14 or later, the command line developer tools and current stable Rust. The GPUI platform crate uses runtime Metal shaders. Run from this directory. The following expects the upstream arm64 disk image and a fresh output folder. Mount the verified image and copy Chromium.app to a staging folder first. Preserve its original signature.

```sh
echo 'fa9340288e7609d1d345ac5a35482aef088353e3fd5845c9fc708f92ffda7ee8  ungoogled-chromium_159.0.8154.112-1.1_arm64-macos.dmg' | shasum -a 256 -c -
cargo fmt --all --check
cargo test --release --workspace --locked
cargo clippy --release --workspace --locked --all-targets -- -D warnings
node tests/panel.mjs
sh package.sh "/absolute/path/Chromium.app" "/absolute/path/output"
```

The script checks the upstream application version, identifier, signing team and Mac trust assessment. Package version, engine digest, extension download version and notices need review together. Review upstream redistribution terms and licensing before sharing a binary.

## Reproduce on a test Mac

Run these checks from this directory. Use a fresh test directory and no personal accounts. The test copies use [Chromium's test Keychain](https://github.com/chromium/chromium/blob/main/docs/mac_build_instructions.md#avoiding-system-permissions-dialogs-after-each-build) for temporary browser profiles only. Installed Lab uses normal macOS Keychain behavior. The tests do not establish password persistence in an installed build.

```sh
export LAB_APP="/absolute/path/output/Cove Lab.app"
export COVE_APP="/absolute/path/Cove.app"
sh tests/window.sh "$LAB_APP"
python3 tests/workspace.py "$LAB_APP"
python3 tests/profiles.py "$LAB_APP"
python3 tests/runtime.py "$LAB_APP"
python3 tests/runtime.py "$LAB_APP" --ubol "/absolute/path/verified-uBOL"
python3 tests/runtime.py "$LAB_APP" --idle 75
```

The window test relinks a temporary copy with instrumentation and clicks Workspace. The extension fixture adds permissions only in its temporary profile. The ad request is mapped to loopback. Browser test logs disappear with the profile.

Install psutil 7.2.2 in the Python environment for the following trials. Run separately on an idle machine. Safari must already be running. The Safari trial leaves the ten public pages open in that session and may add history. The sleep experiment runs separately with a temporary copy of the bundled extension.

```sh
python3 tests/benchmark/bench.py cove > cove-trial.json
python3 tests/benchmark/bench.py lab --control > lab-control.json
python3 tests/benchmark/bench.py lab > lab-trial.json
python3 tests/benchmark/bench.py lab --sleep > lab-sleep.json
python3 tests/benchmark/bench.py safari > safari-trial.json
```
