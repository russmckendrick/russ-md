#!/bin/sh
# Prepare the Mac-only inputs for Astro. The release runner has already built
# the app in the release profile, so reuse its compiled dependencies.
set -eu
cd "$(dirname "$0")/.."
case "${1:-debug}" in
    debug) profile=debug; cargo build --locked --example guide ;;
    release) profile=release; cargo build --locked --release --example guide ;;
    # The website workflow only selects this on an exact renderer cache hit.
    cached) profile=release ;;
    *) echo "site-inputs: expected debug, release or cached" >&2; exit 1 ;;
esac
mkdir -p target/site-inputs
node site/export.mjs "target/$profile/examples/guide"
sips -s format png -z 180 180 packaging/AppIcon.icns --out target/site-inputs/apple-touch-icon.png >/dev/null
