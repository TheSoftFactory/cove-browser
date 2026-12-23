# Cove Lab 0.3.9 checks

Apple silicon Mac, macOS 27.3, pinned Chromium 159.0.8154.112. Local checks used disposable profiles, a loopback HTTP server, a sample extension and test-only links. The WebKit 0.4.2 profile and updater are separate.

## Browser windows

The host measures the document and clips the browser surface to its visible bounds. A 45-point GPUI toolbar contains the address, site information button and extension controls. The regular-window fast path leaves private windows on local browser-frame reads. The full-screen tests also check the visibility of the separate macOS titlebar accessories.

| Window tested | Visible sidebar | Page viewport, points | Pointer check from page origin |
|---|---:|---:|---|
| Regular, 1100 × 750 | 250 | 843 × 663 | (140, 130) and (140, 655) |
| Narrow, after full screen | 0 | 573 × 453 | (140, 130) |
| Private, full screen | 250 | 1663 × 1028 | (150, 1005) |
| Regular, full screen | 0 | 1913 × 1028 | (150, 1005) |

macOS can still reveal its own titlebar over the GPUI bar. This appeared in a previous full-screen capture after a tab change. The exit prompt is also preserved.

The loopback page reported its own inner dimensions and click coordinates. Checks covered two regular windows, a private window, entering and leaving full screen, sidebar visibility, the editor after a toolbar click, the command bar, pinning, closing, archiving, moving a live tab and dropping a tab onto Reading List.

The private window opened a page with ⌘L and a second tab with ⌘T. Clicking the first row in full screen switched back to it. Neither private URL nor the synthetic callback marker appeared in the workspace file. The bundled extension has no incognito access. Private data in a window is still available to the browser engine and the websites visited.

## GPUI and extensions

The test pressed a pinned button in GPUI. The unpacked extension received the action and called the local test server. The new gesture capture showed the test shortcut’s PNG artwork. In 0.3.2 a separate test with uBlock Origin Lite also verified its red shield. The 0.3.7 uBlock Origin Lite test checked request blocking. The extension icon loader checks file size, path components, PNG size and ambiguous names. A unique title match is required. No icon images are fetched over the network. Chromium still presents extension-owned popups, site permissions and the list used to manage pins.

The tests use an instrumented copy of the host. Screenshot mode uses the software page compositor and GPUI Metal. The normal run uses GPU acceleration. No screenshot code or synthetic input driver ships in the app.

## Link and input checks

The instrumented window typed part of a loopback address through AppKit, displayed underlined Japanese marked text, committed a family emoji, deleted it with one Backspace and reached the intended URL. The test supplies marked text directly. It does not exercise a real keyboard layout, candidate menu or every input method. Rust tests also cover Shift selection, word movement, double-click, undo, redo, combined accents, flags and deletion.

Shift-click opened a temporary split. The worker confirmed its split ID and temporary status. Escape closed it without a workspace tab or archive record. Option-Shift-click opened a persistent split with a workspace entry. An in-process macOS web event reached a test page and a new-tab link on it opened the expected destination. Neither the preferred browser nor personal tab contents were changed for this check. The tests do not establish how every sending application identifies itself or how cold launch behaves with only private windows.

The isolated click listener has access to regular HTTP and HTTPS documents. The Node tests reject synthetic clicks, subframe messages, unexpected senders, private tabs, credentials, callback parameters and invalid schemes. These checks are not a general guarantee about website scripts or authentication.

## Tracking protection

Chromium’s request matcher ran against a disposable copy of the packaged extension with permission for its loopback test server. Third-party analytics, a tag manager and a pixel script matched by default. The sampled first-party, media, image, document, login SDK, Stripe and YouTube requests did not match. These examples exercise local request matching only. They cannot establish that a whole sign-in, purchase or player works with every rule.

The test checked a stale site command, the active site and a nested frame, isolation from another site, profile-wide disable and re-enable, persistence across a restart and removal of the last exception. The instrumented window also opened GPUI Preferences, clicked Allow for the loopback host, confirmed and clicked Remove exception. After both actions the extension checked the resulting Chromium dynamic rules and reported success to the local server. A Rust test rejects changes for an unexpected action, host, tab or window. Node tests exercise the worker. No incognito or additional persistent host access was granted to the packaged extension.

## Performance regression checks from 0.3.7

