#!/bin/sh
set -eu
framework="$1/Frameworks/Chromium Framework.framework/Versions/Current"
clang++ -std=c++17 -fobjc-arc -fblocks -O2 -I target/cxxbridge "${@:2}" mac/main.mm \
    "$framework/Libraries/libaperitif.dylib" "$framework/Chromium Framework" \
    target/release/libcove_appkit.a -framework ApplicationServices -framework CoreVideo \
    -framework Carbon -framework Cocoa -framework Security -framework UserNotifications \
    -framework QuartzCore -framework UniformTypeIdentifiers -framework Metal -liconv \
    -o "$1/MacOS/Chromium"
