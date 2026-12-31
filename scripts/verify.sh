#!/bin/sh
# Checks what scripts/bundle.sh and scripts/dmg.sh made: that Russ.MD.app is put together
# as the app expects, that the programs in it start, and that it is signed the way it should
# be. The Share extension is not started: only macOS can do that, for another app.
#
# Given a disk image, it checks the image, then opens it read-only, without showing it in
# the Finder, and checks the app inside: that is the copy a person receives.
#
# Without --notarised it accepts any signature that verifies, an ad hoc one included, and
# says which kind it found. With it, the app and the image must carry a Developer ID
# signature with a secure timestamp and a stapled notarisation ticket, Gatekeeper must
# accept them, and Apple is asked whether it has notarised them, and the MCP server,
# the command and the Share extension inside the app on their own. That question needs the network.
#
# First, whatever it is given, it checks that the app is built from the patched copies of
# two crates in vendor/, and that each copy holds its patches (vendor/README.md): Cargo
# takes a crate from crates.io instead, with only a warning, when the lock file asks for a
# version that vendor/ does not have.
#
# Every check is run, and the failures are counted at the end. It installs nothing and
# changes nothing: the programs are started only to print their usage and to answer
# one question each, against an empty folder made for the purpose and removed afterwards.
#
# It uses codesign, spctl, hdiutil, plutil, shasum and awk, which are part of macOS, and
# stapler, lipo, otool and git, which come with the Command Line Tools.
#
# Usage: scripts/verify.sh [--notarised] [<Russ.MD.app or its .dmg>]
#   Default: target/bundle/Russ.MD.app

set -eu

start="$PWD"
cd "$(dirname "$0")/.."

identifier="md.russ.RussMD"
server_identifier="md.russ.RussMD.mcp"
command_identifier="md.russ.RussMD.cli"
share_identifier="md.russ.RussMD.Share"
program="russmd"
server="russmd-mcp"
command="russmd-cli"
share="russmd-share"

notarised=0
subject=""

