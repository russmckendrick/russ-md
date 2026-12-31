#!/bin/sh
# Assembles Russ.MD.app from built programs, and signs it.
#
# GPUI has no bundler, so the bundle is put together here: Contents/Info.plist from
# packaging/Info.plist with the workspace's version written into it, the icon, the app's
# program `russmd`, and the MCP server `russmd-mcp` beside it in Contents/MacOS, which is
# where the app looks for it (core::clients::Server::beside), wherever the app is moved.
# The command, `russmd-cli`, is there too, and the Homebrew cask links it as `russmd`.
# Contents/Resources holds the icon, the command's shell completions and
# THIRD-PARTY-NOTICES.txt, the licence notices of every crate the four programs are built
# from, written from Cargo.lock by scripts/notices.py, which stops the bundle if a crate is
# under a licence the app may not use.
#
# Contents/PlugIns/Share.appex is Russ.MD in the Share menu of other apps (crates/share), a
# bundle of its own with packaging/Share-Info.plist and its program `russmd-share`.
#
# With no --identity the bundle is signed ad hoc, for trying on this Mac only. With one,
# it is signed with that Developer ID Application identity and a secure timestamp, which
# is what the release workflow does. Either way every program gets the hardened runtime.
# The Share extension alone has an entitlement, packaging/Share.entitlements: macOS runs an
# extension only in a sandbox. The rest need none (docs/development/release.md says why).
#
# Everything it uses is part of macOS or of the Command Line Tools, Python included. It
# writes only under target/, and never installs anything.
#
# Usage: scripts/bundle.sh [options]
#   --bin-dir <folder>    Use the four programs already built in this folder.
#                         Without it, a release build is made first.
#   --out <folder>        Where to put Russ.MD.app. Under target/. Default: target/bundle
#   --identity <name>     A Developer ID Application identity to sign with, as codesign
#                         takes it: its name or its SHA-1 hash. Default: ad hoc.
#   --keychain <file>     The keychain that holds that identity, if not a default one.

set -eu

cd "$(dirname "$0")/.."

app_name="Russ.MD"
program="russmd"
server="russmd-mcp"
command="russmd-cli"
share="russmd-share"
# The other programs' identifiers in their signatures. The app's own comes from its
# Info.plist.
server_identifier="md.russ.RussMD.mcp"
command_identifier="md.russ.RussMD.cli"

bin_dir=""
out="target/bundle"
identity="-"
keychain=""

fail() {
    echo "bundle: $1" >&2
    exit 1
}

while [ $# -gt 0 ]; do
    case "$1" in
        --bin-dir|--out|--identity|--keychain)
            [ $# -ge 2 ] || fail "$1 needs a value"
            case "$1" in
                --bin-dir) bin_dir="$2" ;;
                --out) out="$2" ;;
                --identity) identity="$2" ;;
                --keychain) keychain="$2" ;;
            esac
            shift 2
            ;;
        --help|-h)
            sed -n '2,31p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *) fail "$1 is not an option" ;;
    esac
done

