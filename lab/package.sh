#!/bin/sh
# Build the experiment separately. Never change or re-sign the upstream engine.
set -eu
cd "$(dirname "$0")"
test "$(uname -sm)" = "Darwin arm64"
engine=${1:?Provide the absolute path to the verified Chromium.app}
out=${2:?Provide the absolute output directory}
case "$engine:$out" in /*:/*) ;; *) echo 'Absolute paths required' >&2; exit 1 ;; esac
version=159.0.8154.112
test "$(plutil -extract CFBundleShortVersionString raw "$engine/Contents/Info.plist")" = "$version"
codesign --verify --deep --strict -R='anchor apple generic and identifier "io.ungoogled-software.ungoogled-chromium" and certificate leaf[subject.OU] = "B9A88FL5XJ"' "$engine"
spctl --assess --type execute "$engine"
cargo build --release --workspace --locked
mkdir -p "$out"
stage=$(mktemp -d "$out/.lab.XXXXXX")
bundle="$stage/Cove Lab.app"
app="$bundle/Contents"
mkdir -p "$app/Helpers" "$app/Resources" "$app/MacOS"
native="$app/Helpers/Chromium.app"
inner="$native/Contents"
mkdir -p "$inner/MacOS"
ditto "$engine/Contents/Frameworks" "$inner/Frameworks"
ditto "$engine/Contents/Resources" "$inner/Resources"
cp "$engine/Contents/Info.plist" "$inner/Info.plist"
plutil -remove CFBundleURLTypes "$inner/Info.plist"
plutil -remove CFBundleDocumentTypes "$inner/Info.plist"
plutil -replace CFBundleIdentifier -string org.covebrowser.lab.engine "$inner/Info.plist"
plutil -replace CFBundleDisplayName -string 'Cove Lab' "$inner/Info.plist"
plutil -replace CFBundleName -string 'Cove Lab' "$inner/Info.plist"
bash mac/link.sh "$inner"
codesign --force --sign - "$native"
cp ../packaging/Cove.icns "$app/Resources"
cp -R sidebar "$app/Resources/"
python3 -B bundle.py "$app/Resources/sidebar"
cp target/release/cove-lab "$app/MacOS/"
cp target/release/cove-lab "$app/MacOS/cove-desk"
codesign --force --options runtime -s - "$app/MacOS/cove-desk"
cp ../packaging/Info.plist "$app/Info.plist"
plutil -remove CFBundleURLTypes "$app/Info.plist"
plutil -remove NSAppTransportSecurity "$app/Info.plist"
plutil -replace CFBundleIdentifier -string org.covebrowser.chromiumlab2 "$app/Info.plist"
plutil -replace CFBundleName -string 'Cove Lab' "$app/Info.plist"
plutil -replace CFBundleDisplayName -string 'Cove Lab' "$app/Info.plist"
plutil -replace CFBundleExecutable -string cove-lab "$app/Info.plist"
plutil -replace CFBundleShortVersionString -string 0.2.0 "$app/Info.plist"
plutil -replace CFBundleVersion -string 1 "$app/Info.plist"
codesign --force --options runtime --sign - "$bundle"
codesign --verify --deep --strict "$bundle"
test ! -e "$out/Cove Lab.app" || { echo 'Choose a new output directory' >&2; exit 1; }
mv "$bundle" "$out/"
rmdir "$stage"
