#!/bin/sh
# Compile the app icon, crates/app/assets/icon/Mapache.icon (Icon Composer
# format: icon.json + Assets/mapache.png), into Assets.car and Mapache.icns
# next to it. Only needed when the icon changes (both are committed, so
# bundling doesn't need Xcode). Needs Xcode's actool.
#
# macOS 26 draws a plain .icns that doesn't follow its icon shape inside a
# grey rounded square; an asset catalog compiled from a .icon lets the
# system mask the full-bleed art itself. Mapache.icns is what older macOS
# versions use.
set -eu
cd "$(dirname "$0")/../crates/app/assets/icon"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
xcrun actool Mapache.icon --compile "$tmp" --platform macosx \
    --minimum-deployment-target 11.0 --app-icon Mapache \
    --output-partial-info-plist "$tmp/partial.plist" >/dev/null
cp "$tmp/Assets.car" "$tmp/Mapache.icns" .
echo "wrote Assets.car and Mapache.icns in $(pwd)"
