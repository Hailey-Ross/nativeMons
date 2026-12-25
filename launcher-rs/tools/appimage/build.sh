#!/bin/sh
# Packs the Linux package folder (the zip's nativeMons/) into an AppImage, with appimagetool and its runtime pinned.
# Usage: build.sh <package folder> <out.AppImage> <work folder>
set -eu
TOOL_VERSION=1.9.1
TOOL_SHA256=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
RUNTIME_VERSION=20251108
RUNTIME_SHA256=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

[ $# -eq 3 ] || { echo "usage: $0 <package folder> <out.AppImage> <work folder>" >&2; exit 2; }
pkg=$(cd "$1" && pwd) out=$2 work=$3
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../.." && pwd)
[ -x "$pkg/NativeMonsLauncher" ] && [ -f "$pkg/version.txt" ] || { echo "not a Linux package: $pkg" >&2; exit 1; }

mkdir -p "$work"
work=$(cd "$work" && pwd)
rm -rf "$work/AppDir"
fetch() {
    curl -fsSL -o "$work/$1" "$2"
    echo "$3  $work/$1" | sha256sum -c -
}
fetch appimagetool "https://github.com/AppImage/appimagetool/releases/download/$TOOL_VERSION/appimagetool-x86_64.AppImage" "$TOOL_SHA256"
fetch runtime "https://github.com/AppImage/type2-runtime/releases/download/$RUNTIME_VERSION/runtime-x86_64" "$RUNTIME_SHA256"
chmod +x "$work/appimagetool"

app="$work/AppDir"
mkdir -p "$app"
# The package at the top, laid out as in the zips (recomplauncher.json beside the launcher).
# Hard links when the package is on the same disk, a copy otherwise.
cp -al "$pkg/." "$app/" 2>/dev/null || { rm -rf "$app"; mkdir -p "$app"; cp -a "$pkg/." "$app/"; }
cp "$here/AppRun" "$app/AppRun" && chmod +x "$app/AppRun"
cp "$here/nativemons.desktop" "$app/nativemons.desktop"
cp "$repo/assets/logo.png" "$app/nativemons.png"
ln -s nativemons.png "$app/.DirIcon"

ARCH=x86_64 TMPDIR="$work" "$work/appimagetool" --appimage-extract-and-run --no-appstream --runtime-file "$work/runtime" "$app" "$out"
rm -rf "$app" "$work/appimagetool" "$work/runtime"
ls -l "$out" && sha256sum "$out"
