#!/usr/bin/env bash
# Builds spike 6 for the iOS simulator and prints where the bundle is. Writes only under target/.
# Needs Xcode, and Rust's aarch64-apple-ios-sim target. Extra arguments go to Cargo.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
target="$here/../../target"
profile=debug
for argument in "$@"; do
    if [[ "$argument" == "--release" ]]; then profile=release; fi
done

export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
export IPHONEOS_DEPLOYMENT_TARGET=16.0
cd "$here/.."
cargo build -p spike-ios --target aarch64-apple-ios-sim "$@"

app="$target/spike-ios/SpikeIos.app"
mkdir -p "$app"
cp "$target/aarch64-apple-ios-sim/$profile/spike-ios" "$app/spike-ios"
cp "$here/Info.plist" "$app/Info.plist"
codesign --force --sign - "$app"
echo "Built $(cd "$app" && pwd)"