# The bundle is only ever made under target/, so that a slip cannot put one in
# /Applications or anywhere else that matters.
case "$out" in
    target/*) ;;
    *) fail "the output folder must be under target/" ;;
esac
case "$out" in
    *..*) fail "the output folder must be under target/" ;;
esac

# The licence notices, made before anything is built, so that a crate under a licence
# the app may not use stops the bundle at once.
notices="target/notices/THIRD-PARTY-NOTICES.txt"
command -v python3 > /dev/null || fail "python3, which comes with the Command Line Tools, is needed for the licence notices"
python3 -I scripts/notices.py --out "$notices" || fail "the licence notices could not be written"

if [ -z "$bin_dir" ]; then
    cargo build --release --locked -p russmd-app -p russmd-mcp -p russmd-cli -p russmd-share
    bin_dir="${CARGO_TARGET_DIR:-target}/release"
fi
for built in "$program" "$server" "$command" "$share"; do
    [ -f "$bin_dir/$built" ] || fail "$bin_dir/$built is not there"
    # Apple silicon only (docs/development/release.md).
    case "$(file -b "$bin_dir/$built")" in
        *arm64*) ;;
        *) fail "$bin_dir/$built is not built for Apple silicon" ;;
    esac
done

# The workspace's version, which every crate shares: "…#russmd-app@0.0.0".
version="$(cargo pkgid -p russmd-app | sed 's/.*[#@]//')"
[ -n "$version" ] || fail "could not read the workspace's version"

app="$out/$app_name.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/completions"

cp "$bin_dir/$program" "$app/Contents/MacOS/$program"
cp "$bin_dir/$server" "$app/Contents/MacOS/$server"
cp "$bin_dir/$command" "$app/Contents/MacOS/$command"
chmod 755 "$app/Contents/MacOS/$program" "$app/Contents/MacOS/$server" "$app/Contents/MacOS/$command"
cp packaging/AppIcon.icns "$app/Contents/Resources/AppIcon.icns"
cp "$notices" "$app/Contents/Resources/THIRD-PARTY-NOTICES.txt"

# Homebrew links these for the command. Zsh and fish find a completion by its file's name.
completions="$app/Contents/Resources/completions"
"$bin_dir/$command" completions zsh > "$completions/_russmd"
"$bin_dir/$command" completions bash > "$completions/russmd.bash"
"$bin_dir/$command" completions fish > "$completions/russmd.fish"

plist="$app/Contents/Info.plist"
cp packaging/Info.plist "$plist"
plutil -replace CFBundleShortVersionString -string "$version" "$plist"
plutil -replace CFBundleVersion -string "$version" "$plist"
plutil -lint "$plist" > /dev/null || fail "$plist is not a valid property list"

# The extension, which has the app's version.
extension="$app/Contents/PlugIns/Share.appex"
mkdir -p "$extension/Contents/MacOS"
cp "$bin_dir/$share" "$extension/Contents/MacOS/$share"
chmod 755 "$extension/Contents/MacOS/$share"
# The icon at the top of its box, small. It is sandboxed and shows only what is in its own bundle.
mkdir -p "$extension/Contents/Resources"
sips -s format png -z 64 64 packaging/AppIcon.icns --out "$extension/Contents/Resources/Icon.png" > /dev/null \
    || fail "the icon of the Share extension was not made"
# What Safari runs in the page that is shared, to learn its title.
cp packaging/SharePage.js "$extension/Contents/Resources/SharePage.js"
share_plist="$extension/Contents/Info.plist"
cp packaging/Share-Info.plist "$share_plist"
plutil -replace CFBundleShortVersionString -string "$version" "$share_plist"
plutil -replace CFBundleVersion -string "$version" "$share_plist"
plutil -lint "$share_plist" > /dev/null || fail "$share_plist is not a valid property list"

# Sign from the inside out: the server, the command and the extension first, then the bundle. Signing the bundle signs
# its own program, `russmd`, because a bundle's signature is its main program's, and
# seals Info.plist and the icon with it. `--deep` is not used: it is not how nested code
# is meant to be signed.
if [ "$identity" = "-" ]; then
    # An ad hoc signature cannot carry a secure timestamp.
    stamp="--timestamp=none"
    kind="ad hoc"
else
    stamp="--timestamp"
    kind="$identity"
fi
sign() {
    if [ -n "$keychain" ]; then
        codesign --force --options runtime "$stamp" --keychain "$keychain" --sign "$identity" "$@"
    else
        codesign --force --options runtime "$stamp" --sign "$identity" "$@"
    fi
}
sign --identifier "$server_identifier" "$app/Contents/MacOS/$server"
sign --identifier "$command_identifier" "$app/Contents/MacOS/$command"
sign --entitlements packaging/Share.entitlements "$extension"
sign "$app"

codesign --verify --deep --strict "$app" || fail "the signature of $app does not verify"

echo "bundle: $app"
echo "bundle: version $version, signed: $kind"
