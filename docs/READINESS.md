# Release checklist for Cove 0.6.0

**In development.** The first 0.6 install is manual. Ship one version for Apple silicon, Windows x64 and Linux x64. The [public downloads](install.md) are earlier previews.

- [ ] Run `make test` and the packaged checks for all three platforms at the same commit. Verify regular, private and full-screen windows.
- [ ] Check a fresh profile and an existing Chromium profile. Back up test data and check the new update directory.
- [ ] Review dependency advisories, engine pins, notices and artifact scans.
- [ ] Test permission prompts, real sign-ins, extensions and graphics on physical devices. Document any gaps in the release notes.
- [ ] Verify the exact [signed artifacts](UPDATES.md), all three manifests and recovery behavior before publishing. Check the public feed afterward.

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
