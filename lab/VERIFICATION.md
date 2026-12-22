# Cove Lab 0.3.1 checks

Apple silicon Mac, macOS 27.3, pinned Chromium 159.0.8154.112. Local checks used disposable profiles, a loopback HTTP server, a sample extension and test-only links. The WebKit 0.4.2 profile and updater are separate.

## Browser windows

The host measures the document and clips the browser surface to its visible bounds. A 45-point GPUI toolbar contains the address, site information button and extension controls. The routine that previously restored Chromium’s tab strip for private, full-screen and hidden-sidebar windows has been removed. The full-screen tests also check the visibility of the separate macOS titlebar accessories.

| Window tested | Visible sidebar | Page viewport, points | Pointer check from page origin |
|---|---:|---:|---|
| Regular, 1100 × 750 | 250 | 843 × 663 | (140, 130) and (140, 655) |
| Private, full screen | 250 | 1663 × 1028 | (150, 1005) |
| Regular, full screen | 0 | 1913 × 1028 | (150, 1005) |

macOS can still reveal its own titlebar over the GPUI bar. This appeared in one full-screen capture after a tab change. The exit prompt is also preserved.

The loopback page reported its own inner dimensions and click coordinates. Checks covered two regular windows, a private window, entering and leaving full screen, sidebar visibility, the editor after a toolbar click, the command bar, pinning, closing, archiving, moving a live tab and dropping a tab onto Reading List.

The private window opened a page with ⌘L and a second tab with ⌘T. Clicking the first row in full screen switched back to it. Neither private URL nor the synthetic callback marker appeared in the workspace file. The bundled extension has no incognito access. Private data in a window is still available to the browser engine and the websites visited.

## GPUI and extensions

The test pressed a pinned button in GPUI. The unpacked extension received the action and called the local test server. The extension list and the Easel editor were exercised in a separate instrumented window. Saving a board preserved one current-tab card and one freehand stroke. The pinned shortcuts use initials. Chromium still presents extension-owned popups, site permissions and the list used to manage pins.

The tests use an instrumented copy of the host. Screenshot mode uses the software page compositor and GPUI Metal. The normal run uses GPU acceleration. No screenshot code or synthetic input driver ships in the app.

## Other checks

- The Rust workspace passed 46 tests. Formatting, Clippy with warnings denied, the Node adapter tests and Python lint checks passed. The adapter checks include preview promotion, private-tab filtering and window targeting.
- The packaged browser ran an unpacked extension fixture and uBlock Origin Lite. The local test covered a worker, action metadata, tabs, content scripts, scripting, storage and dynamic request rules. It did not test automatic installation from the store.
- A synthetic cookie was visible on reopening the original test profile and absent from a separate Work profile. The fixture uses temporary storage. This was not a real Keychain permission test.
- The app passed strict signature validation before and after a ZIP round trip using the signing services on the build Mac.

## Limits

The window integration depends on the pinned engine and macOS view hierarchy. These checks cover the configurations above. They do not establish behavior for every display, language, extension, login flow, media full-screen mode or engine upgrade. Work profiles still open separately. Peek is a temporary split. The experiment does not replicate every 0.4.2 link gesture, OS default-browser registration or update behavior.

This build has a local signature. It has no Apple Developer ID, notarization or automatic security updates. Avoid sensitive accounts. No real passwords, passkeys or hardware keys were tested in this run. The prior WebKit sign-in results and earlier 0.2.0 performance measurements do not apply to this package.
