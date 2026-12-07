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
  time, macOS may refuse to open it. In System Settings → Privacy & Security, click **Open Anyway**
  (on older versions, right click the app → Open).
- **Windows**: unzip `mapache-windows-x86_64.zip` (or `-arm64` for ARM) and
  run `mapache.exe`. If Windows SmartScreen stops it, click **More info →
  Run anyway**.
- **Linux**: unpack `mapache-linux-x86_64.tar.gz` (or `-arm64` for ARM) and
  run `mapache`. It needs glibc 2.35 or later: Ubuntu 22.04, Debian 12 or
  newer. On an older system, build it from source.

## First steps

When Mapache opens, the **start window** offers what to do: edits a session
that ended badly left unsaved (to recover or discard), **Pick up where you
left off** (it opens the files again and downloads the same areas again,
with fresh data, the imagery and the view), your recent files and
sessions, your recent downloads (a click downloads one again and shows
its area) and a tip; each server keeps its own of these. It also says
what's new the first time a new version opens, and warns while uploads go
to the development server (or, in another map's mode, where they go). It closes as soon as you
start; Help > Start Window opens it again, and Settings > General > At start
(or its own checkbox) turns it off. Unsaved edits to recover are offered
even then.

It can also tell you when a new version is out. That is off until you turn
it on in Settings > General > Updates, or with **Tell me about new versions**
at the top of the start window. Then Mapache asks GitHub each time it opens,
in the start window (and again 6 hours later, if it stays open and you open
that window from the Help menu), sending nothing but its version, and a link
to the new version shows beside yours.

1. **Open data**: File → Open (Ctrl+O / ⌘O) opens `.osm`, `.osm.bz2` and `.osm.pbf`
   files, or **Download Area… (D)**: drag a rectangle on the map, Enter
   downloads it.
2. **Edit**: select, draw and tag ([Editing](editing.md),
   [Presets and tags](presets-and-tags.md)).
3. **Check and upload**: add your account and sign in from Settings >
   Services, then review your changes and upload them
   ([Checking and uploading](checking-and-uploading.md)).

Mapache starts on the OSM *development server*, a sandbox with only test
data, so nothing you try reaches OpenStreetMap. To work on your area's real
data, add your openstreetmap.org account in Settings > Services and pick
it.

## When something goes wrong

Problems show in the status bar, at the bottom of the window, until the next
message replaces them. Mapache also writes them in its log, with their times
and, for a server that didn't answer, the address it asked and the error as
it came. The icon at the far left of the status bar opens the log in a
window, the newest last, with **Copy** and **Show in folder** (it is
`mapache.log`, in Mapache's settings folder). Keys and tokens in addresses
are left out, so you can paste it in a problem report.
