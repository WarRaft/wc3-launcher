#!/bin/sh
# icon/launcher.icns made again from launcher.svg (macOS, librsvg): after
# the SVG changes, the result committed.
set -eu
cd "$(dirname "$0")"
set=$(mktemp -d)/launcher.iconset
mkdir "$set"
for s in 16 32 128 256 512; do
    rsvg-convert -w $s -h $s launcher.svg -o "$set/icon_${s}x${s}.png"
    rsvg-convert -w $((s * 2)) -h $((s * 2)) launcher.svg -o "$set/icon_${s}x${s}@2x.png"
done
iconutil -c icns "$set" -o launcher.icns
rm -r "$(dirname "$set")"
