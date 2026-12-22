# Cove Lab 0.3.0 for Apple silicon

Cove Lab is an experimental native browser built with Rust, GPUI, AppKit and [ungoogled Chromium 159.0.8154.112](https://github.com/ungoogled-software/ungoogled-chromium-macos/releases/tag/159.0.8154.112-1.1). It uses the Cove 0.4.2 workspace model, colors, icons and Start Page artwork. No account is required.

**Use disposable data.** The Mac experiment has no Apple notarization or automatic security updates. The [previous measurements](RESULTS.md) apply to 0.2.0. The 0.4.2 WebKit preview has a different app ID, profile and update channel.

Read the [0.3.0 verification notes](VERIFICATION.md) for coverage and limits.

## Try it

- The sidebar belongs to each browser window. Press ⌘S to hide or restore it. Drag the divider to adjust its width. The clock uses local time. Change to a 24-hour clock in Preferences.
- Press ⌘T to search, open a tab or run a command. Use the up and down arrows to choose an item, Return to activate and Escape to dismiss. Type `>` to filter commands. Use ⌘L to edit the current address. Search in the Cove bar uses the provider you choose in Preferences.
- New regular web tabs appear in the workspace automatically. The same row follows a page through navigation, pinning and moves between windows. A saved link without a running page opens on demand. Right-click a row or Favorite for tab options. Drag a tab onto a folder, another tab, a Favorite, New Tab or a Space. Confirm moves that cross profiles and save your work first.
- Press ⌘D to pin or unpin. Closing a pin returns it to its original address. Ordinary closed tabs go to Archive. Use ⇧⌘T to restore one. Closing a window retains its workspace links. Unload a background page from its tab options only after saving unsent work.
- Click the Space name for folders and themes. The archive and tools buttons sit at the bottom left. The plus button opens more tools, including import, export and private windows. Review the summary before importing Arc Markdown or browser bookmarks.
- Open Air Traffic Control with ⇧⌘K. Test rules without loading a page. The navigation column also includes profiles, Boosts, Easels, extensions, sync, browsing activity, Spaces and Preferences. Pair a dedicated shared folder with a private key to exchange encrypted snapshots. A paired workspace checks for changes about every 30 seconds.
- The page footer provides pin, split, Peek, extension and zoom controls when space permits. Peek uses a split. Little Cove opens a popup. Chromium handles permission prompts, the location and extension toolbar, browser settings and downloads.

## Scope of this experiment

| Area | Current behavior |
|---|---|
| Windows | A native GPUI surface hosts all Cove controls. Regular windows with a recognized horizontal tab strip use only the sidebar for tabs. An AppKit viewport excludes that strip after measuring it against the toolbar. Full screen, private windows, layouts without a visible sidebar and unrecognized layouts retain Chromium tabs. Private windows have a local control sidebar and no workspace tab feed. |
| Profiles | Personal and Work use separate Chromium data directories. Opening a Work link launches a separate instance with its own workspace. Existing pages and the Chromium address bar remain in their originating profile. |
| Routing | Cove searches and links use the 0.4.2 rule model. The launcher accepts `--from=Mail` to choose a destination profile. It rejects mixed-profile batches. Launcher routing does not reproduce Peek or Little Cove. There is no OS default-browser registration. Page links and scripted sign-in flows stay with Chromium. |
| Editing | The command field supports typing, paste, selection of the whole field, arrow keys and deletion. Advanced text editing and input methods need more testing. Easels support cards, links and export. Freehand editing is still missing. |
| Security | The native extension, login and permission UI still belongs to Chromium. This build has no dedicated update feed. Clearing the workspace archive leaves browser data in place. New links are stored in plain text locally. Login callback filtering is best effort. |
| Platforms | The Mac host requires Apple silicon. Windows and Linux still need native host integration. |

## Chrome extensions

- **Extensions** opens Chromium's own extension manager. Use **Developer mode → Load unpacked** only with reviewed folders from trusted publishers. The runtime reads the contents of those folders after installation.
- **Web Store** opens Google's catalog. On a detail page, click **Download CRX from Google** to request a package. The sidebar rechecks the current listing and uses a fixed HTTPS endpoint. This sends Google the requested extension ID, browser version and normal connection metadata. The action does not install code silently. Chromium decides whether it can install the file. Check the publisher, requested permissions and updates yourself.
- This is the full Chromium extension system with its own toolbar. [Upstream documents differences from Google's store](https://github.com/ungoogled-software/ungoogled-chromium-wiki/blob/master/faq.md). Automatic store updates, one-click installation, Google identity services, vendor-specific password manager integrations and every third-party extension are not guaranteed. No third-party extensions ship in the lab package.

## Storage and local signing

The launcher uses `~/Library/Application Support/CoveChromiumLab3`. The 0.2.0 profile and other browsers’ cookies and Keychain items remain separate. Start fresh or import reviewed links. Use an absolute `COVE_LAB_ROOT` for disposable test profiles. Avoid commas in the app path.

The build checks the upstream signature, team, version and exact SHA-256 digest. It makes a host-only copy of the pinned framework and replaces its single Keychain service label with **Cove Lab Safe Storage** before signing. This adds about 243 MB on disk. The original framework and helpers retain their upstream signatures. The launcher keeps normal encryption and browser sandbox settings. A version or digest mismatch stops the build for review.

For a local build you trust, macOS can offer Always Allow for that app and the Cove-specific item. Ignore or deny any unexpected request, including Chromium Safe Storage. Rebuilding can trigger another prompt even with the same local signing requirement. Never share your login password or signing directory. This local identity does not confer Apple Developer ID trust.

## Browser boundary

`mac/main.mm` uses Chromium’s event loop and a GPUI Metal view per browser window. A hidden backing window supplies each view. AppKit delivers window geometry, keyboard input and changes to the current time. The frame layout and Chromium view names are specific to the pinned engine. Retest window placement, pointer input, prompts and extension controls on upgrade.

Rust forbids handwritten unsafe code. The bridge crate permits the linker attributes generated by cxx. This does not cover native Objective-C++, the engine or third-party dependencies. The outer launcher has a hardened runtime. The engine host does not.

The bundled Manifest V3 worker exchanges tab and window snapshots with one native messaging host. The local GPUI connection uses a Unix socket under an owner-only temporary directory. The worker has no workspace document, external message handler or remote debugging server. It skips private tabs. Optional site permissions enable CSS Boosts. Only grant permission on sites you trust.

Cove includes no analytics service. Launch settings request disabled background networking, sync and crash reporting. Sites, search providers and extensions can still generate traffic.

## Build

Use an Apple silicon Mac with macOS 14 or later, the command line developer tools and current stable Rust. The GPUI platform crate uses runtime Metal shaders. Run from this directory. The following expects the upstream arm64 disk image and a fresh output folder. Mount the verified image and copy Chromium.app to a staging folder first. Preserve its original signature.

```sh
echo 'fa9340288e7609d1d345ac5a35482aef088353e3fd5845c9fc708f92ffda7ee8  ungoogled-chromium_159.0.8154.112-1.1_arm64-macos.dmg' | shasum -a 256 -c -
cargo fmt --all --check
cargo test --release --workspace --locked
cargo clippy --release --workspace --locked --all-targets -- -D warnings
node tests/panel.mjs
# Create once on your own Mac. Skip this line on subsequent builds.
python3 -B mac/local_sign.py --create
COVE_LOCAL_SIGN=1 sh package.sh "/absolute/path/Chromium.app" "/absolute/path/output"
```

The optional local identity lives under `~/Library/Application Support/CoveLabBuild`. Without `COVE_LOCAL_SIGN=1`, the build uses an ad hoc signature. The script checks the upstream application version, identifier, signing team and Mac trust assessment. Package version, engine digest, extension download version and notices need review together. Review upstream redistribution terms and licensing before sharing a binary.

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

The window test relinks a temporary copy, exercises the GPUI controls and checks where the page receives a click. Set `COVE_TEST_ART` to a private output folder to save disposable window renders. That mode uses a software Chromium compositor so that the current-process capture includes the page. Ordinary tests use the default compositor. To check a real Keychain item on a test Mac, run `python3 tests/storage.py "$LAB_APP"` or supply two successive locally signed builds. This last check uses fresh browser profiles, the persistent Cove-specific item and a synthetic loopback cookie. The extension fixture adds permissions only in its temporary profile. The ad request is mapped to loopback. Browser test logs disappear with the profile.

Install psutil 7.2.2 in the Python environment for the following trials. Run separately on an idle machine. Safari must already be running. The Safari trial leaves the ten public pages open in that session and may add history. The sleep experiment runs separately with a temporary copy of the bundled extension.

```sh
python3 tests/benchmark/bench.py cove > cove-trial.json
python3 tests/benchmark/bench.py lab --control > lab-control.json
python3 tests/benchmark/bench.py lab > lab-trial.json
python3 tests/benchmark/bench.py lab --sleep > lab-sleep.json
python3 tests/benchmark/bench.py safari > safari-trial.json
```
