#!/bin/sh
# Puts together the website at russ.md in target/site, and with "deploy" publishes it.
#
# Stage Astro and Wrangler under target. Only deploy uses the Wrangler login.
# Usage: scripts/site.sh           put the site together in target/site
#        scripts/site.sh deploy    then publish it to russ.md
#        scripts/site.sh release VERSION   build on Linux from the release artefact

set -eu

cd "$(dirname "$0")/.."
out=target/site
tools=target/site-build

mkdir -p "$tools"
mode=${1:-local}
case "$mode" in
    local|deploy)
        curl -fsSL 'https://api.github.com/repos/russmckendrick/russ-md/releases?per_page=100' -o target/releases.json
        node scripts/screenshots.mjs
        scripts/site-inputs.sh
        ;;
    release)
        : "${2:?site: the published version is required}"
        # The release job supplies the rendered notes, icon and GitHub metadata.
        # Use the screenshots reviewed and committed before tagging.
        ;;
    *) echo "site: unknown command '$mode'" >&2; exit 1 ;;
esac
rm -rf "$tools/src" "$tools/public"
cp -R site/src site/public "$tools/"
cp assets/brand/website/wordmark.svg "$tools/src/"
cp target/site-inputs/editor.wasm "$tools/src/tools/"
cp site/package.json site/pnpm-lock.yaml site/pnpm-workspace.yaml site/wrangler.jsonc site/worker.mjs site/astro.config.mjs "$tools/"
(cd "$tools" && pnpm install --frozen-lockfile --prefer-offline --store-dir ../guide-store)
assets="$tools/public"
mkdir -p "$assets/images" "$assets/icons"
node site/render.mjs "${2:-}"
cp assets/brand/icon/icon-default.svg assets/brand/icon/icon-dark.svg "$assets/icons/"
# The about page draws with the website artwork, as it is in assets/brand/website.
cp docs/images/*.png docs/images/*.svg docs/images/*.mp4 assets/brand/website/*.svg "$assets/images/"
if [ "$mode" != release ]; then
    cp target/screenshots/*.png "$assets/images/"
fi
# The notebooks without the icon's tile: the tile, its clip and its edge are left out, and
# the drawing is cropped to the notebook, its ribbon and its shadow.
for f in assets/brand/icon/accents/*.svg; do
    sed -e 's|viewBox="0 0 1024 1024" width="1024" height="1024"|viewBox="180 105 666 812"|' \
        -e 's|app icon, \(.*\) appearance|notebook, \1 appearance|' \
        -e '/<clipPath id="tile">/d' \
        -e '/<path id="background"/d' \
        -e 's|<g clip-path="url(#tile)">|<g>|' \
        -e '/id="edge"/d' \
        "$f" > "$assets/icons/$(basename "$f")"
done
cp target/site-inputs/apple-touch-icon.png "$assets/"
# The tools at /tools are built with these, and their licences ask for the notices to go with them.
for name in marked pele js-yaml smol-toml read-excel-file fflate saxen unzipper-esm worker-f; do
    printf '%s\n\n' "$name"
    cat "$tools"/node_modules/.pnpm/"$name"@*/node_modules/"$name"/LICENSE*
    printf '\n\n'
done > "$assets/tools-licences.txt"
cat target/site-inputs/editor-licences.txt >> "$assets/tools-licences.txt"
(cd "$tools" && ASTRO_TELEMETRY_DISABLED=1 ./node_modules/.bin/astro build)
rm -rf "$out"
mv "$tools/dist" "$out"
if [ "$mode" != release ]; then
    node --test site/worker.test.mjs site/build.test.mjs site/tools.test.mjs
fi
echo "site: put together in $out"

if [ "$mode" = deploy ]; then
    (cd "$tools" && WRANGLER_HIDE_BANNER=true ./node_modules/.bin/wrangler deploy --config wrangler.jsonc)
fi
