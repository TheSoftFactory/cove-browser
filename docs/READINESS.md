# Release checklist for Cove 0.6.0

[Cove 0.6.0](https://github.com/TheSoftFactory/cove-browser/releases/tag/v0.6.0) is a signed preview for Apple silicon, Windows x64 and Linux x64. [Install manually](install.md) to join the new feed. Earlier previews stay on their original feeds.

## 0.6.0 verification

The release uses [commit 78b8e82](https://github.com/TheSoftFactory/cove-browser/commit/78b8e829f685a29e3c700e84e3b161b1c8731ccb). Checks used disposable profiles and test pages.

- [x] Local Apple silicon build and `make test`. The [hosted Mac job](https://github.com/TheSoftFactory/cove-browser/actions/runs/51653505033) could not acquire a runner. The local Rust suite passed 63 tests. A fresh extraction passed strict local signature checks, host verification, migration, profile reopening, simulated authentication and checkout, virtual credentials, tracking exceptions and extension checks.
- [x] Instrumented Mac window tests covered private tabs, two full-screen layouts, the address bar, link gestures and pointer alignment. Earlier tests found a page that could keep the display width after entering fullscreen. Cove now fits the page after late frame changes. Two forced resets, two normal runs, a software compositor run and a gesture run passed with the corrected build. Check other display configurations.
- [x] [Windows and Linux tests](https://github.com/TheSoftFactory/cove-browser/actions/runs/51653505085) passed 64 and 66 Rust tests respectively. The packaged launchers passed regular and private windows, fullscreen, navigation, a popup, a pinned extension and profile reopening. Both CI archives and their contained launchers matched the recorded digests. Windows rebuilds differed at the binary level. The signed package is the exact executable tested in the linked run.
- [x] Distributor engine pins, component lists, dependency audits and publication scans checked. The five known unmaintained dependencies remain. Distributor versions do not establish security parity with other browsers.
- [x] Verified the three Ed25519 manifests and package hashes. Rehearsed Mac installation and rollback on temporary copies and tested desktop staging, handoff and replay rejection. The first update to a newer public version still needs field testing.
- [ ] Test physical passkeys, security keys, real providers and payments, native permission sheets, streaming services, GPU performance and more display configurations. Keep these limits in the preview notes.

## Prior Mac results

The 0.3.9 release candidate ran on one M1 Mac with macOS 27.3. The results below describe that build only. See [verification](VERIFICATION.md), [browser features](FEATURES.md), [media](ENDURANCE.md) and [Windows and Linux coverage](../desktop/README.md).

| Area | Mac 0.3.9 evidence | Still open |
|---|---|---|
| Engine | The distributor release and SHA-256 matched the pin. The build checks the upstream signature and team. The host image comparison allows only the storage service label and code signing changes. A six-hour scheduled review checks for new upstream builds. | Review upstream security fixes and rebuild promptly. Google’s Apple silicon rollout listed other build numbers. A distributor match cannot prove security parity. |
| Delivery | Separate public key, signed manifest, integrity check, downgrade rejection, adjacent backup and atomic exchange. Rehearsed an installation from a previous signed candidate and checked recovery. Reverified a fresh extraction after use. | Developer ID, notarization and first launch on another Mac. Exercise recovery after a crash well beyond launcher startup. |
| Workspace | Five migration tests cover preview, copy, restart, restore, tampered backups, locked or malformed sources and existing destinations. | Review a large real export with its owner. Never automatically transfer cookies, passwords, extension state or pairing keys. |
| Windows | Two regular windows, private tabs, narrow layout, focus, button targeting, drag, full screen with and without the sidebar, Peek, Split and web events. | Repeat with multiple displays, different scaling, input methods and assistive technologies. |
| Files and permissions | Intercepted chooser cancel and selection, PDF output, temporary download, per-origin notification states and reset. | Native chooser, print and save sheet placement, focus and permission prompt ownership. Exercise cameras and microphones on test hardware. |
| Authentication and checkout | Local cross-origin redirect and popup completion and cancellation, consent persistence, synthetic checkout, virtual platform passkey and virtual USB key. | Provider accounts, password managers, real passkeys and security keys, payment provider sandbox and cancellation. |
| Extensions | Pinned GPUI action, active tab in popup across navigation and windows, native messaging, content scripts, worker, disable, update on restart, retained storage, removal and uBlock Origin Lite. | Check native popup placement in full screen, store updates, third-party native hosts and in-place reload. An earlier unpacked extension stayed disabled after a live reload. |
| Tracking | A local third-party request is blocked, allowed for the site and blocked again. Exceptions persist across restarts. Tests cover stale commands, nested frames and isolation. | Repeat on actual providers, video sites and checkout services. Recheck failures with a site exception. |
| Media and games | Generated adaptive stream, seeks, audio timing, Picture in Picture, pointer lock, 180 seconds of WebGPU, a minute of 4K60 and WebGPU together, and tab switching with footprint sampling. | DRM services, speakers and Bluetooth, physical controllers, real games, thermal throttling and all-day use. |

## Dependency review

Review the [dependency workflow](../.github/workflows/dependencies.yml) before publishing. It reports five unmaintained transitive crates and fails on additional warnings. Check [Mac notices](../THIRD-PARTY.txt) and [desktop notices](../desktop/THIRD-PARTY.txt) against the shared lockfile.

## Why the integration needs window tests

[Cra’s engine notes](https://github.com/crabrowser/cra/blob/main/docs/chromium-engine.md) describe linking a small native bridge into Chromium’s own framework, maintaining a patch series and using a native Swift interface. Its current desktop engine has moved beyond CEF. Cove uses Rust and GPUI together with a pinned prebuilt ungoogled Chromium distribution. Cove changes a Keychain service label in the host copy, clips the browser frame and interacts with Chromium’s window controls. Changes to the engine’s view hierarchy can affect this arrangement.

For now, keep GPUI and the current packaging. Start with tests for the browser features that depend on window geometry or the active tab. [Cra documents concrete incidents](https://github.com/crabrowser/cra/blob/main/docs/web-features.md) involving file pickers, print preview, payments and extension popups. Its window layout differs from Cove’s, so those incidents guide the test plan for Cove. If browser upgrades repeatedly break window integration, prototype a small source-level bridge for tab identity, visible bounds and extension actions on a separate branch. Compare upgrade time, memory and behavior before adopting a maintained Chromium fork.

[Cra’s security page](https://crabrowser.app/security) also describes monitoring upstream fixes and publishing signed updates. Cove uses [its own release key and checks](UPDATES.md).
