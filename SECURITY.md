# Security and data handling

Cove is a browser preview. The browser has not had an independent security audit. Treat builds as development software and keep a current browser available for sensitive activity.

## What changed in 0.3.0

The official Apple silicon build checks for signed preview updates. The verification key is pinned in the application. The updater rechecks the staged file on the next launch, refuses invalid or older packages and keeps an adjacent backup. The first install still requires trusting the distributor. See [update security, limitations and recovery](UPDATES.md).

## Sign-in coverage

Local Mac tests use disposable profiles and synthetic data. Run `python3 tools/auth_smoke.py target/Cove.app/Contents/MacOS/cove` with the test build. The suite checks form submission, a second challenge form, separation of cookies across hostnames, cross-site redirect and callback handling, HttpOnly and SameSite behavior, persisted sessions, independent profiles, logout and absence of the synthetic marker in Cove session files. This does not exercise a real second factor.

On Apple silicon, the public Google, Microsoft, GitHub and Apple pages returned their sign-in or account titles. One direct Google sign-in succeeded in a separate private-window test on the preceding build. Provider pages can change. Treat authenticated Microsoft, GitHub and Apple flows, passkeys, security keys, federated sign-in buttons and enterprise SSO as unverified. An opened popup can become a separate tab, so a site that requires a live opener relationship may fail. See [Google's embedded user-agent policy](https://developers.google.com/identity/protocols/oauth2/policies). Test with disposable accounts and keep another current browser available.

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

Use a private security advisory on the hosting repository when enabled or contact the distributor privately. Give the build, platform and minimum reproduction steps with dummy data. Never attach real profiles, cookies, pairing keys or private URLs. Until a maintainer designates a reporting channel, avoid posting sensitive details in public issues.
