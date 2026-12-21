#!/bin/sh
# Puts together the website at russ.md in target/site, and with "deploy" publishes it.
#
# Stage Astro and Wrangler under target. Only deploy uses the Wrangler login.
# Usage: scripts/site.sh           put the site together in target/site
#        scripts/site.sh deploy    then publish it to russ.md

set -eu

cd "$(dirname "$0")/.."
out=target/site
tools=target/site-build

mkdir -p "$tools"
curl -fsSL 'https://api.github.com/repos/russmckendrick/russ-md/releases?per_page=100' -o target/releases.json
rm -rf "$tools/src" "$tools/public"
cp -R site/src site/public "$tools/"
cp assets/brand/website/wordmark.svg "$tools/src/"
cp site/package.json site/pnpm-lock.yaml site/pnpm-workspace.yaml site/wrangler.jsonc site/worker.mjs site/astro.config.mjs "$tools/"
(cd "$tools" && pnpm install --frozen-lockfile --prefer-offline --store-dir ../guide-store)
node scripts/screenshots.mjs
cargo build --locked --example guide
assets="$tools/public"
mkdir -p "$assets/images" "$assets/icons"
node site/render.mjs
cp assets/brand/icon/icon-default.svg assets/brand/icon/icon-dark.svg "$assets/icons/"
# The about page draws with the website artwork, as it is in assets/brand/website.
cp docs/images/*.png assets/brand/website/*.svg "$assets/images/"
cp target/screenshots/today-*.png target/screenshots/diagram-*.png "$assets/images/"
# The notebooks without the icon's tile: the tile, its clip and its edge are left out, and
# the drawing is cropped to the notebook, its ribbon and its shadow.
for f in assets/brand/icon/accents/*.svg; do
    sed -e 's|viewBox="0 0 1024 1024" width="1024" height="1024"|viewBox="270 170 484 724"|' \
        -e 's|app icon, \(.*\) appearance|notebook, \1 appearance|' \
        -e '/<clipPath id="tile">/d' \
        -e '/<rect id="background"/d' \
        -e 's|<g clip-path="url(#tile)">|<g>|' \
        -e '/stroke-width="2"\/>/d' \
        "$f" > "$assets/icons/$(basename "$f")"
done
sips -s format png -z 180 180 packaging/AppIcon.icns --out "$assets/apple-touch-icon.png" >/dev/null
(cd "$tools" && ASTRO_TELEMETRY_DISABLED=1 ./node_modules/.bin/astro build)
rm -rf "$out"
mv "$tools/dist" "$out"
node --test site/worker.test.mjs site/build.test.mjs
echo "site: put together in $out"

case "${1:-}" in
    "") ;;
    deploy)
        (cd "$tools" && WRANGLER_HIDE_BANNER=true ./node_modules/.bin/wrangler deploy --config wrangler.jsonc)
        ;;
    *) echo "site: unknown command '$1'" >&2; exit 1 ;;
esac
