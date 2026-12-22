# Cove Lab for Apple silicon

This branch tests GPUI 0.3.0 alongside the complete desktop browser from [ungoogled-chromium for macOS](https://github.com/ungoogled-software/ungoogled-chromium-macos/releases/tag/159.0.8154.112-1.1). It has its own Cargo package, application identifier and profile. The normal preview and the experiment can coexist.

**Use disposable data only.** This build has no automatic engine, extension or app security updates. The outer app has an ad hoc signature. The enclosed upstream browser retains its original Developer ID signature. Keep sensitive sessions in a maintained browser.

## What opens

Launch **Cove Lab.app**. Chromium displays the page, address bar, tab strip, permission prompts and extension toolbar. A separate native GPUI window appears alongside it. Use the sidebar to create, switch, close, pin or reload tabs and open bookmarks, history, downloads, settings and extensions. The star pins a tab. Closing the sidebar leaves Chromium open. Click the Cove sidebar extension icon to reopen it. Quit Chromium to end the session.

The windows can be moved independently. The sidebar lays out the first regular browser window when it connects and lists up to 800 regular tabs. Private tabs are excluded. The browser retains its own controls so that real extension actions and permission prompts remain accessible. Spaces, Boosts, Flight Control, split layouts, profile import, device sync and other features from the preview have not been ported.

The launcher creates `~/Library/Application Support/CoveChromiumLab`. For automated tests, `COVE_LAB_ROOT` selects an absolute parent directory for this isolated profile. Do not put a comma in the application path. Chromium uses commas to separate extension paths.

## Chrome extensions

- **Extensions** opens Chromium's own extension manager. Use **Developer mode → Load unpacked** only with reviewed folders from trusted publishers. The runtime reads the contents of those folders after installation.
- **Web Store** opens Google's catalog. On a detail page, click **Download CRX from Google** to request a package. The sidebar rechecks the current listing and uses a fixed HTTPS endpoint. This sends Google the requested extension ID, browser version and normal connection metadata. The action does not install code silently. Chromium decides whether it can install the file. Check the publisher, requested permissions and updates yourself.
- This is the full Chromium extension system with its own toolbar. [Upstream documents differences from Google's store](https://github.com/ungoogled-software/ungoogled-chromium-wiki/blob/master/faq.md). Automatic store updates, one-click installation, Google identity services, vendor-specific password manager integrations and every third-party extension are not guaranteed. No third-party extensions ship in the lab package.

## Privacy and isolation

The GPUI executable doubles as a native messaging host. A bundled Manifest V3 worker uses only the tabs and nativeMessaging permissions. It needs tab metadata to display the sidebar. It never injects code into pages and sends the native process short titles, hostnames, state flags, tab IDs and a listing ID for supported store pages. Titles themselves can contain private text. The panel keeps its data in memory. It accepts framed messages capped at 1 MiB and sends fixed commands. The host manifest is scoped to the disposable browser profile or the separate lab profile and lists only the sidebar extension origin. The extension key identifies the unpacked extension. Protect the files on disk.

No debugging port, external control service, analytics SDK or reporting endpoint is added. The launcher asks Chromium to turn off sync, background networking, crash reporting and several online features. It retains the browser sandbox and certificate validation. These switches and upstream privacy patches do not prove that every runtime feature stays offline. Requests made by pages, searches, user-selected store actions, operating system services and installed extensions have separate privacy implications. See the [measurements](RESULTS.md).

## Build

Use an Apple silicon Mac with macOS 14 or later, the command line developer tools and current stable Rust. The GPUI platform crate uses runtime Metal shaders. Run from this directory. The following expects the upstream arm64 disk image and a fresh output folder. Mount the verified image and copy Chromium.app to a staging folder first. Preserve its original signature.

```sh
echo 'fa9340288e7609d1d345ac5a35482aef088353e3fd5845c9fc708f92ffda7ee8  ungoogled-chromium_159.0.8154.112-1.1_arm64-macos.dmg' | shasum -a 256 -c -
cargo fmt --check
cargo test --release --locked
cargo clippy --release --locked --all-targets -- -D warnings
node tests/panel.mjs
sh package.sh "/absolute/path/Chromium.app" "/absolute/path/output"
```

The packaging script checks the engine version, identifier, signer and macOS trust assessment. Retest and update the package version check, store request version, digest and notices together when changing the engine. Keep the upstream bundle intact. This experiment is for local testing. Review engine and dependency licensing before redistributing it.

## Reproduce the checks

```sh
export LAB_APP="/absolute/path/output/Cove Lab.app"
export COVE_APP="/absolute/path/Cove.app"
python3 tests/runtime.py "$LAB_APP"
python3 tests/runtime.py "$LAB_APP" --ubol "/absolute/path/verified-uBOL"
python3 tests/runtime.py "$LAB_APP" --idle 75
```

The runtime test uses temporary profiles with the actual browser, sidebar and native host. Its local extension fixture has additional permissions confined to that test profile. The test maps an ad hostname to loopback in the disposable process. Confirm that the control request reaches loopback and the blocker prevents it. The idle test uses only the bundled extension. The raw NetLog is deleted with the test profile.

For performance testing, install psutil 7.2.2 in a Python environment. Run the following separately on an idle machine. They open [ten public pages](tests/benchmark/urls.txt). The Safari command uses an already-running Safari session. It leaves the test tabs and may leave history in that session. Back up important work and use a clean window for repeat comparisons.

```sh
python3 tests/benchmark/bench.py cove > cove-trial.json
python3 tests/benchmark/bench.py lab > lab-trial.json
python3 tests/benchmark/bench.py safari > safari-trial.json
```
