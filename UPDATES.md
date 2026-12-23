# WebKit preview updates

For the default Chromium and GPUI preview, see [Cove Lab updates](lab/UPDATES.md). These two channels have separate release tags, verification keys and installation paths.

## Using the Apple silicon build

Cove 0.3.0 and newer support automatic updates. Earlier builds require a manual install. Keep the official application named `Cove.app` in a writable folder and use the standard workspace. In **Settings**, automatic preview updates are on by default. The browser checks public GitHub Releases on launch when due and about once a day while running. Use **Check now** for an immediate check. GitHub receives the network address and app version. The update client sends no browsing history, site cookies or account credentials.

Cove stages a verified download in the profile's `updates` folder. Quit and reopen to apply it. An adjacent `Cove-<old version>.previous.app` preserves the old build. Keep a separate backup of your workspace. Turn off **Automatic preview updates** to cancel pending downloads and remove staged files. A disabled switch indicates an unsupported build, a custom profile, a renamed bundle or a translocated application. A read-only installation cannot update itself.

If an install fails, review the update status in Settings. If the new app cannot launch, quit it, move it aside and restore the previous bundle to its original name. Check for an existing backup before retrying. The installer will not overwrite one. The two renames are separate operations. Loss of power between them can require manual recovery.

## What is checked

- The browser reads up to 30 public releases, including previews. It looks for newer numeric `vX.Y.Z` tags with both expected files. It constructs the download addresses using a fixed repository, platform and filename. Network requests use the system curl client over HTTPS with time, size and redirect limits.
- A pinned Ed25519 public key verifies the exact signed manifest bytes before Cove accepts a package. The manifest binds the project, format, target, filename, version, issue time, byte count and SHA-256 digest. The timestamp can be at most one hour ahead or 180 days old. Packages are limited to 64 MiB.
- The app verifies the signature, version, length and digest again on launch. A newer version is required. On Mac it also checks the extracted bundle identity, version, executable, update marker and code signature. A Developer ID build must retain its signing team. Team-signed replacements must pass Gatekeeper assessment.
- The public 0.4.2 Mac build has an ad hoc signature and hardened runtime. Apple has not notarized it. The independent release signature protects updates after an authentic first installation. Confirm the initial package through a trusted channel. A compromised signing key or initial installer can break that trust. An outage or a compromised distribution host can delay updates. Cove does not update WebKit, WebView2 or WebKitGTK.
- Source, development and custom-profile installations do not auto-update. Mac builds and the published update channel target Apple silicon only. Windows and Linux installation still needs verification. Windows and Linux code expects a standalone executable alongside `cove-updates.enabled`. It cannot update additional runtime libraries. Leave those channels disabled until tested on native machines.

## Publishing on a trusted Mac

Keep the publisher utility outside the repository and distribution. Build it once with `swiftc -O packaging/SignUpdate.swift -o /path/to/CoveSign` and sign it locally. `CoveSign init` finds or creates a non-synchronizing signing key in the login Keychain and prints its public key. Check the output against `packaging/update.pub`. Never replace a published key without a rotation plan. Losing access to this key requires a manual reinstall unless a transition was signed before the loss. Restrict access to the publisher account and Keychain. Never upload signing credentials.

1. Review code, lockfile, notices and tests. Match the numeric package version and Info.plist version, then increment the bundle build number. Build a preview with `COVE_OFFICIAL_UPDATES=1 sh packaging/macos.sh`. Check the exact bundle and archive it with `ditto -c -k --norsrc --keepParent target/Cove.app Cove-Mac-arm64.zip`.
2. When Apple distribution credentials are available, use `sh packaging/notarize.sh` for the release build instead. Set `COVE_SIGN_IDENTITY` to the full Developer ID Application name and `COVE_NOTARY_PROFILE` to a preconfigured notarytool Keychain profile. The script requires both, checks for acceptance, staples and validates the ticket and verifies Gatekeeper acceptance. Use its final ZIP in the following steps. The live notarization path still needs a credentialed test.
3. Sign the final archive with the existing publisher key. For version 0.4.2 the command is `CoveSign sign packaging/update.pub 0.4.2 mac-arm64 Cove-Mac-arm64.zip > cove-mac-arm64.json`. Do not repackage the archive afterward. Produce checksums with `shasum -a 256 Cove-Mac-arm64.zip > SHA256SUMS.txt`.
4. Run the publication checks in CONTRIBUTING.md. Publish the ZIP, signed manifest and checksum together under the matching tag. Keep preview tags marked as prereleases. Verify a fresh public download and exercise a real upgrade in an isolated installation. Never sign test versions with the production key.

## Optional Mac browser credential entitlement

Request [browser credential permission](https://developer.apple.com/contact/request/macos-browsers-passkeys/) through an eligible organization’s Account Holder. Signing and notarization alone do not grant it. After approval, obtain a matching Developer ID distribution profile for the explicit Cove identifier. Set `COVE_PASSKEY_PROFILE` to its absolute path alongside `COVE_SIGN_IDENTITY` and `COVE_NOTARY_PROFILE` before running `sh packaging/notarize.sh`.

The packager decodes the signed profile, checks its team, application ID, expiry, distribution flag and managed entitlement, then signs with a minimal set of entitlements and checks the result. The OS enforces the signed profile. Keep provisioning files outside source control. Test the resulting build on a clean Mac with a real passkey and a physical security key before announcing support. The credentialed packaging path has only been exercised with synthetic validation fixtures so far.
