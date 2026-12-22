# Cove Lab 0.3.0 checks

Apple silicon Mac, macOS 27.3. All browser runs used disposable profiles. The window fixture and extension tests use loopback content.

| Check | Observed result |
|---|---|
| Rust | 44 tests passed across the workspace. Formatting and Clippy checks passed. |
| Shell | 250-point sidebar and a 40-point horizontal tab strip excluded above Chromium’s 46-point toolbar. A click at window position (390, 175) from the top left reached page position (140, 121). |
| Windows | Two ordinary windows and one private window had attached GPUI views. The private window reported zero workspace tabs. Resize, command bar entry, navigation, pin, close, archive, movement to another window, and dragging a tab into Reading List passed. |
| Rendering | The normal GPU run passed the pointer and drag checks. The screenshot run used a software Chromium compositor for the page and GPUI Metal for the interface. |
| Website data | A synthetic loopback cookie written in an earlier locally signed build was available in the new build. A separate profile did not receive the cookie. The new build needed a Keychain approval on this Mac. The subsequent launch loaded the test page in 1.05 seconds. This is a single observation. |
| Extensions | The test worker, content script, action metadata, storage, scripting, tabs, dynamic request rules and uBlock Origin Lite test passed. The test did not install arbitrary store extensions. |
| Distribution | The app passed strict signature verification before and after a ZIP round trip. The code signing identity is local. The build is unnotarized and does not receive preview updates. |

The screenshots show a fresh Start Page, Air Traffic Control without saved rules, the command bar, and a regular page. The fixture uses an instrumented copy of the window host. No test input driver or screenshot capture code ships in the app.

These checks do not establish compatibility with every sign-in flow, extension, window layout or macOS update. The earlier WebKit authentication results and 0.2.0 performance measurements should not be attributed to this build.
