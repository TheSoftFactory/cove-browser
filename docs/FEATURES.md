# Browser feature checks

Run from the repository root on a Mac with Python 3 and Node.js. Keep the test windows in the foreground. Run separately from timing trials and other window tests.

```sh
python3 -B tests/features.py "/absolute/path/to/Cove.app"
```

The fixture launches the bundled Chromium executable and the packaged native messaging host. It reuses the same disposable profile for two launches, with a mock Keychain and a separate temporary workspace. A private DevTools pipe connects the test to its child process. The only test server listens on IPv4 loopback. The two origins use `127.0.0.1` and `localhost` on the same ephemeral port.

The fixture copies the sidebar into the temporary directory. It adds the management permission for the unpacked samples and adds `localhost` to the third-party script rule there. The original worker code, app, personal profiles and live extension settings stay untouched. The [matcher test](../tests/benchmark/tracking.py) covers the shipping domain list.

## What a passing run establishes

The 0.3.7 bundle passed the original 17 checks. The 0.3.9 fixture passed all 19 checks in two consecutive runs on the extracted package, including registration and use of two temporary credentials on localhost. It waits for a rendered control before dispatching input and checks the consent choice before navigating and again after navigation. The final fixture requests a clean browser shutdown before reopening the profile. An earlier version that terminated the browser directly timed out once during the restart test.

| Area | Observable result |
|---|---|
| Workspace | The worker connects to the native host. The local store appears in the saved workspace. A synthetic callback marker appears in the tab snapshot and is absent from the session file checked during the return. |
| Tracking | The local third-party script reaches the server and runs once under an exception. It stays blocked before the exception and after removal. The rest of the web checks run with blocking enabled. |
| Consent | Both accept and decline persist across navigations in local storage. |
| Sign-in | A redirect crosses origins and returns. A separate popup checks the opener, responds on cancellation or completion and closes. Only completion changes the local sign-in count. |
| WebAuthn | Chromium’s [virtual authenticators](https://developer.chrome.com/docs/devtools/webauthn) exercise a discoverable platform passkey with user verification and a cross-platform USB key with an explicit credential ID. The fixture checks the returned ID, type, origin, presence of a signature and the passkey user handle. No physical key, password manager, system prompt or provider is involved. |
| Checkout | A local test merchant accepts a simulated order after sign-in. Cancellation leaves the count at zero, completion records one order and the originating page remains open. No payment provider, account, card or transaction is involved. |
| Permissions | The browser reports prompt, denied, granted and reset for notifications. The other origin stays at prompt. The test sets these states through the browser protocol. |
| Files | A file input receives a cancellation, then reads a temporary file through an intercepted chooser. A PDF is rendered in memory and a download saves the expected text to temporary storage. |
| Extensions | An action popup reports the active tab ID, window ID and URL before and after navigation and in a second window. Disabling a sample stops its content script. An unpacked sample retains its ID and storage after a version change and relaunch. Its new content script and popup run. Self-removal stops injection on the next navigation. |

In a separate 0.3.7 trial, calling `chrome.runtime.reload()` after editing a command-line sample left that extension disabled at the old version. The automated update check changes files **between launches**. Live reload and signed store updates need separate verification.

## Checks that still need a person or a provider

Use disposable data and provider test modes. Record only the build, hardware, flow and pass or failure. Omit credentials, callback URLs, payment details and captures of prompts.

- Open and cancel native upload, print preview and save sheets. Complete each with a harmless sample file. Verify the owning window and return of keyboard focus in normal and full-screen layouts.
- Request a permission in one window with a second origin visible. Check the origin on the prompt, deny, grant, revoke in site settings and retry. Use test devices for camera and microphone checks.
- Use test accounts for a provider redirect and a popup. Cancel and complete each flow, including a password manager, passkey and physical key where supported. Check the displayed origin at every prompt.
- Run an actual provider sandbox checkout with approval, rejection and cancellation. Check the merchant's final order count in each case.
- Click a pinned popup in GPUI. Verify the anchor, focus, dismissal and active tab after moving between windows and entering or leaving full screen. Test an installed extension's update, disable, re-enable and removal through Chromium.
- Keep blocking on for consent, authentication, playback and checkout. For a failure, repeat with a site exception, remove the exception and verify blocking returns.
