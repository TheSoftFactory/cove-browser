#!/bin/sh
# Generate disposable, silent motion patterns. No third-party footage.
set -eu
out=${1:?Provide an empty folder for the clips}
mkdir -p "$out"
ffmpeg=${FFMPEG:-ffmpeg}
encode_clip() {
    clip=$1
    resolution=$2
    rate=$3
    shift 3
    "$ffmpeg" -nostdin -n -hide_banner -loglevel error -f lavfi \
        -i "testsrc2=size=$resolution:rate=60:duration=12" -pix_fmt yuv420p \
        -an -g 120 -b:v "${rate}k" -maxrate "${rate}k" -bufsize "$((rate * 2))k" \
        "$@" "$out/$clip"
}
encode_clip motion.mp4 1920x1080 8000 -c:v libx264 -preset veryfast -movflags +faststart
encode_clip motion.webm 1920x1080 8000 -c:v libvpx-vp9 -deadline realtime -cpu-used 6 -row-mt 1 -tile-columns 2 -threads 6
encode_clip large.mp4 3840x2160 24000 -c:v libx264 -preset ultrafast -movflags +faststart
# Repeat the encoded pattern for the minute-long mixed workload.
"$ffmpeg" -nostdin -n -hide_banner -loglevel error -stream_loop 4 \
    -i "$out/motion.mp4" -c copy -movflags +faststart "$out/sustained.mp4"
"$ffmpeg" -nostdin -n -hide_banner -loglevel error -stream_loop 4 \
    -i "$out/large.mp4" -c copy -movflags +faststart "$out/sustained-4k.mp4"
