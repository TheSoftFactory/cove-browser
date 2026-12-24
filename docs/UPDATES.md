# Signed updates from Cove 0.6 onward

**[Install 0.6.0 manually](install.md) to join this series.** Earlier previews stay on their own feeds. The updater reads releases tagged `vX.Y.Z` starting with the 0.6 series. All platforms share a version and a GitHub release. Each platform accepts only its own package and signed manifest.

| Platform | Package | Manifest |
| --- | --- | --- |
| Mac · Apple silicon | `Cove-Mac-arm64.zip` containing `Cove.app` | `cove-chromium-mac-arm64.json` |
| Windows · x64 | `Cove-Windows-x64.exe` | `cove-chromium-windows-x64.json` |
| Linux · x64 | `Cove-Linux-x64` | `cove-chromium-linux-x64.json` |

## Installation and recovery

Install the first copy manually from a trusted source. Quit all other Cove profiles. Keep existing data backed up. If another `Cove.app` occupies the intended location, choose another writable folder. Avoid overwriting unrelated applications. On Windows and Linux keep the original launcher.

The main profile checks GitHub about daily by default. Use **Preferences → Updates** to check now or switch off updates. Update requests run separately from browsing cookies. GitHub and download hosts can see the network address. Custom test profiles skip installation. Once a download is ready, quit all profiles and reopen.

- **Mac** requires a writable, correctly named bundle with the update marker. The launcher checks the signed manifest, archive, bundle identifier, executable, version and code signatures before an atomic exchange. The previous app remains inside a neighboring `Cove <version> backup-…` directory. An immediate launch failure triggers rollback. For a later crash, quit Cove, back up the profile, move the failed bundle aside and restore the previous app. Reverting a binary cannot undo changes to a profile.
- **Windows and Linux** keep the launcher intact and stage the verified program under `CoveChromiumUpdates` in local application data. The launcher verifies the active image again before starting it. See [desktop recovery](../desktop/README.md#updates-and-recovery-for-06).

## Verification and release procedure

The [Mac updater](../src/updates.rs) and [desktop updater](../src/desktop_updates.rs) select newer numeric tags with both expected files. They verify Ed25519 signatures against [Mac](../mac/update.pub) or [desktop](../desktop/update.pub) keys, then check repository, format, target, version, asset, issuance time, byte count and SHA-256. The initial trust decision still belongs to the person installing the browser. A checksum alone cannot authenticate a publisher.

1. Change `workspace.package.version` in [Cargo.toml](../Cargo.toml) and the [extension manifest](../sidebar/manifest.json) together. Refresh the lockfile, increment the Mac bundle build number and run `python3 -B tools/version.py`. Verify the [release checklist](READINESS.md) at one commit.
2. Build and test the [Mac bundle](mac.md#build) with `COVE_LOCAL_SIGN=1 COVE_CHROMIUM_UPDATES=1` and the [Windows and Linux candidates](../desktop/README.md#build-and-test). Verify the CI digests. Never upload signing keys to a runner. Use an empty output directory.
3. Build [the signing utility](../packaging/SignUpdate.swift) in a private folder on the publishing Mac with `-D CHROMIUM_CHANNEL` for Mac or `-D DESKTOP_CHANNEL` for Windows and Linux. Preserve the existing Keychain identities and compare their public keys with the pinned files. A fork needs its own repository, identifiers and keys.
4. Verify each final package with the matching updater and inspect a fresh extraction. Run `python3 -B tools/publication.py files` on the release directory and the release notes. Only the exact reviewed path and digest combinations qualify for the upstream binary exception.
5. Create a single draft for the matching `vX.Y.Z` tag, including all three packages, three signed manifests and combined checksums. Publish as a preview only after review. Never reuse a version with different signed bytes. Verify each public feed after publication.

### Mac host verification

Signing a framework copy again changes its bytes. For an unchanged engine, set `COVE_PINNED_HOST` to the absolute path of the previously reviewed signed `CoveEngine.dylib` before packaging. The build checks its exact digest against [the publication policy](../tools/publication.py), validates its signature and compares the executable content with the verified framework and expected storage label. Without that variable, local builds sign a fresh copy. A new engine or signature requires an independent review of the exact bytes before publication.

### Signing commands

From the repository root, with `OUT` and `PRIVATE` set to absolute directories and the private signing tools prepared, run these steps on the publishing Mac. The same desktop key signs each target separately.

```sh
set -eu
VERSION=$(python3 -B tools/version.py)
python3 -B mac/verify_host.py "$OUT/Cove.app"
ditto -c -k --norsrc --keepParent "$OUT/Cove.app" "$OUT/Cove-Mac-arm64.zip"
"$PRIVATE/CoveSign" sign mac/update.pub "$VERSION" chromium-mac-arm64 \
  "$OUT/Cove-Mac-arm64.zip" > "$OUT/cove-chromium-mac-arm64.json"
"$PRIVATE/CoveDesktopSign" sign desktop/update.pub "$VERSION" chromium-windows-x64 \
  "$OUT/Cove-Windows-x64.exe" > "$OUT/cove-chromium-windows-x64.json"
"$PRIVATE/CoveDesktopSign" sign desktop/update.pub "$VERSION" chromium-linux-x64 \
  "$OUT/Cove-Linux-x64" > "$OUT/cove-chromium-linux-x64.json"
(cd "$OUT" && shasum -a 256 Cove-Mac-arm64.zip Cove-Windows-x64.exe Cove-Linux-x64 cove-chromium-*.json > SHA256SUMS.txt)
```

Keep the app bundle outside the upload directory. For later signed upgrades, set `COVE_RELEASE_DIR` to the signed folder and `COVE_OLD_APP` to the previous Mac bundle for `cargo test --locked --release --lib updates::tests::rehearsal -- --ignored`. After publication, set `COVE_OLD_VERSION` and run `cargo test --locked --release --lib updates::tests::public_channel -- --ignored` on each platform. These checks require signed artifacts. For Windows and Linux, run the **Windows and Linux** workflow manually with **Verify the published release** enabled on the matching source revision. It stages signed packages in temporary directories and tests the public feed.
