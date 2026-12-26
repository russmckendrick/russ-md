#!/usr/bin/env bash
# The one build phase of the Xcode project: builds the spike with Cargo and puts the program
# where Xcode expects it, for Xcode to sign. Cargo gets a clean environment, because Xcode's
# points the compiler at the iPhone's SDK, and build scripts run on the Mac.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
case "$PLATFORM_NAME" in
    iphoneos) triple=aarch64-apple-ios ;;
    iphonesimulator) triple=aarch64-apple-ios-sim ;;
    *) echo "error: no Rust target for $PLATFORM_NAME" >&2; exit 1 ;;
esac
arguments=(build -p spike-ios --locked --target "$triple")
profile=debug
if [[ "$CONFIGURATION" == Release ]]; then
    arguments+=(--release)
    profile=release
fi

cd "$here/../.."
env -i HOME="$HOME" PATH="$HOME/.cargo/bin:/usr/bin:/bin:/usr/sbin:/sbin" \
    DEVELOPER_DIR="$DEVELOPER_DIR" \
    IPHONEOS_DEPLOYMENT_TARGET="$IPHONEOS_DEPLOYMENT_TARGET" \
    cargo "${arguments[@]}"
mkdir -p "$(dirname "$TARGET_BUILD_DIR/$EXECUTABLE_PATH")"
cp "$here/../../../target/$triple/$profile/spike-ios" "$TARGET_BUILD_DIR/$EXECUTABLE_PATH"
