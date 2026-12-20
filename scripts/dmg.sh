#!/bin/sh
# Packs Russ.MD.app into a disk image, with a link to the Applications folder beside it,
# and writes the image's SHA-256 checksum next to it.
#
# The app is copied as it is, signature and notarisation ticket included, so sign and
# staple it first. With --identity the image itself is signed too, and is named
# Russ.MD-<version>-arm64.dmg. The signing workflow then has the image notarised and
# stapled, which changes the file, and writes the checksum again.
#
# Without --identity the image is not signed, and its name and the name of its volume
# say so: Russ.MD-<version>-arm64-UNSIGNED.dmg. An image is named as the app's only when
# it is signed, so that one made to try the assembly cannot be mistaken for the other.
#
# It uses hdiutil, ditto and shasum, which are part of macOS. It writes only under
# target/, and mounts nothing.
#
# Usage: scripts/dmg.sh [options]
#   --app <bundle>        The app to pack. Default: target/bundle/Russ.MD.app
#   --out <folder>        Where to put the image. Under target/. Default: target/bundle
#   --identity <name>     A Developer ID Application identity to sign the image with.
#                         Default: the image is not signed, and is named UNSIGNED.
#   --keychain <file>     The keychain that holds that identity, if not a default one.

set -eu

cd "$(dirname "$0")/.."

app="target/bundle/Russ.MD.app"
out="target/bundle"
identity=""
keychain=""

fail() {
    echo "dmg: $1" >&2
    exit 1
}

while [ $# -gt 0 ]; do
    case "$1" in
        --app|--out|--identity|--keychain)
            [ $# -ge 2 ] || fail "$1 needs a value"
            case "$1" in
                --app) app="$2" ;;
                --out) out="$2" ;;
                --identity) identity="$2" ;;
                --keychain) keychain="$2" ;;
            esac
            shift 2
            ;;
        --help|-h)
            sed -n '2,23p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *) fail "$1 is not an option" ;;
    esac
done

case "$out" in
    target/*) ;;
    *) fail "the output folder must be under target/" ;;
esac
case "$out" in
    *..*) fail "the output folder must be under target/" ;;
esac
[ -d "$app" ] || fail "$app is not there; run scripts/bundle.sh first"

version="$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")"
[ -n "$version" ] || fail "could not read the version of $app"
if [ -n "$identity" ]; then
    name="Russ.MD-$version-arm64.dmg"
    volume="Russ.MD"
else
    name="Russ.MD-$version-arm64-UNSIGNED.dmg"
    volume="Russ.MD UNSIGNED"
fi
image="$out/$name"

# What the image holds: the app, and a link to drag it on to.
staging="$out/dmg-staging"
rm -rf "$staging" "$image" "$image.sha256"
mkdir -p "$staging"
ditto "$app" "$staging/$(basename "$app")"
ln -s /Applications "$staging/Applications"

# On GitHub's runners hdiutil now and then finds the new volume busy, and does better
# when it is asked again.
tries=0
until hdiutil create -volname "$volume" -srcfolder "$staging" -fs HFS+ -format UDZO -ov -quiet "$image"; do
    tries=$((tries + 1))
    [ "$tries" -lt 3 ] || fail "hdiutil could not make the image"
    echo "dmg: hdiutil could not make the image; trying again" >&2
    sleep 5
done
rm -rf "$staging"

if [ -n "$identity" ]; then
    if [ -n "$keychain" ]; then
        codesign --force --timestamp --keychain "$keychain" --sign "$identity" "$image"
    else
        codesign --force --timestamp --sign "$identity" "$image"
    fi
fi

# Written with the bare file name, so that `shasum -a 256 -c` works beside the image.
(cd "$out" && shasum -a 256 "$name" > "$name.sha256")

echo "dmg: $image"
echo "dmg: $(cat "$image.sha256")"
