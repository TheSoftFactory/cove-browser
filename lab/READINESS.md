# Should Cove Lab replace the WebKit preview?

**Keep 0.3.7 on the experimental branch.** It is a useful build for Apple silicon testing with disposable profiles. The next milestone should be a repeatable, independently updatable Lab preview. Keep the WebKit channel and profile separate while that work is underway.

## What Cra suggests for Cove

[Cra’s engine notes](https://github.com/crabrowser/cra/blob/main/docs/chromium-engine.md) describe linking a small native bridge into Chromium’s own framework, maintaining a patch series and using a native Swift interface. Its current desktop engine has moved beyond CEF. Cove uses Rust and GPUI together with a pinned prebuilt ungoogled Chromium distribution. Cove changes a Keychain service label in the host copy, clips the browser frame and interacts with Chromium’s window controls. Changes to the engine’s view hierarchy can affect this arrangement.

For now, keep GPUI and the current packaging. Start with tests for the browser features that depend on window geometry or the active tab. [Cra documents concrete incidents](https://github.com/crabrowser/cra/blob/main/docs/web-features.md) involving file pickers, print preview, payments and extension popups. Its window layout differs from Cove’s, so those incidents guide the test plan for Cove. If browser upgrades repeatedly break window integration, prototype a small source-level bridge for tab identity, visible bounds and extension actions on a separate branch. Compare upgrade time, memory and behavior before adopting a maintained Chromium fork.

[Cra’s security page](https://crabrowser.app/security) describes monitoring upstream fixes, signing updates and publishing builds through a separate release feed. The immediate priorities for Lab are upgrade detection, update verification and recovery. These can be developed and tested locally while Apple enrollment is deferred. The existing local signature is only for this test Mac.

## Proposed checks before promotion

The status column describes the evidence available for Lab. Partial coverage leaves an explicit test to perform on the packaged application. A successful test of the 0.4.2 WebKit preview says little about Lab’s window integration.

| Area | Current evidence | Next check |
|---|---|---|
| Engine and release | The build pins an upstream version and checks its signature and digest. The Lab bundle has no automatic update feed. | Detect an upstream release, rebuild, run Lab CI, and install a signed upgrade from a previous version. Reject a modified archive, an older version and a package for another channel. Recover from an interrupted install. |
| Profile migration | Test profiles isolate a synthetic cookie. Lab uses a separate data directory. | Back up a populated workspace, preview the migration and verify spaces, folders, pins and saved links after restart. Restore the old version and verify its original profile remains usable. |
| Window placement | The native window fixture covers regular, private and full-screen layouts, tab gestures and pointer coordinates. | Repeat on multiple displays and scaling factors. Check split panes, a narrow window and focus after exiting full screen. |
| File and permission dialogs | No complete packaged-app test. | Open and cancel an upload, print preview and save dialog. Check the owning site and window for permission requests. Deny, grant and revoke using disposable test content and devices. |
| Sign-in and payments | Request matcher examples cover selected login and payment scripts. | Test redirects and popups, provider cancellation, password managers, passkeys and physical keys. Use sandbox checkout. Verify the active origin during each prompt and avoid recording secrets. |
| Extensions | A fixture exercises a pinned action and unpacked extensions. | Verify the popup anchor and active tab across windows, page navigation and full screen. Exercise update, disable, removal and a native messaging integration. |
| Tracking exceptions | Browser matcher and worker tests cover the profile switch, isolation, restart and removal. | Complete sign-in, consent, media playback and checkout with blocking on, then repeat any failures with an exception. Verify removing it restores protection. |
| Media and games | Reproducible paced video and WebGPU workloads exercise the same build. | Test adaptive and protected playback, audio sync, seeking, Picture in Picture, pointer lock, controllers and an extended GPU session. |
| Performance and platforms | The current comparison covers one M1 Mac. | Repeat on additional Macs, include long sessions, measure tab-switch latency and check retained memory after closing tabs. Windows and Linux need native hosts before they can use this path. |

When fixing a regression, add a test that fails on the previous build. Record any checks that require hardware or a person separately from automated results. See the [verification notes](VERIFICATION.md) for the scope of this run.
