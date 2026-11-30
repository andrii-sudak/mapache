# Getting started

English · [Español](es/getting-started.md)

Mapache is in beta: it works, but expect rough edges, and please report
what goes wrong in an [issue](https://github.com/oxcar/mapache/issues). It
starts on the OSM development server, so trying it reaches no real data.

## Download

Get Mapache from the [Releases](https://github.com/oxcar/mapache/releases)
page, for your system and processor: macOS (Apple silicon or Intel),
Windows or Linux (x86_64, or arm64 for ARM processors). The licenses of what it is made with come with it
(`THIRD-PARTY-LICENSES.txt`; in the app, Help → Third-party licenses).

- **macOS**: unzip `Mapache-macos-arm64.zip` (Apple silicon) or
  `Mapache-macos-x86_64.zip` (Intel) and move Mapache to Applications. The first
  time, macOS may refuse to open it, as it comes from outside the App
  Store: in System Settings → Privacy & Security, click **Open Anyway**
  (on older versions, right click the app → Open).
- **Windows**: unzip `mapache-windows-x86_64.zip` (or `-arm64` for ARM) and
  run `mapache.exe`. If Windows SmartScreen stops it, click **More info →
  Run anyway**.
- **Linux**: unpack `mapache-linux-x86_64.tar.gz` (or `-arm64` for ARM) and
  run `mapache`.

## First steps

1. **Open data**: File → Open (⌘O) opens `.osm`, `.osm.bz2` and `.osm.pbf`
   files, or **Download Area… (D)**: drag a rectangle on the map, Enter
   downloads it.
2. **Edit**: select, draw and tag ([Editing](editing.md),
   [Presets and tags](presets-and-tags.md)).
3. **Check and upload**: sign in from Settings → Account, then review your
   changes and upload them ([Checking and uploading](checking-and-uploading.md)).

Mapache starts on the OSM *development server*, a sandbox with only test
data, so nothing you try reaches OpenStreetMap. To work on your area's real
data, pick openstreetmap.org in Settings → Account.
