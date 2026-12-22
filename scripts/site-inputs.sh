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
# The diagram editor of the tools page, and the notices of the crates in it. The cache has both.
if [ "${1:-debug}" != cached ]; then
    wasm=wasm32-unknown-unknown
    if command -v rustup >/dev/null; then rustup target add "$wasm" 2>/dev/null; fi
    cargo build --locked -p russmd-web --profile web --target "$wasm"
    cp "target/$wasm/web/russmd_web.wasm" target/site-inputs/editor.wasm
    python3 -I scripts/notices.py --website --out target/site-inputs/editor-licences.txt
fi
for file in editor.wasm editor-licences.txt; do
    [ -s "target/site-inputs/$file" ] || { echo "site-inputs: $file is missing" >&2; exit 1; }
done
node site/export.mjs "target/$profile/examples/guide"
sips -s format png -z 180 180 packaging/AppIcon.icns --out target/site-inputs/apple-touch-icon.png >/dev/null
