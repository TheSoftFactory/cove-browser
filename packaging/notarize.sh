#!/bin/sh
# Run on a release Mac with an existing, named notarytool Keychain profile.
set -eu
cd "$(dirname "$0")/.."
: "${COVE_SIGN_IDENTITY:?Set a Developer ID Application identity first}"
: "${COVE_NOTARY_PROFILE:?Set a notarytool Keychain profile first}"
COVE_OFFICIAL_UPDATES=1 sh packaging/macos.sh
target="${CARGO_TARGET_DIR:-target}"
app="$target/Cove.app"
stage="$(mktemp -d "$target/.notary.XXXXXXXX")"
ditto -c -k --keepParent "$app" "$stage/submission.zip"
xcrun notarytool submit "$stage/submission.zip" --keychain-profile "$COVE_NOTARY_PROFILE" \
    --wait --output-format plist > "$stage/status.plist"
if [ "$(plutil -extract status raw "$stage/status.plist")" != Accepted ]; then
    echo "Apple did not accept the build. Inspect $stage/status.plist." >&2
    exit 1
fi
xcrun stapler staple "$app"
xcrun stapler validate "$app"
codesign --verify --deep --strict "$app"
spctl --assess --type execute "$app"
case "$(file -b "$app/Contents/MacOS/cove")" in
    *arm64*) arch=arm64 ;;
    *x86_64*) arch=intel ;;
    *) echo 'Unsupported architecture' >&2; exit 1 ;;
esac
ditto -c -k --keepParent "$app" "$stage/Cove-Mac-$arch.zip"
echo "Sign the stapled archive for updates: $stage/Cove-Mac-$arch.zip"
