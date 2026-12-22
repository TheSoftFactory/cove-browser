#!/bin/sh
# Build a test-only executable in a temporary copy. The shipping app is untouched.
set -eu
cd "$(dirname "$0")/.."
app=${1:?Absolute path to Cove Lab.app required}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cargo build --workspace --features visual-test --release --locked
ditto "$app/Contents/Helpers/Chromium.app" "$tmp/Chromium.app"
bash mac/link.sh "$tmp/Chromium.app/Contents" -DCOVE_WINDOW_TEST -framework ScreenCaptureKit
codesign -f -s - "$tmp/Chromium.app"
python3 -B tests/workspace.py "$app" "$tmp/Chromium.app/Contents/MacOS/Chromium"
