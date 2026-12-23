# Cove · Chromium and GPUI

Cove is an open-source desktop browser inspired by Arc. It runs locally, with no Cove account or analytics service. Rust and GPUI draw the sidebar and address bar in a native window. The browser runs a pinned build of ungoogled Chromium.

**Cove Lab 0.4.0 for x64** · [Windows](https://github.com/TheSoftFactory/cove-browser/releases/download/desktop-v0.4.0/Cove-Lab-Windows-x64.exe) · [Linux](https://github.com/TheSoftFactory/cove-browser/releases/download/desktop-v0.4.0/Cove-Lab-Linux-x64) · [Signed manifests](https://github.com/TheSoftFactory/cove-browser/releases/tag/desktop-v0.4.0) · [Installation and limitations](lab/desktop/README.md)

These first desktop previews download and verify Chromium separately. Windows uses a publisher-signed manifest without Authenticode. Linux requires X11 or XWayland and a working Chromium sandbox. Read the [Ubuntu setup](lab/desktop/README.md#ubuntu) before launching on a restricted system. Use disposable data while testing.

**[Download Cove Lab 0.3.9 for Apple silicon](https://github.com/TheSoftFactory/cove-browser/releases/download/lab-v0.3.9/Cove-Lab-Mac-arm64.zip)** · [Release notes, signed manifest and checksums](https://github.com/TheSoftFactory/cove-browser/releases/tag/lab-v0.3.9)

Chromium and GPUI are the development default on `main`. The Mac preview requires macOS 14 or newer. The app has a local signature and a separately signed update manifest. It lacks Apple Developer ID and notarization. macOS may block opening it. See [Apple’s guidance](https://support.apple.com/en-us/102445). Use disposable data and keep an established browser for sensitive work.

Quit previous Lab builds, extract **Cove Lab.app** into a writable applications folder and keep its name. This first install is manual. Lab checks its own GitHub preview channel for signed updates. The WebKit 0.4.2 app, user data and update channel stay separate. [Copy a workspace explicitly](lab/MIGRATION.md) only if you want to try your links in Lab.

- [Using and building Cove Lab](lab/README.md) · [Extension and browser checks](lab/FEATURES.md)
- [Readiness and open issues](lab/READINESS.md) · [Window tests](lab/VERIFICATION.md) · [Media and memory](lab/ENDURANCE.md)
- [Update verification and recovery](lab/UPDATES.md) · [Security](SECURITY.md) · [Contributing](CONTRIBUTING.md)

Start in [lab/](lab/) for Chromium and GPUI. From the repository root on an Apple silicon Mac, run `make` to build the Rust workspace or `make test-chromium` for the local checks after [installing test dependencies](CONTRIBUTING.md). [Packaging](lab/README.md#build) needs the verified engine. Use [the desktop crate](lab/desktop/README.md#build-and-test) to build the Chromium preview on Windows or Linux.

---

# Cove 0.4.2 · WebKit and WebView2

The rest of this guide applies to the original browser. Its root Cargo project and release tags remain available for maintenance.

**[Download Cove for Mac](https://github.com/TheSoftFactory/cove-browser/releases/download/v0.4.2/Cove-Mac-arm64.zip)** · [Release notes and checksum](https://github.com/TheSoftFactory/cove-browser/releases/tag/v0.4.2)

This preview requires an Apple silicon Mac and macOS 14 or later. Unzip the download, move **Cove.app** to Applications and open it. The Mac app uses the hardened runtime, is ad hoc signed and has no Apple notarization. If macOS blocks it, review [Apple’s safety guidance](https://support.apple.com/en-us/102445) before deciding whether to open it. Windows and Linux users can [build from source](#build-and-change-it).

Cove is an independent, MIT-licensed desktop browser inspired by Arc. No account, sign-in service or telemetry is required. This is an early release for testing and contributions. Keep an established, updated browser for sensitive work. Use test accounts to evaluate sign-in flows. Read the [0.4.1 security review](SECURITY-REVIEW.md) and [sign-in limits](SECURITY.md).

Rust owns the windows, tabs, rules, native webviews and local data. Each page uses WKWebView on macOS, WebView2 on Windows or WebKitGTK on Linux. The controls are bundled HTML, CSS and JavaScript in a separate local webview. The app has no Electron, Node runtime or local server.

**New in 0.4.2** · Cove opens groups of links together and keeps background tabs off the Mac window until you select them. Both sides of a split stay visible. WebKit can pause work in hidden tabs. Read the [ten-tab measurements and limitations](PERFORMANCE.md#experiment-5--background-page-views-on-macos).

![Cove start page on macOS](Preview.png)

## Bring over your links

[Arc's announcement](https://arc.net/) sets the desktop shutdown for **December 22, 2026**. Save a separate copy of any data you need while Arc is accessible.

1. On Mac, choose **Arc → Settings → Advanced → Export Data**. On Windows, go to **Settings → Advanced → Export Spaces and tabs → Export Data**. Keep the original `Arc Data Export.md` somewhere safe.
2. In Cove, choose **Import from Arc** on the start page or **+ → Import links** in the lower left. Select the Markdown file or an HTML bookmark export.
3. Check the listed Space names, total links, favorites and skipped entries. Click **Import** to add them. Switch Spaces by clicking the Space name or the dots along the bottom. Use **+ → Export links** to make a portable Markdown copy.

Cove interprets headings, list indentation and link labels. Nested folders become a single path such as `Reading / Science`. Shared favorites with identical saved addresses merge. Importing the same file twice can add duplicate Spaces. Empty Spaces and empty folders may be omitted. Import supports UTF-8 files up to 16 MB and 20,000 links. It only accepts HTTP(S) links without embedded credentials. It leaves imported links unloaded until selected. Tests used representative examples, not your personal export. Check that the grouping matches your original before relying on it.

Passwords, cookies, extensions, browsing history, Boosts and Easels are outside this import. On Mac, use **Window → View Library → Easels → Export All Easels** in Arc to keep a separate web archive. See [Arc's export guide](https://resources.arc.net/hc/en-us/articles/25583851606039-How-Do-I-Export-My-Data-from-Arc).

## Run a build

| System | How to start |
| --- | --- |
| Apple silicon Mac, macOS 14+ | Open `Cove.app` directly or unzip the Mac package. You can move it to Applications after quitting. The build is ad hoc signed and has no notarization. |
| Windows x64 | Extract the whole ZIP. Keep `WebView2Loader.dll` next to `Cove.exe`. Run the executable with the [Microsoft WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) installed. The executable is unsigned. |
| Linux x86-64 | Use a recent glibc distribution with GTK 3, WebKitGTK 4.1 and a graphical desktop. Extract the archive and run `./cove` inside the folder. On Debian 13 install `libwebkit2gtk-4.1-0`, `libgtk-3-0t64`, `libdbus-1-3`, `libwayland-client0` and a desktop file chooser portal. |

Mac builds, tests and releases target Apple silicon only. The local x64 Windows GNU and Linux packages were cross-compiled on a Mac. The hosted Windows and Linux jobs run native unit tests and package the app. Interactive sign-in and device tests are still outstanding on both systems.

## Using the sidebar

- **Favorites** are the icon tiles shared by all Spaces. The sample sites can be changed or removed by right-clicking a tile.
- **Pinned tabs** keep a saved address. Use a tab's menu to reset a pin after following links, save a new address or rename it. Closing a pin with the keyboard unloads it while keeping its place. The × on its row moves the pin to the archive.
- **Today** contains temporary tabs. Clear archives the unselected Today tabs. Automatic archiving starts off. Set a delay from 12 hours through 30 days in Settings.
- **Spaces** have independent tabs, folders and colors. Use the dots to switch and the menu beside the Space name to edit. Each Space has an assigned login profile.
- **Drag** a tab onto a folder, another tab, the Space heading, the New Tab row or a Space dot. Right-click for more options. Drag the right edge of the sidebar to resize it.
- **Split View** opens two pages side by side. Option+Shift-click on Mac or Alt+Shift-click on Windows and Linux opens a link alongside the current page. Click the split icon again to return to one page. Only the primary selection is restored at launch.
- **Search** uses DuckDuckGo by default. Change it to Google or Bing in Settings. New Tab searches open tabs and commands as you type. Use the arrow keys to select a match, Enter to open, Shift+Enter to split, or Escape to dismiss.

| Action | Mac | Windows / Linux |
| --- | --- | --- |
| New tab or command | ⌘T | Ctrl+T |
| Edit current address | ⌘L | Ctrl+L |
| Toggle sidebar | ⌘S | Ctrl+S |
| Pin or unpin | ⌘D | Ctrl+D |
| Open or end split | ⇧⌘D | Ctrl+Shift+D |
| Close or reopen | ⌘W / ⇧⌘T | Ctrl+W / Ctrl+Shift+T |
| View archive | ⇧⌘A | Ctrl+Shift+A |
| Back / forward | ⌘[ / ⌘] | Ctrl+[ / Ctrl+] |
| Find on page | ⌘F | Ctrl+F |
| Reload | ⌘R | Ctrl+R |
| Start page | ⇧⌘H | Ctrl+Shift+H |
| Settings | ⌘, | Ctrl+, |

Some webviews or pages may intercept shortcuts. Find uses the page engine's text search. Site logins that need popup relationships, file downloads, media playback and permission prompts vary by engine. Scripted windows and form targets use native related webviews so sign-in callbacks can reach their opener. Cove denies permission requests handled by its native webview callback.

## Workspace tools

Open the four-square button on the start page or the bottom of the sidebar. The keyboard shortcut is ⇧⌘K on Mac or Ctrl+Shift+K on Windows and Linux. To jump directly to a tool, open a new tab and type `>` followed by a command name.

### Air Traffic Control

![Testing a route in the Mac build](Routing.png)

Click **New rule**, choose a match and destination, then save. Try **Domain and subdomains** with `example.org` and **Space · Work**. Test `https://docs.example.org/guide` in the panel. It should show a new Work tab. The test runs locally and never visits the link.

Rules run in the order displayed. Move exceptions above general rules. Choose an exact host to exclude subdomains. Prefix and contains checks are literal and case-sensitive. Domain comparisons check host boundaries. Use **Any URL** with a source label for a sender-specific rule. Supported targets are a Space, the current Space, Peek and Little Cove. Turn on the Little Cove fallback to catch unmatched external links.

The command bar, ordinary new-tab links and incoming web links use the rules. Recognized sign-in callbacks stay in the current Space. Scripted popup windows and form targets stay in the opening profile. Editing the current page, following a regular in-page link, selecting an existing tab, restoring an archived tab and explicitly requesting a split or preview keep their selected destinations. Source labels are optional. The command bar uses `Cove` and routed new-tab links use `Popup`. Standard OS opens arrive without attribution. A launcher can label a link by supplying `--from=Mail` before the URL. Labels are routing hints anyone can supply.

```sh
./cove --from=Mail https://example.org/
```

Cove upgrades public HTTP addresses to HTTPS. Plain HTTP is limited to loopback for local development. Sites without HTTPS may no longer load. Page-initiated popups have a two-second cooldown. A routing rule that would move an ordinary new-tab link into a different login profile asks for confirmation. Recognized sign-in callbacks stay in the originating profile. An already open instance checks its local inbox roughly once a second. Incoming links wait while a dialog is open. To use the OS link handler, place the app in its permanent location first.

- On macOS, open the bundle and choose Cove under **System Settings → Desktop & Dock → Default web browser** if desired.
- On Linux, run `sh register-linux.sh` in the extracted folder, then choose Cove in your desktop settings. To unregister, change the default and remove the per-user `org.covebrowser.desktop` entry from the applications directory.
- On Windows, review and run `.\register-windows.ps1` in PowerShell alongside the extracted executable. Select Cove under **Settings → Apps → Default apps**. The script adds a per-user client named Cove, the CoveBrowser2URL handler and a Cove entry in RegisteredApplications. It leaves your current default unchanged.

### Peek and Little Cove

Shift-click a web link to preview it in the main window. Press Escape or use × to dismiss it. Choose **Open tab** or **Split** to keep the address. Promotion loads a new view, so unsaved form input and the preview's back stack stay behind. Right-click a sidebar tab for both preview modes. Little Cove is a separate window with an editable address. Enter `>little` in a new tab to launch it directly. Up to 12 previews can be open together. Quitting the main window ends the app.

### Profiles

The default Personal and Work Spaces use different site data stores. Newly created Spaces inherit the active profile. Choose **Profiles** to assign, create or rename a profile. Save unfinished work before switching. The Space returns to Start, unloads its pages and keeps the links. Favorites share their saved URLs. A profile change resets them to their pins. Profiles are for separate site logins. Anyone who can open this workspace can see its tabs, archived links and Easels and can switch profiles.

### Boosts and Easels

Open a site and select the lightning bolt. Try **Warm paper**, use a CSS selector to hide an element, or edit the CSS. **Apply Boost** saves one stylesheet per exact hostname and profile. Scheme and port are ignored. Some sites may block the styling. Turn it off to restore the site's styles.

**Easels → New Easel** creates a scrollable canvas. Add a note or the current tab, drag cards by their handles and change colors. The pencil toggles freehand drawing. Undo removes the latest stroke. Use **Save** before quitting. The latest unfinished draft is only available in memory until you open another canvas or quit. Export produces a standalone HTML document containing text, links and vector strokes. There is no live embed service or multiplayer editing.

### Extensions

Use **Extensions → Choose extension folder** and select `examples/reader` to try the included sample. In the Mac bundle it is under `Contents/Resources/examples/reader`. Review the site list, approve and reload [Example Domain](https://example.org/). A small paper caption should appear under the heading.

The portable loader accepts a limited Manifest V3 format with local CSS and JavaScript, explicit origins such as `https://example.org/*`, and top-level content scripts run after load. No background workers, browser APIs, permissions, toolbar actions, broad match patterns, automatic updates or Chrome Web Store client. It copies up to 1 MiB per extension. Scripts run in the page's JavaScript environment. Reload pages after disabling or removing scripts. Only install trusted code. Portable scripts and Boosts skip common login routes and check for sensitive form inputs when applying changes. Forms added later may still be visible to scripts.

Windows also offers experimental WebView2 extension loading from a parent folder of unpacked extensions. Use a dedicated directory you control. The runtime may reject extensions and does not supply Chrome's toolbar. Restart Cove after enabling or disabling this option.

### Device sync

1. On device A, select **Device sync**, give it a name, leave the key blank and choose a new, empty folder. Save the displayed 64-character key in a safe place outside this folder.
2. Share the folder between computers using a tool you control. Cove has no server, account, key recovery or file transport.
3. On device B, type a different device name, enter the same key and choose the synced copy. Give the files time to arrive. Use **Refresh**, then **Add to library** beside a device to merge its items.

Cove checks about every 15 seconds while connected. Each device publishes an encrypted snapshot of favorites, pinned addresses, open tab URLs, folder and Space labels, and saved Easels. It keeps its own file. The pairing key stays in memory for the current run. Reenter it on the next launch. Select **Show key** to see it again. It hides after 30 seconds or when the window loses focus. Keep sync folders outside your profile and avoid syncing any folder that contains the profile. Disconnect stops updates and leaves the encrypted copies intact.

Merging adds links to matching Space and folder names, skips repeated URLs within a folder and makes separate copies of changed Easels. It never mirrors deletions or changes existing profile assignments. Imported links remain dormant until opened. The limit is 16 MiB per snapshot and 20,000 links. Pair only trusted devices. Ordinary URL queries and private notes are included. Cove filters familiar sign-in parameters, but cannot recognize every sensitive link. Scripts, Boosts, site logins, history and archived tabs are excluded.

### Browsing activity

History starts disabled. Turn it on to keep the latest 1,500 distinct profile and URL pairs in a separate local file. Search and clear the current profile from this panel. Download results last for this run. **Clear site data** asks the system engine to clear the active profile's web storage and can sign you out. This requires a loaded page and separate confirmation.

Choose **Private window** or press ⇧⌘P / Ctrl+Shift+P and enter an address. The temporary window requests the engine's incognito mode, skips extensions and Boosts, and stays outside the session, history, download list and device sync. A popup opens another temporary window. Downloaded files remain on disk. Private browsing gives no anonymity from sites, networks or system logs. Use a current WebView2 runtime on Windows.


## Signing in

Cove preserves the opener relationship for scripted sign-in windows. Check the HTTPS origin in the native title bar before entering credentials. Do not enter credentials in a blank window or while the address is changing. The window closes when its opener is removed. Sites that need nested popups, downloads inside popups or cross-profile login can still fail.

On macOS, **Cove → Passkey Access** shows whether this build has browser credential permission. This preview lacks Apple’s managed entitlement. Passkeys and hardware security keys are unavailable for general website use on this Mac build. Choose a different method provided by the site or keep a supported browser for that site. Other platforms still need device tests. See [sign-in coverage and limitations](SECURITY.md#sign-in-coverage).

## Updates

If you use 0.2.x or earlier, install this version manually once. Official installations from 0.3.0 onward can receive signed preview releases automatically. The official Apple silicon preview checks GitHub daily for signed releases and installs a verified package on the next launch. Use **Settings → Automatic preview updates** to disable checks or **Check now** to run one. GitHub receives your network address and app version. See [update verification and recovery](UPDATES.md) and [the sign-in test record](SECURITY.md#sign-in-coverage). Read the [measured CPU, memory and startup results](PERFORMANCE.md) for Apple silicon.

## Updating from 0.2.x

Quit the previous version before opening 0.4.2. The same workspace is used. Before updating, keep a private backup if you need to recover old URLs. During migration, HTTP links outside loopback upgrade to HTTPS. Recognized callback URLs are reduced to the site root in saved tabs. History entries and routing rules containing recognized credentials are removed. The prior backup in the workspace is replaced. Existing exports, externally synced snapshots and browser-engine caches are outside this migration.

## Local data and limits

The profile folder is `~/Library/Application Support/CoveBrowser2` on macOS, `%LOCALAPPDATA%\CoveBrowser2` on Windows and `$XDG_DATA_HOME/CoveBrowser2` (normally `~/.local/share/CoveBrowser2`) on Linux. `session.json` contains plain-text URLs, titles, saved pins, preferences and the last 500 archived links. URLs can contain private data. Saved Easels, Boosts and routing rules also live in this file. The browser engine manages website data and cookies. The optional history file and installed add-ons are local and unencrypted. Quitting, clearing the tab archive or switching Spaces does not erase that data.

Cove writes a temporary file and replaces the saved session. On launch it saves the previous valid file as `previous.json`. To recover, quit Cove, back up both files, then copy the good backup over `session.json`. Only one process may use a given session at once. The optional `COVE_PROFILE` environment variable changes Cove's session directory.

Cove 0.2 and 0.3 use a separate directory from 0.1. To carry over your links, export them from 0.1 and import the Markdown file into 0.3. Website sign-ins do not transfer. A Space imported from Arc uses the active profile until reassigned.

**Release limits.** Cove has no password vault, dedicated phishing protection service or independent security audit. Site compatibility, media, camera and microphone access, popup authentication, downloads and keyboard handling depend on the engine. Keep your system engine current. This project is independent of The Browser Company. See [security and data handling](SECURITY.md) and [contribution checks](CONTRIBUTING.md).

## Build and change it

Use current stable Rust with the platform's native development tools. The included lockfile was built with Rust 1.100.1. On a Mac use macOS 14 or later and install Xcode Command Line Tools. On Windows use the MSVC toolchain, Visual Studio C++ build tools and WebView2. On Debian or Ubuntu install the development packages first.

```sh
sudo apt-get install build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libdbus-1-dev libwayland-dev libxdo-dev
```

From the folder containing `Cargo.toml` run

```sh
cargo test --locked
cargo run --locked --release
```

For a Mac app bundle, run `sh packaging/macos.sh`. This builds `target/Cove.app`. Native Windows MSVC and Linux builds use `cargo build --release --locked`. The GitHub Actions workflow builds and tests all three platforms on native runners.

| To change | Start with |
| --- | --- |
| Tab rules and default sites | `src/model.rs` |
| Browser lifecycle, webviews and events | `src/main.rs` |
| Update checks and installation | `src/updates.rs`, `packaging/` |
| Menus on macOS | `src/menu.rs` |
| Import, export and session files | `src/import.rs`, `src/profile.rs` |
| Sidebar, commands, themes and artwork | `ui/app.js`, `ui/style.css`, `ui/scene.js` |
| Routing and preview windows | `src/workspace.rs`, `src/preview.rs`, `ui/preview.html` |
| Workspace tools and Easels | `src/tools.rs`, `ui/tools.js`, `ui/tools.css` |
| Extensions, activity, encrypted libraries | `src/addons.rs`, `src/activity.rs`, `src/relay.rs` |
| Shortcuts inside websites | `ui/page.js` |

For implementation notes and test coverage, see [REFERENCE.md](REFERENCE.md). The original Cove code uses the MIT license. See [third-party notices](THIRD-PARTY.txt) for dependencies.
