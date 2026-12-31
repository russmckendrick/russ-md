#!/usr/bin/env bash
# Builds the tests that run the actions, under target/spike-shortcuts/. Needs Xcode.
#   build.sh, then run.sh [testAdd|testNotes|testRead|testOpen]
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
bundle="$(cd "$here/../../../target" && pwd)/spike-shortcuts/Actions.xctest"
export DEVELOPER_DIR="${XCODE:-/Applications/Xcode.app/Contents/Developer}"
platform="$DEVELOPER_DIR/Platforms/MacOSX.platform/Developer"
rm -rf "$bundle" && mkdir -p "$bundle/Contents/MacOS"
xcrun swiftc -emit-library -Xlinker -bundle -parse-as-library -module-name Actions -swift-version 5 \
    -target arm64-apple-macos27.3 -F "$platform/Library/Frameworks" -I "$platform/usr/lib" -L "$platform/usr/lib" \
    -Xlinker -rpath -Xlinker "$platform/Library/Frameworks" -Xlinker -rpath -Xlinker "$platform/usr/lib" \
    -framework XCTest -framework AppIntentsTesting \
    -o "$bundle/Contents/MacOS/Actions" "$here/Actions.swift"
plutil -create xml1 "$bundle/Contents/Info.plist"
plutil -insert CFBundleIdentifier -string md.russ.spike.Shortcuts.Actions "$bundle/Contents/Info.plist"
plutil -insert CFBundleExecutable -string Actions "$bundle/Contents/Info.plist"
plutil -insert CFBundlePackageType -string BNDL "$bundle/Contents/Info.plist"
codesign --force --sign - "$bundle"

# The Share menu and the Services menu, which need no Xcode.
unset DEVELOPER_DIR
for tool in Share Service; do
    swiftc -swift-version 5 -suppress-warnings -o "$(dirname "$bundle")/$tool" "$here/$tool.swift"
done
