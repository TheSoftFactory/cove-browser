#!/bin/sh
# Run from anywhere. CARGO_TARGET_DIR may point to an absolute build directory.
set -eu
cd "$(dirname "$0")/.."
# Keep contributor home directories out of Rust panic locations.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build/home"
cargo build --release --locked
target="${CARGO_TARGET_DIR:-target}"
app="$target/Cove.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$target/release/cove" "$app/Contents/MacOS/cove"
cp packaging/Info.plist "$app/Contents/Info.plist"
cp packaging/Cove.icns THIRD-PARTY.txt LICENSE "$app/Contents/Resources/"
mkdir -p "$app/Contents/Resources/examples/reader"
cp examples/reader/* "$app/Contents/Resources/examples/reader/"
codesign --force --options runtime --sign - "$app"
codesign --verify --strict "$app"
echo "$app"
