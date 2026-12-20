#!/bin/sh
# Builds the website at russ.md into target/site, and with "deploy" publishes it.
#
# The pages are made from the user guide (docs/guide), the release notes of each tagged
# version (docs/releases) and the home page (site/pages). The tools, pinned in
# site/package.json, are installed under target/site-build, so this writes only under
# target/.
#
# Deploying replaces what russ.md serves. It uses the Wrangler login already on this Mac
# and handles no secret itself.
#
# Usage: scripts/site.sh           build into target/site
#        scripts/site.sh deploy    build, then publish to russ.md

set -eu

cd "$(dirname "$0")/.."
tools=target/site-build

mkdir -p "$tools"
cp site/package.json site/pnpm-lock.yaml site/pnpm-workspace.yaml site/build.mjs site/wrangler.jsonc "$tools/"
(cd "$tools" && pnpm install --frozen-lockfile --silent)
node "$tools/build.mjs" "$(pwd)"

case "${1:-}" in
    "") ;;
    deploy)
        (cd "$tools" && WRANGLER_HIDE_BANNER=true ./node_modules/.bin/wrangler deploy --config wrangler.jsonc)
        ;;
    *) echo "site: unknown command '$1'" >&2; exit 1 ;;
esac
