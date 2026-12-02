#!/bin/sh
# Build Mapache.app with the dist profile (Cargo.toml: everything
# optimized, stripped; what is handed out) in target/dist/.
#
#   scripts/bundle-macos.sh             build target/dist/Mapache.app
#   scripts/bundle-macos.sh --install   …and copy it to /Applications
#   scripts/bundle-macos.sh --quick     the release profile instead, faster
#                                       to build: target/release/Mapache.app
#   scripts/bundle-macos.sh --target x86_64-apple-darwin
#                                       for another architecture (Intel from
#                                       Apple silicon): target/<triple>/dist/
#
# Fonts, presets, styles and the icon are compiled into the binary, so the
# bundle is just the binary (and mapache-cli beside it, for scripts and AI
# agents), Info.plist, the compiled icon
# (scripts/make-icon.sh) and the third-party licenses
# (scripts/third-party-licenses.sh, needs cargo-about). It is signed
# ad hoc: fine on this Mac; other Macs need a Developer ID and notarization.
set -eu
cd "$(dirname "$0")/.."

install=0
target=
profile=dist
while [ $# -gt 0 ]; do
    case "$1" in
        --install) install=1 ;;
        --quick) profile=release ;;
        --target) target=${2:?--target needs a triple}; shift ;;
        *) echo "usage: $0 [--install] [--quick] [--target TRIPLE]" >&2; exit 2 ;;
    esac
    shift
done
out=target/${target:+$target/}$profile

cargo build --profile "$profile" -p mapache-app -p mapache-cli ${target:+--target "$target"}

# The app's version as macOS takes it, YYYY.M.D (at most three numbers: a
# day's later publications, 2026.1.5a, show as their day here; the build
# below tells them apart): a publication's (build/release-version), else
# the last commit's date (as build/version.rs), without leading zeros.
if [ -f build/release-version ]; then
    version=$(tr -d '[:lower:][:space:]' < build/release-version)
else
    version=$( (git log -1 --format=%cd --date=format:%Y.%m.%d 2>/dev/null || date +%Y.%m.%d) | awk -F. '{printf "%d.%d.%d", $1, $2, $3}')
