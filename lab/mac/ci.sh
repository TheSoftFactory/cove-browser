#!/bin/sh
# CI on an Apple silicon Mac. No publishing key or user profile.
set -eu
cd "$(dirname "$0")/.."
test "$(uname -m)" = arm64
python3 -B mac/engine.py check
work=$(mktemp -d)
mount="$work/engine"
mkdir "$mount"
cleanup() {
    if mount | grep -F " on $mount " >/dev/null; then
        hdiutil detach "$mount" || return
    fi
    rm -rf "$work"
}
trap cleanup EXIT
curl -q -fLsS --proto '=https' --proto-redir '=https' --retry 3 \
    -o "$work/engine.dmg" "$(python3 -B mac/engine.py url)"
echo "$(python3 -B mac/engine.py digest)  $work/engine.dmg" | shasum -a 256 -c -
hdiutil attach -readonly -nobrowse -mountpoint "$mount" "$work/engine.dmg"
sh package.sh "$mount/Chromium.app" "$work/output"
hdiutil detach "$mount"
app="$work/output/Cove Lab.app"
python3 -B tests/migration.py "$app/Contents/MacOS/cove-lab"
python3 -B tests/benchmark/tracking.py "$app"
python3 -B tests/profiles.py "$app"
python3 -B tests/runtime.py "$app"
codesign --verify --deep --strict "$app"
