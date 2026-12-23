#!/bin/sh
# Two independently switchable H.264 representations and one AAC timeline.
set -eu
cd "${1:?Expected an empty temporary directory}"
[ -z "$(ls -A)" ] || { echo "Expected empty media directory" >&2; exit 1; }
"${FFMPEG:-ffmpeg}" -nostdin -n -hide_banner -loglevel error \
    -f lavfi -i testsrc2=size=1280x720:rate=30:duration=16 \
    -f lavfi -i "aevalsrc=0.3*sin(2*PI*880*t)*between(mod(t\\,1)\\,0.5\\,0.58):s=48000:d=16" \
    -map 0:v -map 0:v -map 1:a -filter:v:0 scale=640:360 \
    -c:v libx264 -profile:v high -level:v 3.1 -preset veryfast -pix_fmt yuv420p \
    -g 60 -keyint_min 60 -sc_threshold 0 -bf 0 \
    -b:v:0 600k -b:v:1 3000k -c:a aac -b:a 96k \
    -f dash -seg_duration 2 -use_timeline 0 -use_template 1 \
    -init_seg_name 'init-$RepresentationID$.mp4' \
    -media_seg_name 'seg-$RepresentationID$-$Number$.m4s' stream.mpd
