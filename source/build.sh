#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
if ! command -v rustc >/dev/null; then export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH"; fi
version=$(cat ../VERSION)
[[ "$version" =~ ^[0-9]+[.][0-9]+([.][0-9]+)?$ ]] || exit 2
export MACOSX_DEPLOYMENT_TARGET=13.0
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
host=$(uname -m)
target=${TARGET_ARCH:-$host}
case "$target" in
  arm64) triple=aarch64-apple-darwin ;;
  x86_64) triple=x86_64-apple-darwin ;;
  *) echo "Unsupported architecture: $target" >&2; exit 2 ;;
esac
libs=(-l framework=Cocoa -l framework=QuartzCore -l framework=ServiceManagement -l framework=Security -l curl)
# Run tests and the icon generator on the host, even for cross builds.
clang -fobjc-arc -fblocks -arch "$host" -c ui.m -o "$tmp/test-ui.o"
rustc --edition 2021 -C link-arg="$tmp/test-ui.o" "${libs[@]}" --test main.rs -o "$tmp/tests"
"$tmp/tests"
if [[ "${LOCAL_TESTS:-0}" = 1 ]]; then "$tmp/tests" --ignored --test-threads=1; fi
if [[ "$target" == "$host" ]]; then
  cp "$tmp/test-ui.o" "$tmp/ui.o"
else
  clang -fobjc-arc -fblocks -arch "$target" -c ui.m -o "$tmp/ui.o"
fi
rustc --target "$triple" --edition 2021 -C link-arg="$tmp/ui.o" "${libs[@]}" -O main.rs -o "$tmp/launcher"
rustc --target "$triple" --edition 2021 -A dead_code -O wrapper.rs -o "$tmp/codex-proxy"
lipo "$tmp/launcher" -verify_arch "$target"
lipo "$tmp/codex-proxy" -verify_arch "$target"
build_app(){
  dir="$tmp/$1.app"
  mkdir -p "$dir/Contents/MacOS" "$dir/Contents/Resources"
  cp "$tmp/launcher" "$dir/Contents/MacOS/$2"
  cp "$tmp/codex-proxy" "$dir/Contents/MacOS/"
  codesign --force --sign - "$dir/Contents/MacOS/codex-proxy"
  clang -fobjc-arc -framework Cocoa icon.m -o "$tmp/app-icon"
  "$tmp/app-icon" "$tmp/CodexProxyLauncher.iconset" "$dir/Contents/Resources/CodexProxyLauncher.icns"
  cat > "$dir/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleName</key><string>$1</string>
<key>CFBundleIdentifier</key><string>local.rooqs.CodexProxyLauncher</string>
<key>CFBundleExecutable</key><string>$2</string>
<key>CFBundleIconFile</key><string>CodexProxyLauncher.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>13.0</string>
<key>LSUIElement</key><true/>
</dict></plist>
PLIST
  plutil -lint "$dir/Contents/Info.plist"
  codesign --force --sign - "$dir"
  codesign --verify --deep --strict "$dir"
  mkdir -p ../build
  if [[ -e "../build/$1.app" ]]; then mv "../build/$1.app" "$tmp/previous.app"; fi
  mv "$dir" "../build/$1.app"
}
build_app CodexProxyLauncher CodexProxyLauncher
