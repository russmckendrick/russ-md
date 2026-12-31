#!/usr/bin/env bash
# Builds a test app with two widgets under target/spike-widget/, with no Xcode project and
# nothing of Xcode's: the Command Line Tools are enough.
#   build.sh [--identity <name>]     signs ad hoc without one
set -euo pipefail
identity=-
[[ "${1:-}" == "--identity" ]] && identity="$2"
here="$(cd "$(dirname "$0")" && pwd)"
target="$(cd "$here/../../target" && pwd)"
export SPIKE_DIR="$target/spike-widget"
app="$SPIKE_DIR/Russ.MD Widget Spike.app"
widgets="$app/Contents/PlugIns/Widgets.appex"
mkdir -p "$SPIKE_DIR/log" "$SPIKE_DIR/widget"
if [[ ! -d "$SPIKE_DIR/notes" ]]; then
    mkdir -p "$SPIKE_DIR/notes"
    printf '# Project kickoff\n\n- [ ] Book the room due:%s\n- [ ] Send the agenda due:%s\n- [ ] Order lunch due:%s\n' \
        "$(date -v-1d +%F)" "$(date +%F)" "$(date -v+1d +%F)" > "$SPIKE_DIR/notes/Project kickoff.md"
fi

export MACOSX_DEPLOYMENT_TARGET=15.0
cd "$here/.."
cargo build -p spike-widget

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$widgets/Contents/MacOS"
# macOS goes by the number to tell a new build of the widgets from the last one.
number="$(date +%s)"
fill() { sed -e "s|SPIKE_DIR|$SPIKE_DIR|" -e "s|BUILD_NUMBER|$number|" "$1" > "$2"; }
fill "$here/Info.plist" "$app/Contents/Info.plist"
fill "$here/Widget.plist" "$widgets/Contents/Info.plist"
fill "$here/Widget.entitlements" "$SPIKE_DIR/Widget.entitlements"
cp "$target/debug/spike-widget" "$app/Contents/MacOS/"
cp "$here/../../packaging/AppIcon.icns" "$app/Contents/Resources/"

# The program begins at NSExtensionMain, as every app extension's does. It finds the widgets
# by a section that the compiler writes for @main.
xcrun swiftc -parse-as-library -O -wmo -swift-version 6 -module-name SpikeWidgets \
    -target arm64-apple-macos15.0 -sdk "$(xcrun --sdk macosx --show-sdk-path)" \
    -application-extension -Xlinker -e -Xlinker _NSExtensionMain \
    -o "$widgets/Contents/MacOS/spike-widgets" "$here/swift/Widgets.swift"

stamp=--timestamp; [[ "$identity" == - ]] && stamp=--timestamp=none
codesign --force --options runtime $stamp --sign "$identity" \
    --entitlements "$SPIKE_DIR/Widget.entitlements" "$widgets"
codesign --force --options runtime $stamp --sign "$identity" "$app"
codesign --verify --deep --strict "$app"
echo "built $app"
