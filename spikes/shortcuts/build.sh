#!/usr/bin/env bash
# Builds milestone 33b's test app under target/spike-shortcuts/, with no Xcode project.
# Everything but the actions' metadata is made with the developer tools that are selected.
#   build.sh [--identity <name>]     signs ad hoc without one
set -euo pipefail
identity=-
[[ "${1:-}" == "--identity" ]] && identity="$2"
here="$(cd "$(dirname "$0")" && pwd)"
target="$(cd "$here/../../target" && pwd)"
export SPIKE_DIR="$target/spike-shortcuts"
xcode="${XCODE:-/Applications/Xcode.app/Contents/Developer}"
app="$SPIKE_DIR/Russ.MD Spike.app"
mkdir -p "$SPIKE_DIR/log" "$SPIKE_DIR/notes/Daily"
printf '# Project kickoff\n\nBook the room.\n' > "$SPIKE_DIR/notes/Project kickoff.md"
printf '# Reading list\n\nThree books.\n' > "$SPIKE_DIR/notes/Reading list.md"

# As scripts/bundle.sh does. For an older macOS, Swift's own library is looked for beside the
# app, where it is not.
export MACOSX_DEPLOYMENT_TARGET=15.0
cd "$here/.."
cargo build -p spike-shortcuts --bins

rm -rf "$app"
share="$app/Contents/PlugIns/Share.appex"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$share/Contents/MacOS"
cp "$here/Info.plist" "$app/Contents/Info.plist"
cp "$here/Share.plist" "$share/Contents/Info.plist"
cp "$target/debug/spike-shortcuts" "$app/Contents/MacOS/"
cp "$target/debug/spike-share" "$share/Contents/MacOS/"

# What the actions are called and take, which macOS reads without starting the app. The tool
# that writes it is Xcode's. The compiler's half, the .swiftconstvalues, was made without it.
metadata="$SPIKE_DIR/metadata"
rm -rf "$metadata" && mkdir -p "$metadata"
echo "$here/swift/Intents.swift" > "$metadata/sources"
echo "$SPIKE_DIR/Shortcuts.swiftconstvalues" > "$metadata/values"
"$xcode/Toolchains/XcodeDefault.xctoolchain/usr/bin/appintentsmetadataprocessor" \
    --output "$metadata" --toolchain-dir "$xcode/Toolchains/XcodeDefault.xctoolchain" \
    --module-name SpikeShortcuts --sdk-root "$(xcrun --sdk macosx --show-sdk-path)" \
    --xcode-version "$(DEVELOPER_DIR=$xcode xcodebuild -version | awk '/Build version/{print $3}')" \
    --platform-family macOS --deployment-target 15.0 --target-triple arm64-apple-macos15.0 \
    --source-file-list "$metadata/sources" --swift-const-vals-list "$metadata/values" \
    --force --no-app-shortcuts-localization
cp -R "$metadata/Metadata.appintents" "$app/Contents/Resources/"

# Inside out, as scripts/bundle.sh does it. The extension alone has entitlements.
sed "s|SPIKE_DIR|$SPIKE_DIR|" "$here/Share.entitlements" > "$SPIKE_DIR/Share.entitlements"
stamp=--timestamp; [[ "$identity" == - ]] && stamp=--timestamp=none
codesign --force --options runtime $stamp --sign "$identity" \
    --entitlements "$SPIKE_DIR/Share.entitlements" "$share"
codesign --force --options runtime $stamp --sign "$identity" "$app"
codesign --verify --deep --strict "$app"
echo "built $app"