fi
# The build: when it was built (YYYYMMDD.HHMM).
build=$(date -u +%Y%m%d.%H%M)
app=$out/Mapache.app

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$out/mapache" "$app/Contents/MacOS/Mapache"
cp "$out/mapache-cli" "$app/Contents/MacOS/mapache-cli"
cp crates/app/assets/icon/Assets.car crates/app/assets/icon/Mapache.icns "$app/Contents/Resources/"
# The licenses of what the app is built with (shown by Mapache → Third-
# party licenses); stops the build on a crate under a license that would
# change the build's or limit its use.
scripts/third-party-licenses.sh "$app/Contents/Resources/THIRD-PARTY-LICENSES.txt" $target
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Mapache</string>
    <key>CFBundleDisplayName</key><string>Mapache</string>
    <key>CFBundleIdentifier</key><string>org.mapache.editor</string>
    <key>CFBundleExecutable</key><string>Mapache</string>
    <key>CFBundleIconFile</key><string>Mapache</string>
    <key>CFBundleIconName</key><string>Mapache</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$build</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
    <!-- Files Finder opens with Mapache: OSM data and changes are its own
         (Default rank); reference formats only as an alternative. Where
         macOS has its own type (public.geojson, public.gpx) it is listed
         first; the imported ones cover systems without it. -->
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeName</key><string>Mapache session</string>
            <key>CFBundleTypeRole</key><string>Editor</string>
            <key>LSHandlerRank</key><string>Owner</string>
            <key>CFBundleTypeIconFile</key><string>Mapache</string>
            <key>LSItemContentTypes</key><array><string>org.mapache.session</string></array>
        </dict>
        <dict>
            <key>CFBundleTypeName</key><string>OpenStreetMap data</string>
            <key>CFBundleTypeRole</key><string>Editor</string>
            <key>LSHandlerRank</key><string>Default</string>
            <key>LSItemContentTypes</key><array><string>org.openstreetmap.osm</string></array>
        </dict>
        <dict>
            <key>CFBundleTypeName</key><string>OpenStreetMap PBF data</string>
            <key>CFBundleTypeRole</key><string>Editor</string>
            <key>LSHandlerRank</key><string>Default</string>
            <key>LSItemContentTypes</key><array><string>org.openstreetmap.pbf</string></array>
        </dict>
        <dict>
            <key>CFBundleTypeName</key><string>OpenStreetMap changes</string>
            <key>CFBundleTypeRole</key><string>Editor</string>
            <key>LSHandlerRank</key><string>Default</string>
            <key>LSItemContentTypes</key><array><string>org.openstreetmap.osmchange</string></array>
        </dict>
        <dict>
            <key>CFBundleTypeName</key><string>GeoJSON</string>
            <key>CFBundleTypeRole</key><string>Viewer</string>
            <key>LSHandlerRank</key><string>Alternate</string>
            <key>LSItemContentTypes</key><array><string>public.geojson</string><string>org.geojson.geojson</string></array>
        </dict>
        <dict>
            <key>CFBundleTypeName</key><string>KML</string>
            <key>CFBundleTypeRole</key><string>Viewer</string>
            <key>LSHandlerRank</key><string>Alternate</string>
            <key>LSItemContentTypes</key><array><string>com.google.earth.kml</string></array>
        </dict>
        <dict>
            <key>CFBundleTypeName</key><string>KMZ</string>
            <key>CFBundleTypeRole</key><string>Viewer</string>
            <key>LSHandlerRank</key><string>Alternate</string>
            <key>LSItemContentTypes</key><array><string>com.google.earth.kmz</string></array>
        </dict>
        <dict>
            <key>CFBundleTypeName</key><string>GPX track</string>
            <key>CFBundleTypeRole</key><string>Viewer</string>
            <key>LSHandlerRank</key><string>Alternate</string>
            <key>LSItemContentTypes</key><array><string>public.gpx</string><string>com.topografix.gpx</string></array>
        </dict>
        <dict>
            <key>CFBundleTypeName</key><string>Shapefile</string>
            <key>CFBundleTypeRole</key><string>Viewer</string>
            <key>LSHandlerRank</key><string>Alternate</string>
            <key>LSItemContentTypes</key><array><string>com.esri.shapefile</string></array>
        </dict>
    </array>
    <!-- Sessions are Mapache's own (a zip inside, but not one for
         Archive Utility to unpack on a double-click). -->
    <key>UTExportedTypeDeclarations</key>
    <array>
        <dict>
            <key>UTTypeIdentifier</key><string>org.mapache.session</string>
            <key>UTTypeDescription</key><string>Mapache session</string>
            <key>UTTypeConformsTo</key><array><string>public.data</string></array>
            <key>UTTypeIconFile</key><string>Mapache</string>
            <key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array><string>mapache</string></array></dict>
        </dict>
    </array>
    <key>UTImportedTypeDeclarations</key>
    <array>
        <dict>
            <key>UTTypeIdentifier</key><string>org.openstreetmap.osm</string>
            <key>UTTypeDescription</key><string>OpenStreetMap data</string>
            <key>UTTypeConformsTo</key><array><string>public.xml</string></array>
            <key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array><string>osm</string></array></dict>
        </dict>
        <dict>
            <key>UTTypeIdentifier</key><string>org.openstreetmap.pbf</string>
            <key>UTTypeDescription</key><string>OpenStreetMap PBF data</string>
            <key>UTTypeConformsTo</key><array><string>public.data</string></array>
            <key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array><string>pbf</string></array></dict>
        </dict>
        <dict>
            <key>UTTypeIdentifier</key><string>org.openstreetmap.osmchange</string>
            <key>UTTypeDescription</key><string>OpenStreetMap changes</string>
            <key>UTTypeConformsTo</key><array><string>public.xml</string></array>
            <key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array><string>osc</string></array></dict>
        </dict>
        <dict>
            <key>UTTypeIdentifier</key><string>org.geojson.geojson</string>
            <key>UTTypeDescription</key><string>GeoJSON</string>
            <key>UTTypeConformsTo</key><array><string>public.json</string></array>
            <key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array><string>geojson</string></array></dict>
        </dict>
        <dict>
            <key>UTTypeIdentifier</key><string>com.google.earth.kml</string>
            <key>UTTypeDescription</key><string>KML</string>
            <key>UTTypeConformsTo</key><array><string>public.xml</string></array>
            <key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array><string>kml</string></array></dict>
        </dict>
        <dict>
            <key>UTTypeIdentifier</key><string>com.google.earth.kmz</string>
            <key>UTTypeDescription</key><string>KMZ</string>
            <key>UTTypeConformsTo</key><array><string>public.zip-archive</string></array>
            <key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array><string>kmz</string></array></dict>
        </dict>
        <dict>
            <key>UTTypeIdentifier</key><string>com.topografix.gpx</string>
            <key>UTTypeDescription</key><string>GPX track</string>
            <key>UTTypeConformsTo</key><array><string>public.xml</string></array>
            <key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array><string>gpx</string></array></dict>
        </dict>
        <dict>
            <key>UTTypeIdentifier</key><string>com.esri.shapefile</string>
            <key>UTTypeDescription</key><string>Shapefile</string>
            <key>UTTypeConformsTo</key><array><string>public.data</string></array>
            <key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array><string>shp</string></array></dict>
        </dict>
    </array>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist" >/dev/null
# The nested executable first: the bundle's signature covers it.
codesign --force --sign - "$app/Contents/MacOS/mapache-cli"
codesign --force --sign - "$app"
echo "built $app ($version, build $build)"

if [ "$install" = 1 ]; then
    dest=/Applications/Mapache.app
    rm -rf "$dest"
    ditto "$app" "$dest"
    # Have Launch Services pick up the (new) icon right away.
    /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$dest" || true
    echo "installed $dest"
fi
