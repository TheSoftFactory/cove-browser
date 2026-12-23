# Release readiness · Cove Lab 0.3.9

**Use Chromium and GPUI for new development on main.** The Apple silicon build has an independent preview channel. It is suitable for testing with disposable data. Keep WebKit 0.4.2 available and leave existing users on their channel. Lab still needs real device and service tests before a daily-use recommendation.

## Automated evidence and remaining work

The release candidate ran on one M1 Mac with macOS 27.3. Checks use synthetic data. Some require a temporary instrumented executable or extension. See [verification details](VERIFICATION.md), [web features](FEATURES.md) and [media workloads](ENDURANCE.md).

| Area | Verified for this preview | Still open |
|---|---|---|
| Engine | The distributor release and SHA-256 matched the pin. The build checks the upstream signature and team. The host image comparison allows only the storage service label and code signing changes. A six-hour scheduled review checks for new upstream builds. | Review upstream security fixes and rebuild promptly. Google’s Apple silicon rollout listed other build numbers. A distributor match cannot prove security parity. |
| Delivery | Separate public key, signed manifest, integrity check, downgrade rejection, adjacent backup and atomic exchange. Rehearsed an installation from a previous signed candidate and checked recovery. Reverified a fresh extraction after use. | Developer ID, notarization and first launch on another Mac. Exercise recovery after a crash well beyond launcher startup. |
| Workspace | Five [migration tests](MIGRATION.md) cover preview, copy, restart, restore, tampered backups, locked or malformed sources and existing destinations. The original 0.4.2 binary reopened both disposable profiles. | Review a large real export with its owner. Never automatically transfer cookies, passwords, extension state or pairing keys. |
| Windows | Two regular windows, private tabs, narrow layout, focus, button targeting, drag, full screen with and without the sidebar, Peek, Split and web events. | Repeat with multiple displays, different scaling, input methods and assistive technologies. |
| Files and permissions | Intercepted chooser cancel and selection, PDF output, temporary download, per-origin notification states and reset. | Native chooser, print and save sheet placement, focus and permission prompt ownership. Exercise cameras and microphones on test hardware. |
| Authentication and checkout | Local cross-origin redirect and popup completion and cancellation, consent persistence, synthetic checkout, virtual platform passkey and virtual USB key. | Provider accounts, password managers, real passkeys and security keys, payment provider sandbox and cancellation. Prior WebKit results do not cover this engine. |
| Extensions | Pinned GPUI action, active tab in popup across navigation and windows, native messaging, content scripts, worker, disable, update on restart, retained storage, removal and uBlock Origin Lite. | Check native popup placement in full screen, store updates, third-party native hosts and in-place reload. An earlier unpacked extension stayed disabled after a live reload. |
| Tracking | A local third-party request is blocked, allowed for the site and blocked again. Exceptions persist across restarts. Tests cover stale commands, nested frames and isolation. | Repeat on actual providers, video sites and checkout services. Recheck failures with a site exception. |
| Media and games | Generated adaptive stream, seeks, audio timing, Picture in Picture, pointer lock, 180 seconds of WebGPU, a minute of 4K60 and WebGPU together, and tab switching with footprint sampling. | DRM services, speakers and Bluetooth, physical controllers, real games, thermal throttling and all-day use. |
| Platforms | Apple silicon development build. The original WebKit and WebView2 entry points remain available. | See the separate [Windows and Linux preview](desktop/README.md) for desktop coverage and limitations. |

## Dependency review

The locked dependency audit reported no known vulnerability advisories. Two unmaintained packages remain in the lockfile. GPUI uses [ttf-parser 0.25.1](https://rustsec.org/advisories/RUSTSEC-2026-0192.html). The optional codec dependency graph includes [paste 1.0.15](https://rustsec.org/advisories/RUSTSEC-2024-0436.html). CI reports both and fails on additional warnings. Revisit them on GPUI or codec updates. See the [component list and notices](THIRD-PARTY.txt).

## Why the integration needs window tests

[Cra’s engine notes](https://github.com/crabrowser/cra/blob/main/docs/chromium-engine.md) describe linking a small native bridge into Chromium’s own framework, maintaining a patch series and using a native Swift interface. Its current desktop engine has moved beyond CEF. Cove uses Rust and GPUI together with a pinned prebuilt ungoogled Chromium distribution. Cove changes a Keychain service label in the host copy, clips the browser frame and interacts with Chromium’s window controls. Changes to the engine’s view hierarchy can affect this arrangement.

For now, keep GPUI and the current packaging. Start with tests for the browser features that depend on window geometry or the active tab. [Cra documents concrete incidents](https://github.com/crabrowser/cra/blob/main/docs/web-features.md) involving file pickers, print preview, payments and extension popups. Its window layout differs from Cove’s, so those incidents guide the test plan for Cove. If browser upgrades repeatedly break window integration, prototype a small source-level bridge for tab identity, visible bounds and extension actions on a separate branch. Compare upgrade time, memory and behavior before adopting a maintained Chromium fork.

[Cra’s security page](https://crabrowser.app/security) also describes monitoring upstream fixes and publishing signed updates. Cove Lab uses [its own release key and checks](UPDATES.md).
