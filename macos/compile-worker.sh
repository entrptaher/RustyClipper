#!/bin/sh
set -eu
export MACOSX_DEPLOYMENT_TARGET=15.0
export PATH="/usr/bin:/bin:$PATH"
output="$1"
cache="$2"
prefix=${WEBP_PREFIX:-/opt/homebrew/opt/webp}
set -- -target "$(uname -m)-apple-macosx$MACOSX_DEPLOYMENT_TARGET" -Osize -parse-as-library -module-cache-path "$cache" macos/MediaWorker.swift -o "$output"
if [ -f "$prefix/lib/libwebp.a" ] && [ -f "$prefix/lib/libwebpmux.a" ] && [ -f "$prefix/lib/libsharpyuv.a" ]; then
  mkdir -p "$cache"
  # A concurrent app or test build can still be reading this header's PCH.
  if [ ! -s "$cache/WebP.h" ]; then
    printf '%s\n' '#include <webp/encode.h>' '#include <webp/mux.h>' > "$cache/WebP.h"
  fi
  set -- "$@" -D HAS_WEBP -I "$prefix/include" -import-objc-header "$cache/WebP.h" \
    "$prefix/lib/libwebpmux.a" "$prefix/lib/libwebp.a" "$prefix/lib/libsharpyuv.a"
fi
swiftc "$@"
