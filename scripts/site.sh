#!/bin/sh
# Puts together the website at russ.md in target/site, and with "deploy" publishes it.
#
# The site is a home page and an about page, in site/static, with the notebooks from the icons in assets/brand and the
# version of the latest release, read from GitHub each time this runs. Wrangler,
# pinned in site/package.json, is installed under target/site-build, so this writes only
# under target/. Deploying uses the Wrangler login already on this Mac.
#
# Usage: scripts/site.sh           put the site together in target/site
#        scripts/site.sh deploy    then publish it to russ.md

set -eu

cd "$(dirname "$0")/.."
out=target/site
tools=target/site-build

# Fallback for previews and GitHub outages. The latest published release, such as 0.0.2
version=$(curl -fsSL https://api.github.com/repos/russmckendrick/russ-md/releases/latest \
    | sed -n 's/.*"tag_name": *"v\([0-9][0-9.]*\)".*/\1/p')
if [ -z "$version" ]; then
    echo "site: could not read the latest release from GitHub" >&2
    exit 1
fi

rm -rf "$out"
mkdir -p "$out/icons"
cp site/static/* site/static/_headers site/static/_redirects "$out/"
sed "s/{{version}}/$version/g" site/static/index.html > "$out/index.html"
cp assets/brand/icon/icon-default.svg assets/brand/icon/icon-dark.svg "$out/icons/"
# The about page draws with the website artwork, as it is in assets/brand/website.
mkdir -p "$out/images"
cp assets/brand/website/*.svg "$out/images/"
# The notebooks without the icon's tile: the tile, its clip and its edge are left out, and
# the drawing is cropped to the notebook, its ribbon and its shadow.
for f in assets/brand/icon/accents/*.svg; do
    sed -e 's|viewBox="0 0 1024 1024" width="1024" height="1024"|viewBox="270 170 484 724"|' \
        -e 's|app icon, \(.*\) appearance|notebook, \1 appearance|' \
        -e '/<clipPath id="tile">/d' \
        -e '/<rect id="background"/d' \
        -e 's|<g clip-path="url(#tile)">|<g>|' \
        -e '/stroke-width="2"\/>/d' \
        "$f" > "$out/icons/$(basename "$f")"
done
sips -s format png -z 180 180 packaging/AppIcon.icns --out "$out/apple-touch-icon.png" >/dev/null
echo "site: put together in $out, for version $version"

case "${1:-}" in
    "") ;;
    deploy)
        mkdir -p "$tools"
	cp site/package.json site/pnpm-lock.yaml site/pnpm-workspace.yaml site/wrangler.jsonc site/worker.mjs "$tools/"
        (cd "$tools" && pnpm install --frozen-lockfile --silent)
        (cd "$tools" && WRANGLER_HIDE_BANNER=true ./node_modules/.bin/wrangler deploy --config wrangler.jsonc)
        ;;
    *) echo "site: unknown command '$1'" >&2; exit 1 ;;
esac
