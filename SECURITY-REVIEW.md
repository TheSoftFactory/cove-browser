# Cove 0.4.1 security review

**Decision for daily use** — Keep this release in preview. Test with disposable accounts. Use an established, current browser for personal mail, payments, password management and account recovery. The top outstanding risks are first-install trust, dependence on platform webviews, incomplete account protection and limited testing on real devices.

This is a first-party source and configuration review of changes since 0.4.0 and the surrounding browser, with regression testing on Apple silicon. It provides no independent certification. It did not assess engine internals, operating system sandbox implementations, third-party services, cryptographic primitives or the security of any real account. No real passwords or user profiles were used in these checks.

## What must stay separate

- A website can display untrusted content, set titles, request navigation, open windows and trigger downloads. Only Cove’s own bundled controls may change settings or issue privileged browser commands.
- A sign-in can legitimately return sensitive data to a live tab. That data should stay out of unrelated profiles, history, exports, device libraries, and automatic clipboard actions.
- A file selected for import or obtained from a shared folder may contain unexpected data. It must never install executable code. A person with a pairing key can publish a library.
- An update source can be offline or return incomplete or incorrect files. Installation requires a newer version and verification using the public key already in the installed application.

Priority reflects the impact on browser users and the conditions needed for exposure. These are defensive review findings. No compromise was observed in the test runs.

## Findings addressed

| Priority | Observation in the previous build | Change and evidence in 0.4.1 |
| --- | --- | --- |
| High | A routing rule or the external-link preference could send a recognized callback through a different Space and profile. | Route recognized callbacks to the current Space first. The routing regression covers a matching rule, fragment tokens and the external preference. The linked popup tests cover the engine’s separate opener path. |
| High | Nested redirects, less common credential parameters, imported links and older peer libraries could escape the original URL filter. | Bound percent decoding, expand credential markers and apply checks on import, peer receipt, inbox handling, saving, restore, search fallback and sharing. Tests cover legacy snapshots, backups, history and export. |
| Medium | One-click URL copying and hover text could expose callback parameters while a page was live. | Hide the URL in tab and address tooltips, skip single-click copy and add the site root when pinning a sensitive tab to an Easel. The address editor still lets a person inspect the actual URL. |
| Medium | A password field alone could miss an identity provider’s username, one-time-code or passkey page. | Skip portable page scripts and Boosts on common sign-in paths and identity hosts. Recheck the exact URL and sensitive input selectors in the document at injection time. Reject public HTTP match patterns. Tests cover common identity URLs and a normal content page. |
| Medium | A pairing key could remain visible after reconnect. A shared folder could overlap the local profile. Sync also kept a second serialized plaintext library between polls. | Hide the pairing key on blur or after 30 seconds, require deliberate reveal on reconnect, reject overlapping canonical paths and retain a change fingerprint. Clear selected temporary byte buffers on drop. Profile overlap and native reconnect checks passed. |
| Medium | A disabled update could finish after checks were reenabled. Some startup and cleanup paths followed a linked staging directory. | Discard canceled results even after checks resume, reject linked staging directories and check browser data directories before handing them to the engine. Tests cover linked directories, canceled checks, invalid packages, stale metadata and failed replacement. |
| Lower | Imported labels could render as HTML in Markdown exports. The scheduled dependency check omitted test packages. | Escape markup in titles and headings, test exports and include the local WebAuthn test package in dependency auditing. |

## Controls and remaining exposure

**Host commands and web content.** Reviewed the shell, preview bar, popup pool and page bridge in [main](src/main.rs), [preview](src/preview.rs), [popups](src/popups.rs), [security](src/security.rs) and [page events](ui/page.js). The shell uses a separate webview with a restrictive content policy, per-document script nonce and a separate command token. Web pages receive a restricted event channel. Native code checks view identity, message class and tab visibility. Popups have no browser command parser. A token in a web process alone cannot establish a user’s intent. Keep the native event list narrow. See [Microsoft’s webview security guidance](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/security).

**Origins, downloads and permissions.** Web addresses reject embedded credentials. Typed public HTTP is upgraded and ordinary public cleartext navigations are denied. HTTP on loopback is allowed for local apps. Popup titles show a serialized origin. Check that origin before sign-in. Titles and labels inside pages are untrusted. Site requests reaching the permission handler are denied. A normal page download requires selecting a destination. Linked popup downloads and nested popups are disabled. These controls do not scan downloaded files or supply dedicated phishing protection. Certificate validation, subresources, sandboxing and some prompts depend on the installed engine.

