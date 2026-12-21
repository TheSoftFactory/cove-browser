#!/bin/sh
# Run from anywhere. CARGO_TARGET_DIR may point to an absolute build directory.
set -eu
cd "$(dirname "$0")/.."
# Keep contributor home directories out of Rust panic locations.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build/home"
cargo build --release --locked
target="${CARGO_TARGET_DIR:-target}"
stage="$(mktemp -d "$target/.package.XXXXXXXX")"
app="$stage/Cove.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$target/release/cove" "$app/Contents/MacOS/cove"
cp packaging/Info.plist "$app/Contents/Info.plist"
cp packaging/Cove.icns THIRD-PARTY.txt LICENSE "$app/Contents/Resources/"
mkdir -p "$app/Contents/Resources/examples/reader"
cp examples/reader/* "$app/Contents/Resources/examples/reader/"
if [ "${COVE_OFFICIAL_UPDATES:-0}" = 1 ]; then
    touch "$app/Contents/Resources/official-updates"
fi
if [ -n "${COVE_SIGN_IDENTITY:-}" ]; then
    case "$COVE_SIGN_IDENTITY" in
        "Developer ID Application: "*) ;;
        *) echo 'Expected a Developer ID Application identity.' >&2; exit 1 ;;
    esac
    codesign --force --timestamp --options runtime --sign "$COVE_SIGN_IDENTITY" "$app"
    codesign -dvv "$app" 2>&1 | grep -q '^Authority=Developer ID Application: '
else
    codesign --force --options runtime --sign - "$app"
fi
codesign --verify --strict "$app"
if [ -e "$target/Cove.app" ]; then
    mv "$target/Cove.app" "$stage/previous.app"
fi
mv "$app" "$target/Cove.app"
if [ -d "$stage/previous.app" ]; then
    # Only remove the earlier generated bundle from this packaging run.
    rm -rf "$stage/previous.app"
fi
rmdir "$stage"
echo "$target/Cove.app"
