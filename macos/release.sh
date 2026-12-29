#!/bin/sh
# Run package.sh first. Nothing is uploaded without --notarize.
set -eu
script_dir=$(CDPATH='' cd -P -- "$(dirname "$0")" && pwd)
. "$script_dir/release-common.sh"
usage() {
    printf '%s\n' 'Usage: sh macos/release.sh --notarize [path/to/BloodyClipper.app]' \
        'Uses BLOODYCLIPPER_SIGN_IDENTITY, BLOODYCLIPPER_TEAM_ID and BLOODYCLIPPER_NOTARY_PROFILE.' \
        'This signs a copy, uploads its ZIP to Apple and waits for notarization.'
}

case "${1:-}" in
    --help|-h) usage; exit 0 ;;
    --notarize) [ "$#" -le 2 ] || fail "Unexpected arguments." ;;
    *) usage >&2; exit 2 ;;
esac
identity=${BLOODYCLIPPER_SIGN_IDENTITY:-}
team=${BLOODYCLIPPER_TEAM_ID:-}
profile=${BLOODYCLIPPER_NOTARY_PROFILE:-}
case "$identity" in
    'Developer ID Application: '*) ;;
    *) fail "Set BLOODYCLIPPER_SIGN_IDENTITY to a Developer ID Application certificate name." ;;
esac
require_team "$team"
[ -n "$profile" ] || fail "Set BLOODYCLIPPER_NOTARY_PROFILE to an existing notarytool keychain profile name."

source_app=$(bundle_path "${2:-${CARGO_TARGET_DIR:-$script_dir/../target}/BloodyClipper.app}")
check_layout "$source_app"
codesign --verify --deep --strict "$source_app"
release=$(mktemp -d "$(dirname "$source_app")/BloodyClipper-$build.XXXXXX")
dest="$release/BloodyClipper.app"
printf 'Staging release in %s\n' "$release"
ditto "$source_app" "$dest"
check_layout "$dest"
codesign --force --sign "$identity" --identifier app.bloodyclipper.media --timestamp --options runtime \
    "$dest/Contents/Helpers/MediaWorker"
codesign --force --sign "$identity" --timestamp --options runtime "$dest"
verify_code "$dest" "$team"

# Only submit the copied application. Keep the response separate from the
# final archive, which must contain the stapled ticket.
submission="$release/submission.zip"
ditto -c -k --keepParent "$dest" "$submission"
xcrun notarytool submit "$submission" --keychain-profile "$profile" --wait \
    --output-format plist > "$release/notarization.plist"
[ "$(plutil -extract status raw -o - "$release/notarization.plist")" = Accepted ] ||
    fail "Notarization was not accepted. Inspect notarization.plist before retrying."
xcrun stapler staple "$dest"
verify_release "$dest" "$team"
archive="$release/BloodyClipper-$build.zip"
ditto -c -k --keepParent "$dest" "$archive"
(cd "$release" && shasum -a 256 "BloodyClipper-$build.zip" > "BloodyClipper-$build.zip.sha256")
printf 'Ready to distribute %s\n' "$archive"