**Sign-in and local privacy.** Separate site stores, an ephemeral private window and optional history reduce sharing. They cannot make the whole OS session private. Case and encoding checks are heuristic. Unknown fields, path secrets, notes, manual copies, previously exported files, crash reports, engine caches and OS backups may retain sensitive content. The local session, history and add-on files are plaintext. Unix directories have restricted access, and Windows relies on inherited access controls. A process running as the same user remains trusted. Directory checks do not address every race or platform-specific filesystem alias.

**Extensions and sync.** Only install trusted extensions. Portable scripts can access matching pages. Dynamic forms may appear later, and scripts can outlive navigation within a single-page application. Native WebView2 extensions have separate privileges. Keep add-ons and custom CSS off for account testing. Sync uses authenticated encryption through a maintained library. Names, links, notes and boards may be sensitive even after link filtering. Folder observers see sizes and timing, can delete files or can replay older versions. Protect the key separately. Disconnecting leaves shared copies behind. A compromised key requires a new key and folder.

**Distribution and dependencies.** The updater verifies a signed manifest, version, platform, file size, age and digest before staging and rechecks before replacement. The key protects subsequent updates after a trusted install. The publisher account, build computer and signing key are still trusted. An interruption between renames may need manual recovery. See [update and recovery instructions](UPDATES.md). The Mac app is ad hoc signed with hardened runtime. It lacks Developer ID and [Apple notarization](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution). The build workflows use read-only repository permissions, pinned action commits and checkout without persisted credentials. Keep private signing material outside the repository and ordinary build jobs. See [GitHub’s secure use guidance](https://docs.github.com/en/actions/reference/security/secure-use).

**Repository safeguards.** GitHub private vulnerability reporting, secret scanning and push protection are enabled. An active ruleset blocks force pushes and deletion on the main branch. It allows ordinary pushes. Protect maintainer accounts and review every release commit. [Report a vulnerability privately](https://github.com/TheSoftFactory/cove-browser/security/advisories/new).

## Verification record

| Check | Result |
| --- | --- |
| Rust package | 43 tests passed on Apple silicon, including storage, controller separation, routing, sync and updates. Own targets forbid unsafe Rust. No unsafe blocks found in project Rust source. This does not extend to native glue, transitive dependencies or engines. |
| Platform builds | Release compilation and all-target Clippy with warnings denied passed for Apple silicon, Windows x64 GNU and Linux x64 GNU. Windows and Linux were cross-compiled. Their packaging, native permissions, sign-ins and device support need real machines. |
| Advisory checks | RustSec database with 1,673 advisories checked 329 locked dependency entries. No findings under the warnings-denied policy. npm reported zero known vulnerabilities for the separate WebAuthn test package. Scans reflect the database at review time. |
| macOS | Three provisioning fixture tests passed. The packaged app passed strict code-signature verification. The native menu reported the absent credential entitlement. |
| Authentication | Ten synthetic checks and four popup scenarios passed on the packaged application. These exercised form submission, a second form, cookie isolation, session persistence, logout, callbacks, opener behavior, messaging and privacy. |
| Bundled controls | Four Node tests passed for clipboard writes, credential visibility, the hidden clock and canvas redraws. Repeat with `node --test tools/controls.test.mjs`. |
| Native interface | A separate instrumented test build passed 35 checks on first launch and three on restart. The test marker was absent from saved profile JSON. These include profile switching, history, key visibility, split view, private windows and restart. |

For commands and limitations, see [sign-in coverage](SECURITY.md#sign-in-coverage), the [update tests](src/updates.rs) and [performance methodology](PERFORMANCE.md). Advisory checks can be repeated with `cargo audit --deny warnings` and `npm audit --prefix tools/webauthn --ignore-scripts`.

## Before recommending everyday use

1. Establish verified first-install distribution, a tested key recovery process and a response plan for private reports. Repeat upgrade, rollback and interruption tests on native systems.
2. Verify Windows and Linux store isolation, private windows, permission prompts and downloads. Check real identity providers with authorized disposable accounts and working MFA devices.
3. Require the appropriate [Apple browser credential entitlement](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.web-browser.public-key-credential) before claiming general Mac passkey or security key support. No physical key was tested.
4. Commission independent review of native boundaries and the release process. Retest major engine updates and maintain advisory monitoring.
