# Security and data handling

Cove is a browser preview. The browser has not had an independent security audit. Treat builds as development software and keep a current browser available for sensitive activity.

## Chromium and GPUI on Windows and Linux

[Desktop verification and recovery](lab/desktop/README.md) covers the separate Ed25519 channel, manual install, engine pin and sandbox. The launchers verify the entire extracted engine tree on each start. A small C++ helper attaches a browser window to the GPUI window after checking process ownership. The privileged workspace extension uses native messaging. Windows registers the host under the current user. Chromium remains responsible for its own security, site permissions and credential storage. Prefer a dedicated OS account for testing, especially with X11. Keep sensitive profiles in an established browser. Automated checks do not establish isolation from hostile software on the same desktop.

## Chromium and GPUI on Apple silicon

Lab uses a pinned third-party engine and a privileged workspace extension. Review [the browser permissions and Keychain model](lab/README.md#storage-and-local-signing), [the separate signed update channel](lab/UPDATES.md) and [open checks](lab/READINESS.md). Automatic checks contact GitHub. Lab has no Apple notarization. Treat extensions as software with access to the sites you permit. Use disposable profiles for tests. Avoid signing into sensitive services in this preview.

The build pins the engine download, verifies the upstream application and keeps the original framework. The local host image changes one storage service label. The sidebar runs from a profile copy so Chromium can build its rules index without changing the signed app. A scheduled engine review checks for distributor changes and reports version differences with Chrome. It cannot guarantee timely delivery of every upstream security fix.

## WebKit and WebView2 · changes in 0.4.1

The [security review](SECURITY-REVIEW.md) covers the native host, local controls, web content, routing, storage, imports, sync, add-ons, updates and build pipeline. Recognized sign-in callbacks stay in the current Space. Cove filters more nested sign-in links, hides recognized callback URLs in tooltips and blocks their one-click copying. The address editor still exposes the live URL. Filters cannot recognize every secret.

Portable Boosts and page scripts skip common identity sites and login routes, then check document fields at injection time. Native Windows extensions have separate privileges. Device pairing rejects a shared folder containing or inside the local profile. Reconnecting no longer displays the supplied key. Disabling updates discards results from an in-progress check even after a quick reenable.

## What changed in 0.4.0

Native popup windows use the opener’s WebKit configuration, WebView2 environment or related WebKitGTK view. A linked window never routes to a different profile. The engine owns same-origin checks, cookies, window handles and message delivery. Cove does not forward authentication messages or credentials through its controls. A popup has a native origin title, no browser command handler, no downloads and no nested popups. There is a two-second cooldown and a limit of three linked windows. Linked windows stay outside workspace, history and sync records. Sites, platform storage and the opener can still retain information. Treat any unexpected window with caution.

## What changed in 0.3.0

The official Apple silicon build checks for signed preview updates. The verification key is pinned in the application. The updater rechecks the staged file on the next launch, refuses invalid or older packages and keeps an adjacent backup. The first install still requires trusting the distributor. See [update security, limitations and recovery](UPDATES.md).

## Sign-in coverage

Local Mac tests use disposable profiles and synthetic data. Run `python3 tools/auth_smoke.py target/Cove.app/Contents/MacOS/cove` with the test build. The suite checks form submission, a second challenge form, separation of cookies across hostnames, cross-site redirect and callback handling, HttpOnly and SameSite behavior, persisted sessions, independent profiles, logout and absence of the synthetic marker in Cove session files. This does not exercise a real second factor.

On Apple silicon, the 0.4.0 popup suite exercised a direct window, an initially blank window, a named window receiving a form POST and an explicit `noopener` window. It verified cross-origin read blocking, callback cookies, `postMessage` delivery, closing, throttling, privacy and intentional separation. Run `python3 tools/popup_smoke.py target/Cove.app/Contents/MacOS/cove` to repeat it.

One private Google sign-in completed manually in a development build of the linked window. This does not verify third-party “Sign in with Google” integrations. GitHub sign-in remains unresolved. Microsoft and Apple returned their public sign-in page titles only. Real MFA, enterprise SSO, cross-device sign-in and third-party provider coverage remain incomplete. See [Google’s OAuth rules](https://developers.google.com/identity/protocols/oauth2/policies).

### Passkeys and security keys

The browser relies on the engine and operating system to authenticate sites. The native Mac menu checks its actual code-signing entitlement before requesting access through AuthenticationServices. It cannot grant itself access. The release lacks [Apple’s managed browser entitlement](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.web-browser.public-key-credential). A local registration attempt returned `NotAllowedError` before a prompt in the preceding preview. The 0.4.0 Mac build reports no available user-verifying platform authenticator. No physical key was tested. WebAuthn API presence alone does not establish working registration or sign-in.

To test an approved build or a compatible platform, see the [local WebAuthn check](tools/webauthn/README.md). WebKit handles website challenges in a WKWebView as described in [Apple’s browser documentation](https://developer.apple.com/documentation/authenticationservices/passkey-use-in-web-browsers). Cove does not emulate credentials, change the relying party, or send a website’s challenges to another browser. Windows and Linux need native device verification. Track [WebKitGTK support](https://bugs.webkit.org/show_bug.cgi?id=205350) before relying on passkeys there.

## What changed in 0.2.1

- The Cargo package forbids unsafe Rust in all its own targets. The native libraries, operating systems, runtimes and their Rust bindings remain separate trust boundaries. Their internal memory safety has not been established by this check.
- Bundled controls use per-view script nonces and dedicated message keys. Only explicitly permitted page events are handled. A page being closed or moved cannot deliver queued events to a replacement view with the same tab ID.
- Cove defaults to HTTPS for web addresses, rejects public cleartext page navigation and permits loopback HTTP for local development. The macOS bundle uses the hardened runtime and removes the broad transport exception for web content. System webviews control subresources, trust evaluation and certificate behavior.
- Keep site permissions off unless needed. Do not install extensions when testing sensitive flows. The portable loader skips recognized callback URLs and checks for a visible document containing a password input at injection time. This cannot cover every sign-in flow, dynamically added form or third-party native extension.
- Callback filtering covers familiar authorization codes, OAuth tokens, signed query keys and similar parameters. Cove still needs the full URL in memory for navigation. Matching tab links become site roots on disk and in exports or shared libraries. Recognized sign-in URLs are omitted from optional history. Explicit copying and user-written notes may include sensitive data. Unrecognized parameters, path-based secrets, site content, browser-engine storage, the system clipboard and older copies remain possible sources of sensitive data.
- Unix profile directories are restricted to the current user. Windows uses inherited OS access controls. Use an absolute, dedicated directory for a custom profile. Cove checks file types and sizes before reading profile and synchronization data. It does not protect against malicious processes with the same OS access.
- The XML dependency is updated to 0.41.0. See [RustSec 0194](https://rustsec.org/advisories/RUSTSEC-2026-0194.html) and [RustSec 0195](https://rustsec.org/advisories/RUSTSEC-2026-0195.html). The build workflow runs tests and lint checks. The dependency workflow runs weekly and on dependency changes. A clean advisory scan cannot establish that every dependency is safe.

## Trust boundaries

- Remote pages and local UI use separate webviews. Only embedded controls parse browser commands. Website IPC accepts a narrow event list with a per-view token. Do not expose arbitrary shell commands, filesystem access or profile operations to page scripts. A token in a web content process is a defense in depth measure, never a substitute for the native allowlist.
- Cove blocks addresses with embedded credentials. Routing is a convenience feature. A source label is caller-provided and does not authenticate a sender.
- Every webview depends on its platform runtime. Install updates to macOS, WebView2 or WebKitGTK. Permissions that reach Cove's webview permission handler are denied. Some engine features and prompts vary by platform.
- Profile data includes sensitive URLs, titles, notes, rules and site storage. Protect the local operating system account. Switching profiles separates site storage inside a shared workspace. It does not create independent system accounts. The optional local history and the session backup may contain older data.
- A trusted add-on can change or transmit details from matching pages. Install from a directory you control. Changes to Windows extension folders may affect future launches. Removing an extension does not undo previous actions or revoke data it already received. Reload open pages and restart after changes. Avoid CSS from untrusted sources.
- Device sync encrypts files using the RustCrypto XChaCha20-Poly1305 library with a random 32-byte pairing key and fresh random nonce. Protect the key separately. Shared-folder users can observe sizes, times and random device IDs, delete files or replay older versions. Anyone with the key can read and publish libraries. Only add data from trusted peers. There is no central recovery or revocation service. Disconnect devices and create a new folder and key to start over.
- The normal workspace and exports are plain text. Keep independent backups. To uninstall, first export anything you need, select a different default browser if necessary, quit Cove and remove the app. Its data directory, platform website stores, optional OS registration, downloads and encrypted copies need separate cleanup.

## Reporting a problem

[Report a vulnerability privately on GitHub](https://github.com/TheSoftFactory/cove-browser/security/advisories/new). Give the build, platform and minimum reproduction steps with dummy data. Never attach real profiles, cookies, pairing keys or private URLs. Keep sensitive details out of public issues.
