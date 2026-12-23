# Cove Lab 0.3.9 for Apple silicon

Cove Lab is the native preview browser on `main` built with Rust, GPUI, AppKit and [ungoogled Chromium 159.0.8154.112](https://github.com/ungoogled-software/ungoogled-chromium-macos/releases/tag/159.0.8154.112-1.1). It uses the Cove 0.4.2 workspace model, colors, icons and Start Page artwork. No account is required.

**Use disposable data.** This locally signed app has no Apple notarization. [Signed Lab updates](UPDATES.md) use a separate GitHub channel. See the [0.3.7 ten-page comparison](BENCHMARK-0.3.7.md), [0.3.6 measurements](BENCHMARK-0.3.6.md), [0.3.5 measurements](BENCHMARK-0.3.5.md), [0.3.4 measurements](BENCHMARK-0.3.4.md), [0.3.3 measurements](BENCHMARK-0.3.3.md), [0.3.2 measurements](BENCHMARK-0.3.2.md) and [older 0.2.0 results](RESULTS.md). The 0.4.2 WebKit preview has a different app ID, profile and update channel.

Read the [0.3.9 verification notes](VERIFICATION.md), [media and memory results](ENDURANCE.md) and [release readiness checklist](READINESS.md) for coverage and limits.

## Try it

Quit earlier Cove Lab versions before opening 0.3.9. Versions 0.3.0 through 0.3.9 share a profile. The WebKit preview uses separate storage. [Copy your links and Spaces](MIGRATION.md) only if you choose.

- The sidebar belongs to each browser window. Press ⌘S to hide or restore it. Drag the divider to adjust its width. The clock uses local time. Change to a 24-hour clock in Preferences.
- Press ⌘T to search, open a tab or run a command. Use the up and down arrows to choose an item, Return to activate and Escape to dismiss. Type `>` to filter commands. Click the GPUI address bar or use ⌘L to edit the current address. Shift+Return opens a regular link or search alongside the active page. Use the sliders beside the address to ask Chromium for site information when available. Search in the Cove bar uses the provider you choose in Preferences.
- Shift-click a regular web link for Peek or Option-Shift-click to keep the new page in Split. Escape closes an active preview. Scripts, frames, downloads, private browsing and some sign-in links use Chromium’s ordinary behavior. A new-tab link can use Air Traffic Control when the site allows the opener to be dropped.
- New regular web tabs appear in the workspace automatically. The same row follows a page through navigation, pinning and moves between windows. A saved link without a running page opens on demand. Right-click a row or Favorite for tab options. Drag a tab onto a folder, another tab, a Favorite, New Tab or a Space. Confirm moves that cross profiles and save your work first.
- Press ⌘D to pin or unpin. Closing a pin returns it to its original address. Ordinary closed tabs go to Archive. Use ⇧⌘T to restore one. Closing a window retains its workspace links. Unload a background page from its tab options only after saving unsent work.
- Click the Space name for folders and themes. The archive and tools buttons sit at the bottom left. The plus button opens more tools, including import, export and private windows. Review the summary before importing Arc Markdown or browser bookmarks.
- Open Air Traffic Control with ⇧⌘K. Test rules without loading a page. The navigation column also includes profiles, Boosts, Easels, extensions, sync, browsing activity, Spaces and Preferences. Pair a dedicated shared folder with a private key to exchange encrypted snapshots. A paired workspace checks for changes about every 30 seconds.
- Pin, split and extension actions sit next to the address. Find, Peek, Boosts and zoom appear in the lower toolbar when space permits. Use Escape to close an active Peek. Choose Open tab or Keep split to keep it. Little Cove opens a popup.
- Private windows have their own sidebar rows. ⌘T, ⌘L, selecting a row and closing the current tab work within that window. Private input and tab rows stay out of the workspace connection. The local editor uses the selected search provider. The workspace extension still has no incognito access.
- In Easels, select a board or create one. Use **＋ Note** or **＋ Current tab**. Drag the Move handle to reposition a card, or use Color to cycle its background. Pick an ink color and draw on the canvas. Undo removes the latest stroke. Select Save Easel to persist the board before closing it.

## Scope of this preview

| Area | Current behavior |
|---|---|
| Windows | GPUI draws the sidebar, address bar, navigation controls and pinned extension actions. macOS supplies the window buttons. Cove clips the browser frame to the document and hides Chromium’s separate full-screen titlebar views. Hiding the sidebar leaves tabs accessible with keyboard shortcuts. An unrecognized layout may leave the page blank. There is no fallback that intentionally reveals a tab strip. |
| Profiles | Personal and Work use separate Chromium data directories. Opening a Work link launches a separate instance with its own workspace. Existing pages and the Chromium address bar remain in their originating profile. |
| Routing | The outer app declares HTTP and HTTPS support. Incoming macOS web events use the first matching rule in a regular window, including Peek and Little Cove. Sender names are best effort. Cove never changes the default browser. Direct command-line launches with `--from=Mail` choose a profile, reject mixed profiles and open regular tabs. |
| Editing | The command bar, forms and test-link fields share a GPUI editor. Click or drag, double-click a word, triple-click the field, extend with Shift, move or delete by word with Option, or use ⌘Z and ⇧⌘Z. A per-window AppKit input context supplies marked text and commits. Pairing fields have no clipboard export or undo history. Website editors stay with Chromium. |
| Security | Chromium owns site information, permission prompts, authentication, extension popups, the pin menu, settings and downloads. GPUI displays the origin and an editable address. A displayed scheme alone does not establish a page’s trustworthiness. Check site information before sharing data. This build has no dedicated update feed. Clearing the workspace archive leaves browser data in place. New links are stored in plain text locally. Login callback filtering is best effort. |
| Platforms | The Mac host requires Apple silicon. [Windows and Linux previews](desktop/README.md) have their own requirements, limitations and update channel. |

## Third-party tracking scripts

Regular windows block selected third-party analytics, session recording, pixel and ad auction scripts by default. The bundled rules use Chromium’s declarative request filters. They target script requests only. They cannot stop all tracking. The workspace extension does not run in private windows, so those windows get no protection from this list.

If a site breaks, visit it, press **⌘,** to open Preferences, choose **Allow on** for the displayed host and confirm. Reload the page. The exception applies to that host and its subdomains in this profile, including embedded frames on those pages. Choose **Remove exception** there to restore blocking. The profile switch suspends all these rules and keeps your existing exceptions. Reload open tabs after changing either setting. The change cannot undo a request that already ran.

Chromium stores the exceptions locally as dynamic rules. This records hostnames even after a tab closes. Removing a workspace link or clearing its archive does not remove the exception. Sites may depend on a script for functions such as consent, sign-in or checkout. Keep an exception only if needed.

## CPU and memory in this build

Lab 0.3.7 raises the initial video buffering target from four to six frames to absorb short bursts of data near the start of playback. This can delay playback and costs buffer space. It does not lower resolution or cap frame rate.

Lab brings in distant lazy images and frames closer to the viewport. For Chromium’s 4G connection class, lookahead is 480 CSS pixels for images and 800 for frames. On an unclassified connection it is 960 and 1,600 pixels. Eager resources and slow-network settings are unchanged. If you scroll quickly, you may see content arrive later. GPUI uses a two-drawable Metal layer for the controls. The web surface has its own compositor. This release retains 0.3.5’s garbage collection schedule and the engine defaults for video acceleration, GPU eligibility and WebGPU safety.

V8 waits longer before allocating feedback for a JavaScript function or compiling optimized versions of it. This can save work for short scripts during navigation. Busy scripts can take longer to reach their fastest code. The settings apply to extensions too. WebAssembly and JavaScript loop optimization remain enabled. Chromium’s allocator holds fewer empty spans for reuse. It can need more allocations if a page starts using that space again.

When you switch away during the first paint, eligible chained timers in the hidden page can run less frequently after 15 seconds. Chromium still decides which pages and timers qualify. Tabs created in the background keep Chromium’s separate timer behavior. The workspace groups title and loading changes from inactive, unsplit web tabs for up to two seconds. Switching tabs, changing the URL or entering a split uses the normal 85 ms scheduling path. Changes to the title can appear later in the sidebar. Pages that poll for updates can show stale information until you bring them back. Lab sets no new tab suspension rule or renderer count limit.

Lab lets V8 choose how many threads to use for collection. Its memory reducer can begin after 15 seconds instead of 30 for a newly eligible heap. This can bring work forward on both visible and hidden pages. It keeps the single-pass setting. Blink can keep strong references to up to 4 MiB of reusable resources per cache with a 1 MiB threshold per resource. Large assets may need to be decoded or fetched again. These thresholds do not limit the size of a page or its JavaScript heap.

Five seconds after the last window leaves the Start Page, GPUI releases the shared decoded landscape and requests removal of its texture. The next visit decodes the original artwork again. Regular windows check pinned buttons directly every three seconds when active and six in the background as the run loop wakes. Changes typically appear within that interval. A full check after 30 seconds covers missed signals. A button press always looks up the current target. Private windows continue using full local reads.

See the [measurements and limitations](BENCHMARK-0.3.7.md) before comparing engines.

## Chrome extensions

- **Extensions** opens a GPUI list of pinned actions in a regular window. Use **All extensions and pin settings** to pin or unpin actions in Chromium’s menu. GPUI loads the extension’s local PNG action icon or manifest icon when its title or name matches uniquely. The fallback is a tools glyph. Badges, dynamically replaced art, non-PNG formats and unmatched localizations may differ from the engine’s menu. A click invokes the engine’s action, including its popup if present. At most five shortcuts fit in the toolbar. **Manage extensions** opens Chromium’s extension manager. Use **Developer mode → Load unpacked** only with reviewed folders from trusted publishers. The runtime reads the contents of those folders after installation.
- **Web Store** opens Google's catalog. On a detail page, click **Download CRX from Google** to request a package. The sidebar rechecks the current listing and uses a fixed HTTPS endpoint. This sends Google the requested extension ID, browser version and normal connection metadata. The action does not install code silently. Chromium decides whether it can install the file. Check the publisher, requested permissions and updates yourself.
- The build uses Chromium’s extension runtime. [Upstream documents differences from Google's store](https://github.com/ungoogled-software/ungoogled-chromium-wiki/blob/master/faq.md). Automatic store updates, one-click installation, Google identity services, vendor-specific password manager integrations and every third-party extension are not guaranteed. No third-party extensions ship in the lab package.

## Storage and local signing

The launcher uses `~/Library/Application Support/CoveChromiumLab3`. The 0.2.0 profile and other browsers’ cookies and Keychain items remain separate. Start fresh or import reviewed links. Use an absolute `COVE_LAB_ROOT` for disposable test profiles. Avoid commas in the app path.

The build checks the upstream signature, team, version and exact SHA-256 digest. It makes a host-only copy of the pinned framework and replaces its single Keychain service label with **Cove Lab Safe Storage** before signing. This adds about 243 MB on disk. The original framework and helpers retain their upstream signatures. The launcher keeps normal encryption and browser sandbox settings. A version or digest mismatch stops the build for review.

For a local build you trust, macOS can offer Always Allow for that app and the Cove-specific item. Ignore or deny any unexpected request, including Chromium Safe Storage. Rebuilding can trigger another prompt even with the same local signing requirement. Never share your login password or signing directory. This local identity does not confer Apple Developer ID trust.

## Browser boundary

`mac/main.mm` uses Chromium’s event loop and a GPUI Metal view per browser window. A hidden backing window supplies each view. AppKit delivers window geometry, keyboard input and changes to the current time. The bridge reads only the browser frame’s own accessibility roles, address field, extension buttons and window tab controls. It does not inspect the page accessibility tree. Regular workspace state comes from the bundled extension. Private rows and direct navigation commands stay in the window host. Chrome action labels are matched again before dispatch. Chromium updates window geometry during [full-screen transitions](https://github.com/chromium/chromium/blob/main/components/remote_cocoa/app_shim/native_widget_ns_window_bridge.mm). Cove rechecks the viewport after those changes. The frame layout and Chromium view names are specific to the pinned engine. Localized labels, unusual chrome configurations, split views and new versions may need adjustments. Retest window placement, pointer input, prompts and extension controls on upgrade.

Rust forbids handwritten unsafe code. The bridge crate permits the linker attributes generated by cxx. This does not cover native Objective-C++, the engine or third-party dependencies. The outer launcher has a hardened runtime. The engine host does not.

The bundled Manifest V3 worker exchanges tab and window snapshots with one native messaging host. The local GPUI connection uses a Unix socket under an owner-only temporary directory. The worker has no workspace document, external message handler or remote debugging server. It skips private tabs. An isolated top-level script runs on eligible regular HTTP and HTTPS pages. It listens for trusted primary clicks on links, including Shift-click, Option-Shift-click and eligible links targeting a new tab. It sends the gesture and target URL to the worker. It has no keyboard listener or page message handler. The worker checks the sender, frame, URL, active tab and focused regular window. The native host receives only a fixed link request for ordinary new-tab routing. CSS Boosts require a separate per-host action and permission check. Only grant permission on sites you trust.

Official Lab packages contact GitHub for updates. Cove includes no analytics service. Launch settings request disabled background networking, sync and crash reporting. Sites, search providers and extensions can still generate traffic.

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

The optional local identity lives under `~/Library/Application Support/CoveLabBuild`. Without `COVE_LOCAL_SIGN=1`, the build uses an ad hoc signature. The script checks the upstream application version, identifier, signing team and Mac trust assessment. Package version, engine digest, extension download version and notices need review together. See [third-party notices](THIRD-PARTY.txt). Review upstream redistribution terms and licensing before sharing a binary.

## Reproduce on a test Mac

Run these checks from this directory. Use a fresh test directory and no personal accounts. The test copies use [Chromium's test Keychain](https://github.com/chromium/chromium/blob/main/docs/mac_build_instructions.md#avoiding-system-permissions-dialogs-after-each-build) for temporary browser profiles only. Installed Lab uses normal macOS Keychain behavior. The tests do not establish password persistence in an installed build.

```sh
export LAB_APP="/absolute/path/output/Cove Lab.app"
export COVE_APP="/absolute/path/Cove.app"
sh tests/window.sh "$LAB_APP"
COVE_TEST_GESTURES=1 sh tests/window.sh "$LAB_APP"
python3 tests/workspace.py "$LAB_APP"
python3 -B tests/benchmark/tracking.py "$LAB_APP"
python3 -B -m unittest discover -s tests/benchmark
python3 tests/profiles.py "$LAB_APP"
python3 tests/runtime.py "$LAB_APP"
python3 tests/runtime.py "$LAB_APP" --ubol "/absolute/path/verified-uBOL"
python3 tests/runtime.py "$LAB_APP" --idle 75
```

The window test relinks a temporary copy. It opens regular and private windows, enters and exits macOS full screen twice, clicks an extension action and checks pointer coordinates against a local page. Leave the test windows in focus until it finishes. Set `COVE_TEST_ART` to a private output folder to save disposable window renders. That mode uses a software Chromium compositor so that the current-process capture includes the page. Ordinary tests use the default compositor. To check a real Keychain item on a test Mac, run `python3 tests/storage.py "$LAB_APP"` or supply two successive locally signed builds. This last check uses fresh browser profiles, the persistent Cove-specific item and a synthetic loopback cookie. The extension fixture adds permissions only in its temporary profile. The ad request is mapped to loopback. Browser test logs disappear with the profile.

Install psutil 7.2.2 in the Python environment before running benchmarks. The fixture gets the engine switches from this checkout. Use the actual 0.3.5 bundle with `--lab-035` to reproduce the control. Using the same switch on a newer bundle keeps its host changes. The `--previous-flags` option reproduces the older 0.3.2 engine settings.

The background test opens a local page, hides it before the first contentful paint, then reselects it after 40 seconds. Keep the window in front. The second case creates the tab hidden and checks state retention and resumption. To run these checks against 0.3.4, pass its bundle and add `--lab-034`. The last case simulates costly polling on a local page, counts workspace reads and checks the selected title. Only that disposable extension copy gets loopback host access.

```sh
python3 tests/benchmark/background.py "$LAB_APP"
python3 tests/benchmark/background.py "$LAB_APP" --created-hidden
python3 tests/benchmark/background.py "$LAB_APP" --created-hidden --expensive --churn
LAB_APP="/absolute/path/to/0.3.5/Cove Lab.app" python3 tests/benchmark/bench.py lab --lab-035 > previous-trial.json
```

Run each trial separately on an idle machine. Safari must already be running. The Safari trial leaves the ten public pages open in that session and may add history. The sleep experiment runs separately with a temporary copy of the bundled extension.

The separate Lab comparison with `--created-hidden` creates the first nine tabs with `active:false` and navigates the front tab to the last site after two seconds. The temporary extension checks those ten tabs again at about 107 seconds. The usual dispatch path and the background-only comparison use different tab creation methods. Keep their results separate.

```sh
python3 tests/benchmark/bench.py cove > cove-trial.json
python3 tests/benchmark/bench.py lab --control > lab-control.json
python3 tests/benchmark/bench.py lab > lab-trial.json
python3 tests/benchmark/bench.py lab --unfiltered > lab-off.json
LAB_APP="/absolute/path/to/0.3.6/Cove Lab.app" python3 tests/benchmark/bench.py lab --lab-036 > lab-036.json
python3 tests/benchmark/bench.py lab --created-hidden > hidden.json
LAB_APP="/absolute/path/to/0.3.5/Cove Lab.app" python3 tests/benchmark/bench.py lab --lab-035 --created-hidden > hidden-reference.json
python3 tests/benchmark/bench.py lab --sleep > lab-sleep.json
python3 tests/benchmark/bench.py safari > safari-trial.json
```

The unfiltered control uses a disposable copy of the extension to turn off blocking through the same command as Preferences. It checks the resulting rule before dispatch. Use the matching signed bundle for each Lab reference. The tracking test uses Chromium’s local matcher, a mock Keychain and a temporary profile. It reopens the profile to check that exceptions and the profile setting persist.

The main ten-site outputs include `session_cpu_seconds` from dispatch through second 115 and `load_cpu_seconds` through second 15. Fresh profiles also report `launch_cpu_seconds` for startup through the 11 seconds before dispatch. Safari uses an existing session and reports no launch figure. The additional polls retain the last CPU readings of processes that exit. They still miss some very short-lived work. Use the same harness for all browsers. Earlier timing reports used fewer samples.

For the separate 31-second startup traces, run the following with the matching bundles. Each diagnostic opens the ten pages in a disposable profile, writes only aggregate counts and thread time to standard output, and removes the temporary trace. Keep tracing disabled for timed trials.

```sh
python3 -B tests/benchmark/trace_pages.py "$LAB_036" --lab-036 --default-tiers
python3 -B tests/benchmark/trace_pages.py "$LAB_036" --lab-036
python3 -B tests/benchmark/trace_pages.py "$LAB_APP"
```

For an existing Chromium JSON trace, run `python3 -B tests/benchmark/trace_cost.py /private/path/to/trace.json`. Timed renderer events need thread timestamps and thread durations. The script sums each thread interval once, with nested time attributed to the innermost scope. Event counts and thread time measure different things. Collect traces only in disposable profiles and keep raw files private.

### Streaming and WebGPU checks

Keep the window visible and in front. The test serves three silent local clips with paced HTTP range responses, then renders a 1080p WebGPU scene with JavaScript physics, a GPU compute pass and 4,096 instanced objects. Use FFmpeg with libx264 and libvpx-vp9. The clips script accepts the path to the binary via `FFMPEG`. It writes only to the specified folder and refuses to replace existing clips. The media files and encoder are separate test tools.

```sh
python3 -B tests/benchmark/test_counters.py
python3 -B tests/benchmark/loading.py "$LAB_APP"
clips="$(mktemp -d)"
sh tests/benchmark/clips.sh "$clips"
python3 -B tests/benchmark/playback.py lab "$clips" --observe
LAB_APP="/absolute/path/to/0.3.6/Cove Lab.app" python3 -B tests/benchmark/playback.py lab "$clips" --lab-036 --observe
python3 -B tests/benchmark/playback.py lab "$clips" --check-4k
python3 -B tests/benchmark/playback.py lab "$clips" --multitask --mixed-4k
python3 -B tests/benchmark/playback.py lab "$clips" --multitask
python3 -B tests/benchmark/playback.py lab "$clips" --multitask --mixed
LAB_APP="/absolute/path/to/0.3.5/Cove Lab.app" python3 -B tests/benchmark/playback.py lab "$clips" --lab-035
LAB_APP="/absolute/path/to/0.3.5/Cove Lab.app" python3 -B tests/benchmark/playback.py lab "$clips" --lab-035 --multitask
python3 -B tests/benchmark/playback.py cove "$clips" --observe
python3 -B tests/benchmark/playback.py safari "$clips" --observe
python3 -B tests/benchmark/playback.py cove "$clips" --count-frames
python3 -B tests/benchmark/playback.py safari "$clips" --count-frames
```

Use `--observe` for the same per-frame instrumentation on all browsers followed by WebGPU. The standalone `--check-4k` regression check requires a visible 3840 × 2160 stream, 720 counted frames, zero waits after playback starts and at least 59 delivered frames per second. With `--mixed-4k` the video overlay uses a one-minute 4K stream.

Use the separate frame counter check if the total frame count differs from the 720 encoded frames in a clip. The check records the maximum frame count during playback and the frame submissions reported by the compositor callback. It adds work on every frame. Keep these diagnostic results separate from the main tests.

The mixed option runs the 1080p60 H.264 video and WebGPU scene simultaneously for one minute. The multitasking option requests the first nine public sites in a temporary profile before opening the motion test. The Safari motion check opens one local tab in an existing Safari session. A hidden stage or a returned error requires investigation. The tests measure the supplied workloads and do not establish compatibility with protected video, every codec, games or controllers.
