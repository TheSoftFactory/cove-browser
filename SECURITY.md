# Security and data handling

Cove is a browser preview. No independent audit or signed update service is in place. Treat builds as development software and keep a current browser available for sensitive activity.

## Trust boundaries

- Remote pages and local UI use separate webviews. Only embedded controls parse browser commands. Website IPC accepts a narrow event list with a per-view token. Do not expose arbitrary shell commands, filesystem access or profile operations to page scripts. A token in a web content process is a defense in depth measure, never a substitute for the native allowlist.
- Navigation accepts HTTP and HTTPS addresses without embedded credentials. Routing is a convenience feature. A source label is caller-provided and does not authenticate a sender.
- Every webview depends on its platform runtime. Install updates to macOS, WebView2 or WebKitGTK. Permissions that reach Cove's webview permission handler are denied. Some engine features and prompts vary by platform.
- Profile data includes sensitive URLs, titles, notes, rules and site storage. Protect the local operating system account. Switching profiles separates site storage inside a shared workspace. It does not create independent system accounts. The optional local history and the session backup may contain older data.
- A trusted add-on can change or transmit details from matching pages. Install from a directory you control. Changes to Windows extension folders may affect future launches. Removing an extension does not undo previous actions or revoke data it already received. Reload open pages and restart after changes. Avoid CSS from untrusted sources.
- Device sync encrypts files using the RustCrypto XChaCha20-Poly1305 library with a random 32-byte pairing key and fresh random nonce. Protect the key separately. Shared-folder users can observe sizes, times and random device IDs, delete files or replay older versions. Anyone with the key can read and publish libraries. Only add data from trusted peers. There is no central recovery or revocation service. Disconnect devices and create a new folder and key to start over.
- The normal workspace and exports are plain text. Keep independent backups. To uninstall, first export anything you need, select a different default browser if necessary, quit Cove and remove the app. Its data directory, platform website stores, optional OS registration, downloads and encrypted copies need separate cleanup.

## Reporting a problem

Use a private security advisory on the hosting repository when enabled or contact the distributor privately. Give the build, platform and minimum reproduction steps with dummy data. Never attach real profiles, cookies, pairing keys or private URLs. Until a maintainer designates a reporting channel, avoid posting sensitive details in public issues.
