#!/bin/sh
set -eu
target="${CARGO_TARGET_DIR:-target}"
framework="$1/Frameworks/Chromium Framework.framework/Versions/Current"
# Omit the Mach-O debug map, which records absolute object and archive paths.
clang++ -std=c++17 -fobjc-arc -fblocks -O2 -Wl,-S -I "$target/cxxbridge" "${@:2}" mac/main.mm \
    "$framework/Libraries/libaperitif.dylib" "$framework/Chromium Framework" \
    "$target/release/libcove_appkit.a" -framework ApplicationServices -framework CoreVideo \
    -framework Carbon -framework Cocoa -framework Security -framework UserNotifications \
    -framework QuartzCore -framework UniformTypeIdentifiers -framework Metal -liconv \
    -o "$1/MacOS/Chromium"
# The host has its own storage service. Helpers continue to load the original
# vendor-signed framework and receive no new entitlements.
install_name_tool -change \
    '@executable_path/../Frameworks/Chromium Framework.framework/Versions/159.0.8154.112/Chromium Framework' \
    '@executable_path/../Frameworks/CoveEngine.dylib' "$1/MacOS/Chromium"
otool -L "$1/MacOS/Chromium" | grep -q '@executable_path/../Frameworks/CoveEngine.dylib'
