#!/bin/sh
# CI on an Apple silicon Mac. No publishing key or user profile.
set -eu
cd "$(dirname "$0")/.."
test "$(uname -m)" = arm64
python3 -B mac/engine.py check
work=$(mktemp -d)
work=$(cd "$work" && pwd -P)
mount="$work/engine"
mkdir "$mount"
cleanup() {
    if mount | grep -F " on $mount " >/dev/null; then
        hdiutil detach "$mount" || return
    fi
    # Never recurse through a mount, including on a failed attach or detach.
    rmdir "$mount" || return
    rm -rf "$work"
}
trap cleanup EXIT
curl -q -fLsS --proto '=https' --proto-redir '=https' --retry 3 \
    -o "$work/engine.dmg" "$(python3 -B mac/engine.py url)"
echo "$(python3 -B mac/engine.py digest)  $work/engine.dmg" | shasum -a 256 -c -
hdiutil attach -readonly -nobrowse -mountpoint "$mount" "$work/engine.dmg"
# Finder metadata on the HFS image is incompatible with strict code signing.
# Verify the staged copy's original signature before building anything from it.
ditto --norsrc "$mount/Chromium.app" "$work/Chromium.app"
hdiutil detach "$mount"
sh package.sh "$work/Chromium.app" "$work/output"
app="$work/output/Cove.app"
for bundle in "$app" "$app/Contents/Helpers/Chromium.app"; do
    test "$(plutil -extract CFBundleDisplayName raw "$bundle/Contents/Info.plist")" = Cove
    test "$(plutil -extract CFBundleName raw "$bundle/Contents/Info.plist")" = Cove
done
test "$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")" = "$(python3 -B tools/version.py)"
python3 -B tools/publication.py files "$app/Contents/MacOS/cove" "$app/Contents/Helpers/Chromium.app/Contents/MacOS/Chromium"
python3 -B tests/migration.py "$app/Contents/MacOS/cove"
python3 -B tests/features.py "$app"
python3 -B tests/benchmark/tracking.py "$app"
python3 -B tests/profiles.py "$app"
python3 -B tests/runtime.py "$app"
codesign --verify --deep --strict "$app"
