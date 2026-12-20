#!/bin/sh
# Makes packaging/AppIcon.icns, the icon in the app bundle, from the artwork in
# assets/brand/icon/icon-default.svg.
#
# The result is committed, so this is run only when the artwork changes. It uses two
# tools that are part of macOS and need no Xcode: sips, which draws the SVG at each size,
# and iconutil, which packs the sizes into one .icns file.
#
# This is the icon for versions of macOS before 26, and what later versions show for an
# app that has no Icon Composer file. That file is not made yet (docs/development/design.md,
# section 14.4).
#
# Usage: scripts/make-icon.sh

set -eu

cd "$(dirname "$0")/.."
artwork="assets/brand/icon/icon-default.svg"
icon="packaging/AppIcon.icns"

work="target/icon"
set_dir="$work/AppIcon.iconset"
rm -rf "$work"
mkdir -p "$set_dir"

# draw <pixels> <name>: one size of the icon, as iconutil expects it to be named.
draw() {
    sips -s format png -z "$1" "$1" "$artwork" --out "$set_dir/$2" > /dev/null
}

# The ten pictures of an icon set: five sizes in points, each at one and two pixels a point.
draw 16 icon_16x16.png
draw 32 icon_16x16@2x.png
draw 32 icon_32x32.png
draw 64 icon_32x32@2x.png
draw 128 icon_128x128.png
draw 256 icon_128x128@2x.png
draw 256 icon_256x256.png
draw 512 icon_256x256@2x.png
draw 512 icon_512x512.png
draw 1024 icon_512x512@2x.png

iconutil --convert icns --output "$icon" "$set_dir"
echo "make-icon: wrote $icon"