while [ $# -gt 0 ]; do
    case "$1" in
        --notarised) notarised=1 ;;
        --help|-h)
            sed -n '2,23p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        -*)
            echo "verify: $1 is not an option" >&2
            exit 1
            ;;
        *)
            [ -z "$subject" ] || { echo "verify: give one app or one image" >&2; exit 1; }
            # A path as it was typed, from the folder it was typed in.
            case "$1" in
                /*) subject="$1" ;;
                *) subject="$start/$1" ;;
            esac
            ;;
    esac
    shift
done
[ -n "$subject" ] || subject="target/bundle/Russ.MD.app"

failures=0
work=""
mount=""
copies=""

tidy() {
    if [ -n "$mount" ]; then
        hdiutil detach "$mount" -quiet 2>/dev/null || hdiutil detach "$mount" -force -quiet 2>/dev/null || true
        rmdir "$mount" 2>/dev/null || true
    fi
    if [ -n "$work" ]; then
        rm -rf "$work"
    fi
    if [ -n "$copies" ]; then
        rm -rf "$copies"
    fi
}
trap tidy EXIT

ok() {
    echo "verify:   ok      $1"
}

bad() {
    echo "verify:   FAILED  $1"
    failures=$((failures + 1))
}

said() {
    printf '%s\n' "$1" | sed 's/^/verify:             /'
}

# check <what is being checked> <command...>: what the command printed is shown only
# when it fails.
check() {
    what="$1"
    shift
    if printed="$("$@" 2>&1)"; then
        ok "$what"
    else
        bad "$what"
        said "$printed"
    fi
}

# As check, and what the command printed is shown either way, because it is the evidence.
check_showing() {
    what="$1"
    shift
    if printed="$("$@" 2>&1)"; then
        ok "$what"
    else
        bad "$what"
    fi
    said "$printed"
}

# The value of a line "Name=value" in what `codesign -dvv` prints.
field() {
    printf '%s\n' "$2" | sed -n "s/^$1=//p" | head -n 1
}

# What signs one piece of code, and whether that is what it should be.
check_signature() {
    code="$1"
    called="$2"
    wanted_identifier="$3"
    # The entitlements it should have, as JSON. None, unless they are given.
    wanted_entitlements="${4:-}"

    signature="$(codesign -dvv "$code" 2>&1 || true)"

    found="$(field Identifier "$signature")"
    if [ "$found" = "$wanted_identifier" ]; then
        ok "$called is signed as $wanted_identifier"
    else
        bad "$called is signed as \"$found\", not as $wanted_identifier"
    fi

    case "$(printf '%s\n' "$signature" | sed -n 's/.* flags=//p' | head -n 1)" in
        *runtime*) ok "$called has the hardened runtime" ;;
        *) bad "$called does not have the hardened runtime" ;;
    esac

    # The app needs no entitlements (docs/development/release.md), and the Share extension
    # only the sandbox, so any others that appear were not meant.
    entitlements="$(codesign -d --entitlements - --xml "$code" 2>/dev/null || true)"
    if [ -n "$entitlements" ]; then
        entitlements="$(printf '%s' "$entitlements" | plutil -convert json -o - - 2>/dev/null || echo "unreadable")"
    fi
    if [ "$entitlements" != "$wanted_entitlements" ]; then
        bad "$called has the entitlements \"$entitlements\", and it should have \"$wanted_entitlements\""
    elif [ -z "$wanted_entitlements" ]; then
        ok "$called has no entitlements"
    else
        ok "$called has the entitlements $wanted_entitlements, and no others"
    fi

    authority="$(field Authority "$signature")"
    if [ "$notarised" -eq 0 ]; then
        if [ "$(field Signature "$signature")" = "adhoc" ]; then
            echo "verify:           $called is signed ad hoc: for this Mac only"
        else
            echo "verify:           $called is signed by: $authority"
        fi
        return
    fi

    case "$authority" in
        "Developer ID Application: "*) ok "$called is signed with a Developer ID Application certificate" ;;
        *) bad "$called is not signed with a Developer ID Application certificate (found: \"$authority\")" ;;
    esac
    if [ -n "$(field Timestamp "$signature")" ]; then
        ok "$called has a secure timestamp"
    else
        bad "$called has no secure timestamp"
    fi
    team="$(field TeamIdentifier "$signature")"
    case "$team" in
        ""|"not set") bad "$called names no team" ;;
        *)
            if [ -z "$app_team" ]; then
                app_team="$team"
            elif [ "$team" != "$app_team" ]; then
                bad "$called is signed by another team than the app"
            else
                ok "$called is signed by the same team as the app"
            fi
            ;;
    esac
}

check_bundle() {
    app="$1"
    plist="$app/Contents/Info.plist"
    app_team=""

    echo "verify: the app, $app"
    if [ ! -d "$app" ]; then
        bad "it is not there"
        return
    fi

    # How it is put together.
    check "Info.plist is a property list" plutil -lint "$plist"
    for pair in "CFBundleIdentifier=$identifier" "CFBundleExecutable=$program" "CFBundlePackageType=APPL"; do
        key="${pair%%=*}"
        wanted="${pair#*=}"
        found="$(plutil -extract "$key" raw -o - "$plist" 2>/dev/null || true)"
        if [ "$found" = "$wanted" ]; then
            ok "$key is $wanted"
        else
            bad "$key is \"$found\", not $wanted"
        fi
    done

    version="$(plutil -extract CFBundleShortVersionString raw -o - "$plist" 2>/dev/null || true)"
    if [ -n "$version" ]; then
        ok "the version is $version"
    else
        bad "Info.plist gives no version"
    fi

    icon="$(plutil -extract CFBundleIconFile raw -o - "$plist" 2>/dev/null || true)"
    if [ -n "$icon" ] && { [ -f "$app/Contents/Resources/$icon" ] || [ -f "$app/Contents/Resources/$icon.icns" ]; }; then
        ok "the icon Info.plist names is in the bundle"
    else
        bad "the icon Info.plist names, \"$icon\", is not in Contents/Resources"
    fi

    # The entry in the Services menu of other apps, by the message that the app answers
    # (crates/app/src/services.rs).
    service="$(plutil -extract NSServices.0.NSMessage raw -o - "$plist" 2>/dev/null || true)"
    if [ "$service" = "addToToday" ]; then
        ok "Info.plist has the entry in the Services menu"
    else
        bad "Info.plist has no entry for the Services menu"
    fi

    # Russ.MD in the Share menu of other apps (crates/share).
    extension="$app/Contents/PlugIns/Share.appex"
    share_plist="$extension/Contents/Info.plist"
    for pair in "CFBundleIdentifier=$share_identifier" "CFBundleExecutable=$share" "CFBundlePackageType=XPC!" \
        "CFBundleShortVersionString=$version" "NSExtension.NSExtensionPointIdentifier=com.apple.share-services" \
        "NSExtension.NSExtensionPrincipalClass=RussMDShare"; do
        key="${pair%%=*}"
        wanted="${pair#*=}"
        found="$(plutil -extract "$key" raw -o - "$share_plist" 2>/dev/null || true)"
        if [ "$found" = "$wanted" ]; then
            ok "the Share extension's $key is $wanted"
        else
            bad "the Share extension's $key is \"$found\", not $wanted"
        fi
    done
    script="$(plutil -extract NSExtension.NSExtensionAttributes.NSExtensionJavaScriptPreprocessingFile raw -o - "$share_plist" 2>/dev/null || true)"
    if [ -n "$script" ] && [ -s "$extension/Contents/Resources/$script.js" ]; then
        ok "the Share extension has the script it names, $script.js"
    else
        bad "the Share extension names the script \"$script\" and has none of that name"
    fi
    if [ -s "$extension/Contents/Resources/Icon.png" ]; then
        ok "the Share extension has the icon for its box"
    else
        bad "the Share extension has no Contents/Resources/Icon.png"
    fi

    # The licence notices of the crates the programs are built from (scripts/notices.py).
    notices="$app/Contents/Resources/THIRD-PARTY-NOTICES.txt"
    if [ -s "$notices" ] && head -n 1 "$notices" | grep -q "third-party licence notices"; then
        ok "the third-party licence notices are in the bundle"
    else
        bad "Contents/Resources/THIRD-PARTY-NOTICES.txt, the licence notices, is missing or empty"
    fi

    # What the Homebrew cask links beside the command.
    for completion in _russmd russmd.bash russmd.fish; do
        if grep -q russmd "$app/Contents/Resources/completions/$completion" 2>/dev/null; then
            ok "the shell completion $completion is in the bundle"
        else
            bad "Contents/Resources/completions/$completion is missing or empty"
        fi
    done

    # Whether plain http is let through is the user's question and is open
    # (docs/development/release.md): until it is answered, nothing lets it through.
    if plutil -extract NSAppTransportSecurity xml1 -o /dev/null "$plist" 2>/dev/null; then
        bad "Info.plist has an App Transport Security exception, which has not been decided"
    else
        ok "Info.plist has no App Transport Security exception"
    fi

    oldest="$(plutil -extract LSMinimumSystemVersion raw -o - "$plist" 2>/dev/null || true)"
    for built in "$program" "$server" "$command" "$share"; do
        inside="Contents/MacOS/$built"
        [ "$built" != "$share" ] || inside="Contents/PlugIns/Share.appex/$inside"
        file="$app/$inside"
        if [ ! -x "$file" ]; then
            bad "$inside is not there, or cannot be run"
            continue
        fi
        if [ "$(lipo -archs "$file" 2>/dev/null)" = "arm64" ]; then
            ok "$built is built for Apple silicon, and for nothing else"
        else
            bad "$built is built for \"$(lipo -archs "$file" 2>/dev/null)\", not for Apple silicon alone"
        fi
        # A library from anywhere but the system would not be on another Mac.
        foreign="$(otool -L "$file" | awk 'NR > 1 { print $1 }' | grep -v -e '^/usr/lib/' -e '^/System/Library/' || true)"
        if [ -z "$foreign" ]; then
            ok "$built uses only libraries that are part of macOS"
        else
            bad "$built uses libraries that are not part of macOS"
            said "$foreign"
        fi
        # The program must not ask for a newer macOS than the bundle says it runs on.
        needs="$(otool -l "$file" | awk '/LC_BUILD_VERSION/ { seen = 1 } seen && $1 == "minos" { print $2; exit }')"
        if [ -n "$needs" ] && [ -n "$oldest" ] && [ "${needs%%.*}" -le "${oldest%%.*}" ]; then
            ok "$built runs on macOS $needs and later; the bundle asks for $oldest"
        else
            bad "$built needs macOS \"$needs\", and the bundle says it runs on \"$oldest\""
        fi
    done

    # The signatures. The server and the command are checked on their own as well as inside
    # the app, because an AI client starts the one and a person the other on its own.
    check "the app's signature verifies, with everything inside it" \
        codesign --verify --deep --strict --verbose=2 "$app"
    check "the MCP server's signature verifies on its own" \
        codesign --verify --strict --verbose=2 "$app/Contents/MacOS/$server"
    check "the command's signature verifies on its own" \
        codesign --verify --strict --verbose=2 "$app/Contents/MacOS/$command"
    check "the Share extension's signature verifies on its own" \
        codesign --verify --strict --verbose=2 "$extension"
    check_signature "$app" "the app" "$identifier"
    check_signature "$app/Contents/MacOS/$server" "the MCP server" "$server_identifier"
    check_signature "$app/Contents/MacOS/$command" "the command" "$command_identifier"
    check_signature "$extension" "the Share extension" "$share_identifier" \
        '{"com.apple.security.app-sandbox":true}'

    if [ "$notarised" -eq 1 ]; then
        check_showing "a notarisation ticket is stapled to the app" xcrun stapler validate "$app"
        echo "verify:           Gatekeeper on this Mac: $(spctl --status 2>&1 || true)"
        check_showing "Gatekeeper accepts the app" spctl -a -vv -t execute "$app"
        check "Apple has notarised the app" \
            codesign --verify --deep --strict -R=notarized --check-notarization "$app"
        check "Apple has notarised the MCP server on its own" \
            codesign --verify --strict -R=notarized --check-notarization "$app/Contents/MacOS/$server"
        check "Apple has notarised the command on its own" \
            codesign --verify --strict -R=notarized --check-notarization "$app/Contents/MacOS/$command"
        check "Apple has notarised the Share extension on its own" \
            codesign --verify --strict -R=notarized --check-notarization "$extension"
    fi

    # The programs start. The app prints its usage and stops before it opens anything; the
    # server and the command are given an empty notes folder and settings folder of their own.
    check "the app's program starts" "$app/Contents/MacOS/$program" --help
    says="$("$app/Contents/MacOS/$server" --version 2>&1 || true)"
    if [ -n "$version" ] && [ "$says" = "$server $version" ]; then
        ok "the MCP server says it is version $version, as the bundle does"
    else
        bad "the MCP server says \"$says\", and the bundle is version \"$version\""
    fi
    work="$(mktemp -d "${TMPDIR:-/tmp}/russmd-verify.XXXXXX")"
    mkdir "$work/data" "$work/notes"
    hello='{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"verify","version":"1"}}}'
    answer="$(printf '%s\n' "$hello" | "$app/Contents/MacOS/$server" --data-dir "$work/data" --notes "$work/notes" 2>&1 || true)"
    case "$answer" in
        *'"serverInfo"'*'"name":"russmd"'*) ok "the MCP server inside the app answers a client" ;;
        *)
            bad "the MCP server inside the app did not answer a client"
            said "$answer"
            ;;
    esac
    says="$("$app/Contents/MacOS/$command" --version 2>&1 || true)"
    if [ -n "$version" ] && [ "$says" = "$program $version" ]; then
        ok "the command says it is version $version, as the bundle does"
    else
        bad "the command says \"$says\", and the bundle is version \"$version\""
    fi
    # Through a link with another name, as Homebrew has it.
    ln -s "$(cd "$app" && pwd)/Contents/MacOS/$command" "$work/$program"
    says="$("$work/$program" todos --data-dir "$work/data" --notes "$work/notes" 2>&1 || true)"
    if [ "$says" = "Nothing to do" ]; then
        ok "the command inside the app reads a notes folder, through a link"
    else
        bad "the command inside the app did not read a notes folder"
        said "$says"
    fi
    rm -rf "$work"
    work=""
}

check_image() {
    image="$1"
    name="$(basename "$image")"

    echo "verify: the disk image, $image"
    if [ ! -f "$image" ]; then
        bad "it is not there"
        return
    fi

    check "the image is intact" hdiutil verify -quiet "$image"
    if [ -f "$image.sha256" ]; then
        check "the checksum beside it is the image's" \
            sh -c 'cd "$1" && shasum -a 256 -c "$2"' sh "$(dirname "$image")" "$name.sha256"
    else
        echo "verify:           there is no checksum file beside it"
    fi

    signed=0
    if codesign --verify --strict "$image" 2>/dev/null; then
        signed=1
    fi
    # An image is named as the app's only when it is signed; one that is not says so in
    # its name, so that the two cannot be mistaken (scripts/dmg.sh).
    case "$name" in
        *UNSIGNED*)
            if [ "$signed" -eq 1 ] || [ "$notarised" -eq 1 ]; then
                bad "the image is named UNSIGNED, and a signed one was expected"
            else
                ok "the image is not signed, and its name says so"
            fi
            ;;
        *)
            if [ "$signed" -eq 1 ]; then
                ok "the image is signed, and its signature verifies"
            else
                bad "the image is not signed, and its name does not say so"
            fi
            ;;
    esac

    if [ "$notarised" -eq 1 ]; then
        signature="$(codesign -dvv "$image" 2>&1 || true)"
        authority="$(field Authority "$signature")"
        case "$authority" in
            "Developer ID Application: "*) ok "the image is signed with a Developer ID Application certificate" ;;
            *) bad "the image is not signed with a Developer ID Application certificate (found: \"$authority\")" ;;
        esac
        if [ -n "$(field Timestamp "$signature")" ]; then
            ok "the image has a secure timestamp"
        else
            bad "the image has no secure timestamp"
        fi
        check_showing "a notarisation ticket is stapled to the image" xcrun stapler validate "$image"
        check_showing "Gatekeeper accepts the image" \
            spctl -a -vv -t open --context context:primary-signature "$image"
        check "Apple has notarised the image" \
            codesign --verify --strict -R=notarized --check-notarization "$image"
    fi

    # The app as it arrives: inside the image.
    mount="$(mktemp -d "${TMPDIR:-/tmp}/russmd-image.XXXXXX")"
    if hdiutil attach "$image" -readonly -nobrowse -noautoopen -mountpoint "$mount" -quiet; then
        if [ -L "$mount/Applications" ]; then
            ok "the image holds a link to the Applications folder"
        else
            bad "the image holds no link to the Applications folder"
        fi
        check_bundle "$mount/Russ.MD.app"
        hdiutil detach "$mount" -quiet || hdiutil detach "$mount" -force -quiet || true
    else
        bad "the image could not be opened"
    fi
    rmdir "$mount" 2>/dev/null || true
    mount=""
}

# The crates in vendor/ are the ones the lock file builds, and each holds its patches.
check_vendored() {
    # What in Cargo.lock does not come from vendor/: a gpui-base from a registry, or the
    # accesskit_macos that GPUI's macOS platform is built with from a registry. Another
    # accesskit_macos, for a crate the app is not built with, is left alone. A crate built
    # from vendor/ has no source line.
    wrong="$(awk '
        BEGIN { RS = ""; FS = "\n" }
        {
            name = ""; version = ""; source = ""; dependency = ""
            for (i = 1; i <= NF; i++) {
                line = $i
                if (line ~ /^name = /) { name = line; gsub(/^name = "|"$/, "", name) }
                else if (line ~ /^version = /) { version = line; gsub(/^version = "|"$/, "", version) }
                else if (line ~ /^source = /) { source = line; gsub(/^source = "|"$/, "", source) }
                else if (line ~ /^ "accesskit_macos[ "]/) { dependency = line; gsub(/^ "|",?$/, "", dependency) }
            }
            if (name == "gpui-base") {
                gpui_base++
                if (source != "") print "gpui-base " version " comes from " source
            }
            if (name == "accesskit_macos") { from[version] = source; only = version; kits++ }
            if (name == "gpui_platform_macos") wanted = dependency
        }
        END {
            if (!gpui_base) print "there is no gpui-base"
            if (wanted == "") { print "gpui_platform_macos does not depend on accesskit_macos"; exit }
            split(wanted, parts, " ")
            version = (2 in parts) ? parts[2] : (kits == 1 ? only : "")
            if (version == "" || !(version in from)) print "the accesskit_macos that gpui_platform_macos asks for is not there"
            else if (from[version] != "") print "accesskit_macos " version " comes from " from[version]
        }
    ' Cargo.lock 2>&1)" || wrong="Cargo.lock could not be read"
    if [ -z "$wrong" ]; then
        ok "Cargo.lock builds gpui-base and accesskit_macos from vendor/"
    else
        bad "Cargo.lock builds gpui-base and accesskit_macos from vendor/"
        said "$wrong"
        said "scripts/vendor.sh puts the version it asks for in vendor/ (vendor/README.md)"
    fi

    # Each patch is in its copy: on a copy of it, with the line that marks a changed file
    # taken out again, the patches undo cleanly, the last first.
    copies="$(mktemp -d "${TMPDIR:-/tmp}/russmd-vendored.XXXXXX")"
    git -C "$copies" init -q
    for folder in patches/*/; do
        crate="$(basename "$folder")"
        count="$(ls "$folder" | grep -c '\.patch$' || true)"
        what="vendor/$crate holds its $count patches"
        if [ ! -d "vendor/$crate" ]; then
            bad "$what"
            said "vendor/$crate is not there: run scripts/vendor.sh $crate <version>"
            continue
        fi
        cp -R "vendor/$crate" "$copies/$crate"
        grep -rlE '^(//|#) Changed by Russ\.MD: see patches/' "$copies/$crate" | while read -r file; do
            tail -n +2 "$file" > "$file.unmarked" && mv "$file.unmarked" "$file"
        done
        missing=""
        for patch in $(ls "$folder" | grep '\.patch$' | sort -r); do
            if ! git -C "$copies" apply -R --directory="$crate" "$PWD/$folder$patch" 2>/dev/null; then
                missing="$missing $patch"
                break
            fi
        done
        if [ -z "$missing" ]; then
            ok "$what"
        else
            bad "$what"
            said "not in it, or changed since:$missing. Run scripts/vendor.sh $crate with its version (vendor/README.md)"
        fi
    done
    rm -rf "$copies"
    copies=""
}

check_vendored

case "$subject" in
    *.dmg) check_image "$subject" ;;
    *) check_bundle "$subject" ;;
esac

if [ "$failures" -gt 0 ]; then
    echo "verify: $failures of the checks FAILED" >&2
    exit 1
fi
if [ "$notarised" -eq 1 ]; then
    echo "verify: every check passed: signed with a Developer ID, notarised and stapled"
else
    echo "verify: every check passed. This says nothing about notarisation: run it with --notarised for that"
fi
