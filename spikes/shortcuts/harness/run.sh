#!/usr/bin/env bash
# Runs one of the tests, or all of them.
set -euo pipefail
export DEVELOPER_DIR="${XCODE:-/Applications/Xcode.app/Contents/Developer}"
bundle="$(cd "$(dirname "$0")/../../../target" && pwd)/spike-shortcuts/Actions.xctest"
xcrun xctest ${1:+-XCTest "Actions.Actions/$1"} "$bundle"
