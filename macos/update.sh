#!/bin/sh
# Local files only. The application never calls this script automatically.
set -eu
script_dir=$(CDPATH='' cd -P -- "$(dirname "$0")" && pwd)
. "$script_dir/release-common.sh"
usage() {
    printf '%s\n' 'Usage: sh macos/update.sh --check|--apply|--rollback INSTALLED.app CANDIDATE.app' \
        'Both bundles must be notarized Developer ID releases from the same team.' \
        'No download or launch is performed. Quit BloodyClipper before applying an update.'
}
mode=${1:-}
case "$mode" in
    --help|-h) usage; exit 0 ;;
    --check|--apply|--rollback) [ "$#" -eq 3 ] || fail "Expected installed and candidate app paths." ;;
    *) usage >&2; exit 2 ;;
esac
current=$(bundle_path "$2")
candidate=$(bundle_path "$3")
case "$current/" in "$candidate/"*) fail "Choose independent bundles." ;; esac
case "$candidate/" in "$current/"*) fail "Choose independent bundles." ;; esac

check_layout "$current"
old=$build
identity=$(stat -f '%d:%i' "$current")
check_layout "$candidate"
new=$build
if [ "$mode" = --rollback ]; then
    [ "$new" -lt "$old" ] || fail "Rollback needs a previous build."
else
    [ "$new" -gt "$old" ] || fail "Updates must have a higher build number."
fi
# Never learn trust from the downloaded file. Reject an unsigned or ad hoc
# installation rather than trusting any Developer ID sent by a download.
team=$(codesign --display -vv "$current" 2>&1 | sed -n 's/^TeamIdentifier=//p')
require_team "$team"
verify_release "$current" "$team"
verify_release "$candidate" "$team"
printf 'Verified BloodyClipper build %s → %s for team %s.\n' "$old" "$new" "$team"
[ "$mode" != --check ] || exit 0

# Prepare a private sibling on the same volume. No source is overwritten.
# If the swap fails neither bundle changes. On success the staging path now
# contains the previous release, even if the script is interrupted.
backup=$(mktemp -d "$(dirname "$current")/.BloodyClipper-backup-$old.XXXXXX")
staged="$backup/BloodyClipper.app"
ditto "$candidate" "$staged"
check_layout "$staged"
[ "$build" = "$new" ] || fail "Candidate build changed while staging."
verify_release "$staged" "$team"
printf 'Prior release will be preserved at %s\n' "$staged"
xcrun swift "$script_dir/SwapBundles.swift" "$current" "$staged" "$identity"
printf 'Installed build %s. Prior build %s retained at %s\n' "$new" "$old" "$staged"
