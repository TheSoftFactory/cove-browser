# Cove Lab 0.3.5 checks

Apple silicon Mac, macOS 27.3, pinned Chromium 159.0.8154.112. Local checks used disposable profiles, a loopback HTTP server, a sample extension and test-only links. The WebKit 0.4.2 profile and updater are separate.

## Browser windows

The host measures the document and clips the browser surface to its visible bounds. A 45-point GPUI toolbar contains the address, site information button and extension controls. The regular-window fast path leaves private windows on local browser-frame reads. The full-screen tests also check the visibility of the separate macOS titlebar accessories.

| Window tested | Visible sidebar | Page viewport, points | Pointer check from page origin |
|---|---:|---:|---|
| Regular, 1100 × 750 | 250 | 843 × 663 | (140, 130) and (140, 655) |
| Private, full screen | 250 | 1663 × 1028 | (150, 1005) |
| Regular, full screen | 0 | 1913 × 1028 | (150, 1005) |

macOS can still reveal its own titlebar over the GPUI bar. This appeared in a previous full-screen capture after a tab change. The exit prompt is also preserved.

The loopback page reported its own inner dimensions and click coordinates. Checks covered two regular windows, a private window, entering and leaving full screen, sidebar visibility, the editor after a toolbar click, the command bar, pinning, closing, archiving, moving a live tab and dropping a tab onto Reading List.

The private window opened a page with ⌘L and a second tab with ⌘T. Clicking the first row in full screen switched back to it. Neither private URL nor the synthetic callback marker appeared in the workspace file. The bundled extension has no incognito access. Private data in a window is still available to the browser engine and the websites visited.

## GPUI and extensions

The test pressed a pinned button in GPUI. The unpacked extension received the action and called the local test server. The new gesture capture showed the test shortcut’s PNG artwork. In 0.3.2 a separate test with uBlock Origin Lite also verified its red shield. The 0.3.5 uBlock Origin Lite test checked request blocking. The extension icon loader checks file size, path components, PNG size and ambiguous names. A unique title match is required. No icon images are fetched over the network. Chromium still presents extension-owned popups, site permissions and the list used to manage pins.

The tests use an instrumented copy of the host. Screenshot mode uses the software page compositor and GPUI Metal. The normal run uses GPU acceleration. No screenshot code or synthetic input driver ships in the app.

## Link and input checks

The instrumented window typed part of a loopback address through AppKit, displayed underlined Japanese marked text, committed a family emoji, deleted it with one Backspace and reached the intended URL. The test supplies marked text directly. It does not exercise a real keyboard layout, candidate menu or every input method. Rust tests also cover Shift selection, word movement, double-click, undo, redo, combined accents, flags and deletion.

Shift-click opened a temporary split. The worker confirmed its split ID and temporary status. Escape closed it without a workspace tab or archive record. Option-Shift-click opened a persistent split with a workspace entry. An in-process macOS web event reached a test page and a new-tab link on it opened the expected destination. Neither the preferred browser nor personal tab contents were changed for this check. The tests do not establish how every sending application identifies itself or how cold launch behaves with only private windows.

The isolated click listener has access to regular HTTP and HTTPS documents. The Node tests reject synthetic clicks, subframe messages, unexpected senders, private tabs, credentials, callback parameters and invalid schemes. These checks are not a general guarantee about website scripts or authentication.

## Performance regression checks

- All ten launch switches matched the 0.3.4 control source. We also checked the options of 0.3.3 and 0.3.2. The packaged 0.3.5 launcher contains the intended flags. Its workspace files match the checkout. The mock Keychain, garbage collection logging and timer budget trials are absent from the launcher.
- The standard ten-page test ran twice per Lab version, once in each order. A separate run for each Lab version created nine tabs directly in the background and kept the tenth site in front. Near the end, the worker verified all ten tab IDs, active states and discard flags. The temporary worker has access to the local test server for that check.
- On the hidden local page with noisy titles, 0.3.4 read all windows 31 times and 0.3.5 did so 13 times. The latest title was present 400 ms after activation in both. Both pages kept the draft without a reload, freeze or discard. The timer fired 16 and 16 times respectively during seconds 20–36. The 0.3.5 page ran 16 callbacks in the first 1.5 seconds back in front.
- The separate local page hidden before first paint recorded 8 callbacks at seconds 4–12 and one at seconds 20–36. The page loaded once and retained its unsaved edit. This does not cover video calls, background audio, notifications, expired logins or all types of timers.
- The adapter tests cover a fixed update deadline, timed reads completing out of order, activation and split-view priority, plus prompt updates for changes to a URL, audio, pin or discard state.
- A Rust test covers two windows, repeated renders, closure and returning to the Start Page. The gesture run logged decoding the landscape, releasing it after leaving the Start Page and decoding it again when opening a new tab. A capture confirmed the image was visible again. Only test builds emit these markers.
- Separate traced runs paired one-second process counters with V8 collection events. The benchmark trials used the normal engine flags and no trace logging.
- The regular GPU run checked the address editor after a toolbar click, the pinned extension button, tab selection in private full screen, hiding the sidebar, pointer placement and drag-and-drop. The gesture run also checked the new-tab page, typing, a synthetic composition, Peek, Split and web-link handling.

## Other checks

- The Rust workspace passed 52 tests. Formatting, Clippy with warnings denied, the Node adapter tests and Python lint checks passed. The adapter checks include preview promotion, private-tab filtering and window targeting.
- The packaged browser ran an unpacked extension fixture and uBlock Origin Lite. The local test covered a worker, action metadata, tabs, content scripts, scripting, storage and dynamic request rules. It did not test automatic installation from the store.
- A synthetic cookie was visible on reopening the original test profile and absent from a separate Work profile. The fixture uses temporary storage. This was not a real Keychain permission test.
- The app passed strict signature validation before and after a ZIP round trip using the signing services on the build Mac.

## Limits

The window integration depends on the pinned engine and macOS view hierarchy. These checks cover the configurations above. They do not establish behavior for every display, language, extension, login flow, media full-screen mode or engine upgrade. Work profiles still open separately. Peek is a temporary split. The experiment still differs from 0.4.2 in preview presentation, direct launcher routing, site-specific link handling and updates. Extension popups and changing icon badges remain engine-specific. See the [benchmark notes](BENCHMARK-0.3.5.md).

This build has a local signature. It has no Apple Developer ID, notarization or automatic security updates. Avoid sensitive accounts. No real passwords, passkeys or hardware keys were tested in this run. The prior WebKit sign-in results and earlier 0.2.0 performance measurements do not apply to this package.
