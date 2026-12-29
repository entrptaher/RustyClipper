# Shared by the explicitly invoked distribution tools, never by local builds.
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
export LC_ALL=C
umask 077

fail() {
    printf '%s\n' "$*" >&2
    exit 1
}

bundle_path() {
    case "$1" in
        *.app) ;;
        *) fail "Expected the path of a local .app bundle." ;;
    esac
    [ -d "$1" ] && [ ! -L "$1" ] || fail "Expected a directory, not a symlink."
    (cd -P -- "$1" && pwd -P)
}

plist_value() {
    plutil -extract "$2" raw -o - "$1/Contents/Info.plist"
}

check_layout() {
    links=$(find "$1" -type l -print -quit) || fail "Cannot inspect bundle."
    [ -z "$links" ] || fail "Unexpected symlink inside BloodyClipper."
    [ "$(plist_value "$1" CFBundleIdentifier)" = app.bloodyclipper ] || fail "Wrong bundle identifier."
    [ "$(plist_value "$1" CFBundleExecutable)" = bloodyclipper ] || fail "Wrong executable."
    [ "$(plist_value "$1" CFBundlePackageType)" = APPL ] || fail "Expected an application."
    [ -x "$1/Contents/MacOS/bloodyclipper" ] && [ -x "$1/Contents/Helpers/MediaWorker" ] ||
        fail "Missing BloodyClipper executable or media worker."
    build=$(plist_value "$1" CFBundleVersion) || fail "Build number missing."
    case "$build" in
        ''|0*|*[!0-9]*|??????????*) fail "Expected a positive integer build number of at most nine digits." ;;
    esac
}

require_team() {
    printf '%s\n' "$1" | grep -Eq '^[A-Z0-9]{10}$' && [ "${#1}" -eq 10 ] ||
        fail "A Developer ID team is required. Ad hoc builds are local-only."
}

verify_code() {
    require_team "$2"
    # Both the main app and the independently executable helper must have
    # Apple-issued Developer ID Application certificates for the pinned team.
    policy="anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = \"$2\""
    codesign --verify --deep --strict "$1"
    codesign --verify --strict -R "=identifier \"app.bloodyclipper\" and $policy" "$1"
    codesign --verify --strict -R "=identifier \"app.bloodyclipper.media\" and $policy" "$1/Contents/Helpers/MediaWorker"
}

verify_release() {
    verify_code "$1" "$2"
    xcrun stapler validate "$1"
    spctl --assess --type execute --ignore-cache --no-cache "$1"
}
