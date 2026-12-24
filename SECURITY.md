# Security and privacy

Cove is a browser preview. It has not had an independent security audit. Use disposable data and keep your usual browser for sensitive sign-ins and payments.

## Report a vulnerability

[Open a private security report](https://github.com/TheSoftFactory/cove-browser/security/advisories/new). Include the Cove version, operating system, expected behavior and the smallest reproduction using dummy data. Leave passwords, cookies, private URLs, pairing keys and profile files out of the report. Keep security issues out of public bug reports.

## What stays on your computer

Cove requires no account and includes no analytics service. Normal browsing still contacts websites, search providers and extensions. The main profile contacts GitHub for update checks by default. Windows and Linux also download the pinned Chromium package on first use unless a verified copy is available.

- **Profiles and Spaces.** A Space groups links. Use separate profiles to separate website data. The workspace, notes, archive, exports and backups can contain private information in plain text. Protect your operating system account. Clearing the Archive leaves site data in place.
- **Private windows.** The workspace extension has no private browsing access. Private tab controls stay local to their window. Websites and network operators can still see requests. Downloads remain on disk.
- **Tracking protection.** Regular windows block selected third-party scripts. This list does not cover all tracking or private windows. Site exceptions persist locally and include subdomains. Remove them in Preferences once you finish troubleshooting.
- **Extensions and Boosts.** Only install reviewed extensions and grant access to sites you trust. A permitted extension can read or change page data. Removing it cannot recall data already sent.
- **Device sync.** Shared folders hold encrypted snapshots. Anyone with the pairing key can read and publish them. Other folder users can see file sizes and times or delete and replay files. Protect the key separately. Use a new folder and key if access changes.

## Platform and update boundaries

Cove uses pinned ungoogled Chromium builds and a privileged workspace extension. Chromium owns permission prompts, credential storage and web content. Check site information before sharing data. A scheduled engine review checks distributor releases. It cannot guarantee same-day security fixes.

On [Mac](docs/mac.md#storage-and-local-signing), the browser uses a dedicated Keychain item. Only approve expected requests from a build you trust. The preview lacks Apple Developer ID signing and notarization. On [Windows and Linux](desktop/README.md), the launcher verifies the engine tree before use. A native helper checks process ownership before attaching a browser window. Keep the browser sandbox enabled, especially on X11. The Windows preview lacks Authenticode.

[Signed update manifests](docs/UPDATES.md) bind the package, platform and version. The first installation requires trust in the source. Check [the release checklist](docs/READINESS.md) for gaps in hardware, extension and provider testing.
