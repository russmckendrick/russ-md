#!/usr/bin/env bash
# After build.sh: draws the widgets to target/spike-widget/drawn/, and tries their sandbox.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
dir="$(cd "$here/../../target" && pwd)/spike-widget"
mkdir -p "$dir/drawn"
# A program that is sandboxed has to have an identifier, or macOS stops it as it starts.
printf '<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>md.russ.spike.Widgets.Read</string></dict></plist>' > "$dir/Draw.plist"
xcrun swiftc -parse-as-library -DDRAW -swift-version 6 -module-name SpikeDraw \
    -target arm64-apple-macos15.0 -sdk "$(xcrun --sdk macosx --show-sdk-path)" \
    -Xlinker -sectcreate -Xlinker __TEXT -Xlinker __info_plist -Xlinker "$dir/Draw.plist" \
    -o "$dir/draw" "$here/swift/Widgets.swift" "$here/swift/Draw.swift"
"$dir/draw" draw "$dir/drawn" "$dir/widget/todos.json"
# In a folder of its own: one that is sandboxed may read all of the folder it is in.
mkdir -p "$dir/alone" && cp "$dir/draw" "$dir/alone/read"
codesign --force --sign - --identifier md.russ.spike.Widgets.Read --entitlements "$dir/Widget.entitlements" "$dir/alone/read"
"$dir/alone/read" read "$dir/widget/todos.json" "$dir/notes/Project kickoff.md" "$dir/log/app.log"
