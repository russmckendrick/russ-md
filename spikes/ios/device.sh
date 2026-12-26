#!/usr/bin/env bash
# Opens spike 6 in Xcode, to be signed and run on an iPhone. The project is copied to
# target/spike-ios-device first, so that the team chosen in Xcode is not written into the
# repository. A copy that is already there is kept, with its team.
# Needs Xcode, and Rust's aarch64-apple-ios target.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
place="$here/../../target/spike-ios-device"
if [[ ! -d "$place/Spike.xcodeproj" ]]; then
    mkdir -p "$place"
    cp -R "$here/xcode/Spike.xcodeproj" "$place/"
fi
echo "Project: $(cd "$place" && pwd)/Spike.xcodeproj"
if [[ "${1:-}" != "--no-open" ]]; then
    open "$place/Spike.xcodeproj"
fi