- The control launch switches match the 0.3.6 source at commit `6845705`. We checked the 0.3.5, 0.3.4, 0.3.3 and 0.3.2 controls too. All 11 switches appeared in the packaged launcher and the sidebar matched the source. The launcher contained no mock Keychain flag. A Rust test checks the tiering and allocation settings and guards against relaxing page isolation or bypassing GPU checks.
- The ten-site benchmark collects CPU seconds from the first request. Two trace tests check nested timing, renderer and thread boundaries, missing thread durations and exclusion of event payloads. Three counter tests cover launch and dispatch boundaries, processes exiting, repeated snapshots, pre-existing CPU time and a race where a process exits between listing it and reading its CPU. See the [full report](BENCHMARK-0.3.7.md) for trial results, including earlier-style sparse estimates.
- In the 0.3.6 comparison, the loading test used a visible image, a nearby lazy image, two distant lazy resources and a distant eager image. On this Mac, 0.3.5 requested all five at first. Lab 0.3.6 initially requested three. Scrolling brought the fourth and fifth into view. The test checked all decoded image dimensions and the loaded frame title.
- The window fixture checks that GPUI’s controls have a two-drawable Metal layer. The browser’s web compositor and page layers are left alone. The normal GPU and instrumented screenshot runs exercise window changes and controls.
- The media fixture uses three reproducible 720-frame clips generated by FFmpeg 7.1. It measures HTML video element playback quality over paced loopback delivery. The WebGPU check runs a JavaScript physics loop and a compute shader and draws 4,096 moving solids at 1920 × 1080, then waits for the queue. Two row readbacks must differ before timing begins. The one-minute combined test overlays 4K60 H.264 video on the same WebGPU scene. The report includes the standalone and multitasking results and a check on the WebKit frame counters.
- The adapter tests cover a fixed update deadline, timed reads completing out of order, activation and split-view priority, plus prompt updates for changes to a URL, audio, pin or discard state.
- A Rust test covers two windows, repeated renders, closure and returning to the Start Page. The gesture run logged decoding the landscape, releasing it after leaving the Start Page and decoding it again when opening a new tab. A capture confirmed the image was visible again. Only test builds emit these markers.
- The regular GPU run checked the address editor after a toolbar click, the pinned extension button, tab selection in private full screen, hiding the sidebar, pointer placement and drag-and-drop. The gesture run also checked the new-tab page, typing, a synthetic composition, Peek, Split and web-link handling.

## Signed candidate and profiles

A local rehearsal exposed a packaging regression. Chromium created a generated rule index inside the signed extension directory. The unpublished 0.3.8 package was retired. Version 0.3.9 uses a per-profile working copy from embedded resources. Strict signature verification passed on a new extraction before and after running the packaged browser. The [host comparison](mac/verify_host.py) checked the engine copy against the original signed framework, allowing the storage service substitution and signing fields only.

The [update rehearsal](UPDATES.md) installed the signed ZIP over separate temporary copies of 0.3.7 and 0.3.8, verified the backups, rejected a second install of the same version and restored each previous app. These are installer checks. Earlier Lab builds need a manual installation. The [migration fixture](MIGRATION.md) exercised the original WebKit app with disposable profiles. The [web fixture](FEATURES.md) passed 19 checks twice on the extracted package, including registration and use of both virtual authenticator types. The [endurance fixture](ENDURANCE.md) ran separately.

The native window fixture initially missed clicks during transitions between macOS Spaces. Increasing the delay after each transition retained all coordinate and focus assertions. Both the normal GPU and software capture runs passed after the change.

## Other checks

- The Rust workspace passed 58 tests. Two additional release tests require a previous app or a live release and run separately. Formatting, Clippy with warnings denied, the Node adapter tests and Python lint checks passed. The adapter checks include preview promotion, private-tab filtering and window targeting.
- The packaged browser ran an unpacked extension fixture and uBlock Origin Lite. The local test covered a worker, action metadata, tabs, content scripts, scripting, storage and dynamic request rules. It did not test automatic installation from the store.
- A synthetic cookie was visible on reopening the original test profile and absent from a separate Work profile. The fixture uses temporary storage. This was not a real Keychain permission test.
- The app passed strict signature validation before and after a ZIP round trip using the signing services on the build Mac.

## Limits

The window integration depends on the pinned engine and macOS view hierarchy. These checks cover the configurations above. They do not establish behavior for every display, language, extension, login flow, media full-screen mode or engine upgrade. Work profiles still open separately. Peek is a temporary split. The experiment still differs from 0.4.2 in preview presentation, direct launcher routing, site-specific link handling and updates. Extension popups and changing icon badges remain engine-specific. See the [benchmark notes](BENCHMARK-0.3.7.md).

The preview has a local signature and a [separately signed update channel](UPDATES.md). It has no Apple Developer ID or notarization. Avoid sensitive accounts. No real passwords, passkeys or hardware keys were tested in this run. The prior WebKit sign-in results and earlier 0.2.0 performance measurements do not apply to this package.
