# Signed updates for Cove Lab

## Install and recover

Install [Cove Lab for Apple silicon](https://github.com/TheSoftFactory/cove-browser/releases/tag/lab-v0.3.9) manually the first time. Quit any older Lab build first. Keep **Cove Lab.app** in a writable folder. This channel starts with 0.3.9. The local code signature is separate from the Ed25519 release signature. It does not confer Apple Developer ID or notarization. macOS may refuse to launch the app.

The standard main profile checks GitHub Releases when due, about daily. Use the update control at the bottom of Preferences for an immediate check. Disabling updates cancels pending installation and discards staged files. The updater needs access to GitHub and its download hosts, which can see the network address. The request runs separately from browser cookies, browsing history and accounts. Custom profile roots and translocated or renamed apps cannot use the official updater.

After a verified download, quit **all** Lab profiles and reopen the app. The launcher installs only when other profiles are inactive. The previous app stays in a neighboring folder named `Cove Lab <version> backup-…`. If starting the new launcher immediately fails, the installer exchanges the bundles back. A crash later in startup or during use needs manual recovery. Quit all Lab processes, keep a separate backup of your profile, move the failed bundle aside and restore the previous **Cove Lab.app** from the backup folder. Keep updates off while investigating. Switching binaries cannot undo website or profile changes.

[WebKit updates](../UPDATES.md) use a different key, tag, asset and installation target. Installing Lab does not import WebKit data. See [optional workspace copy](MIGRATION.md).

## What the launcher verifies

1. The updater considers public numeric `lab-vX.Y.Z` releases from the first page of GitHub releases for `TheSoftFactory/cove-browser`. It selects only a newer version. Downloads use HTTPS.
2. It verifies the signed payload in `cove-chromium-mac-arm64.json` against [the pinned public key](mac/update.pub). The manifest binds the repository, format, target `chromium-mac-arm64`, version, ZIP name, time, byte count and SHA-256. Maximum manifest size is 8 KiB. The allowed time range runs from 180 days ago to one hour ahead.
3. The updater limits downloads to 512 MiB and verifies the length and digest. It stages files under `~/Library/Application Support/CoveLabUpdates`. Before installation it checks the signature, version and archive again, extracts alongside the current app, validates the app identifier, version, channel marker and code signatures, then atomically exchanges both directories. Failed checks leave the current app in place.
4. The initial manual download still requires trust in the source of the app and key. SHA-256 alone detects corruption. The release signature authenticates subsequent updates. If the release key is lost or compromised, stop publishing, announce recovery separately and distribute a reviewed replacement manually.

## Publishing a preview

Keep the signing tool outside the checkout in a private directory. Build it once on the publishing Mac. This example uses a previously created [local code signing identity](README.md#build). A fork needs its own repository, app identifiers and keys. Never replace an existing channel’s key during a normal release.

```sh
swiftc -O -D CHROMIUM_CHANNEL ../packaging/SignUpdate.swift -o "$PRIVATE/CoveLabSign"
python3 -B mac/local_sign.py --identifier org.covebrowser.lab.publisher --options runtime "$PRIVATE/CoveLabSign"
"$PRIVATE/CoveLabSign" init
```

The last command creates or retrieves a separate signing key in Keychain and prints the public key. Compare it with `mac/update.pub`. Keep private keys, build paths and user data out of releases. Use an empty output folder. Run the following from `lab` after setting the release version in source and reviewing the [engine pin](mac/engine.py).

```sh
COVE_LOCAL_SIGN=1 COVE_CHROMIUM_UPDATES=1 sh package.sh "$ENGINE" "$OUT"
python3 -B mac/verify_host.py "$OUT/Cove Lab.app"
ditto -c -k --norsrc --keepParent "$OUT/Cove Lab.app" "$OUT/Cove-Lab-Mac-arm64.zip"
"$PRIVATE/CoveLabSign" sign mac/update.pub "$VERSION" chromium-mac-arm64 \
  "$OUT/Cove-Lab-Mac-arm64.zip" > "$OUT/cove-chromium-mac-arm64.json"
(cd "$OUT" && shasum -a 256 Cove-Lab-Mac-arm64.zip cove-chromium-mac-arm64.json > SHA256SUMS.txt)
python3 -B ../tools/publication.py files "$OUT/Cove-Lab-Mac-arm64.zip" "$OUT/cove-chromium-mac-arm64.json" "$OUT/SHA256SUMS.txt"
COVE_OLD_APP="$PREVIOUS" COVE_RELEASE_DIR="$OUT" cargo test --locked --release --lib updates::tests::rehearsal -- --ignored
```

Recheck the package after launching it from a fresh extraction. The binary policy pins exact members by path and digest, including the signed host copy. Verify that copy against the upstream framework and the single storage-label substitution before accepting a new digest. Keep all other members under the normal policy. Publish only the ZIP, signed manifest and checksum file as a separate prerelease. Never reuse a version for different signed bytes or mark a Lab tag as the default release. Verify the public feed after publishing.

```sh
COVE_OLD_VERSION="$OLD_VERSION" cargo test --locked --release --lib updates::tests::public_channel -- --ignored
```
