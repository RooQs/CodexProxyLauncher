#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(cat VERSION)
if [[ -n "${RELEASE_TAG:-}" && "$RELEASE_TAG" != "v$version" ]]; then
  echo "Tag must be v$version (see VERSION)" >&2
  exit 2
fi
case "${1:-}" in
  "") bash source/build.sh ;;
  --no-build) test -d build/CodexProxyLauncher.app ;;
  *) echo 'Usage: bash scripts/package.sh [--no-build]' >&2; exit 2 ;;
esac
app=CodexProxyLauncher
arch=${TARGET_ARCH:-$(uname -m)}
file="$app-$arch.dmg"
mkdir -p dist
tmp=$(mktemp -d)
mountpoint="$tmp/verify"
mounted=0
cleanup() {
  if [[ "$mounted" == 1 ]]; then hdiutil detach "$mountpoint" -quiet || return; fi
  rm -rf "$tmp"
}
trap cleanup EXIT
mkdir "$tmp/stage" "$mountpoint"
ditto --noextattr --noqtn "build/$app.app" "$tmp/stage/$app.app"
ln -s /Applications "$tmp/stage/Applications"
hdiutil create -volname "$app" -srcfolder "$tmp/stage" -format UDZO -fs HFS+ "$tmp/$file"
hdiutil verify "$tmp/$file"
hdiutil attach -readonly -nobrowse -noautoopen -mountpoint "$mountpoint" -quiet "$tmp/$file"
mounted=1
bundle="$mountpoint/$app.app"
test "$(readlink "$mountpoint/Applications")" = /Applications
test "$(plutil -extract CFBundleShortVersionString raw "$bundle/Contents/Info.plist")" = "$version"
for exe in "$app" codex-proxy; do
  test -x "$bundle/Contents/MacOS/$exe"
  lipo "$bundle/Contents/MacOS/$exe" -verify_arch "$arch"
done
codesign --verify --deep --strict "$bundle"
hdiutil detach "$mountpoint" -quiet
mounted=0
mv "$tmp/$file" "dist/$file"
(cd dist && shasum -a 256 "$file" > "$file.sha256" && shasum -a 256 -c "$file.sha256")
