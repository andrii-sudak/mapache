#!/bin/sh
# Build the map's point icons: every icon iD's presets name (Maki, Temaki,
# Font Awesome, Roentgen, Pinhead), rasterized white on transparent into one
# atlas (the app tints them), with an index of names in atlas order.
#
#   scripts/make-poi-icons.sh
#
# Needs curl, python3, rsvg-convert and ImageMagick (magick).
set -e
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/crates/app/assets/poi"
PRESETS="$ROOT/crates/presets/data/id-tagging-schema/presets.min.json"
CELL=32
COLS=32
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
cd "$TMP"
for url in \
  https://registry.npmjs.org/@mapbox/maki/-/maki-8.2.0.tgz \
  https://registry.npmjs.org/@rapideditor/temaki/-/temaki-5.13.0.tgz \
  https://registry.npmjs.org/@fortawesome/fontawesome-free/-/fontawesome-free-7.3.1.tgz \
  https://registry.npmjs.org/@enzet/roentgen/-/roentgen-0.16.0.tgz \
  https://registry.npmjs.org/@waysidemapping/pinhead/-/pinhead-16.26.0.tgz; do
  name="$(basename "$url" .tgz)"
  mkdir -p "$name"
  curl -sfL "$url" | tar xz -C "$name"
done
# Name → SVG file, for the icons the presets use.
python3 - "$PRESETS" > list.txt <<'PY'
import json, os, sys
dirs = {
    "maki": ["maki-8.2.0/package/icons/"],
    "temaki": ["temaki-5.13.0/package/icons/"],
    "fas": ["fontawesome-free-7.3.1/package/svgs/solid/"],
    "far": ["fontawesome-free-7.3.1/package/svgs/regular/"],
    "roentgen": ["roentgen-0.16.0/package/icons/"],
    "pinhead": ["pinhead-16.26.0/package/dist/icons/"],
}
names = sorted({p["icon"] for p in json.load(open(sys.argv[1])).values() if isinstance(p, dict) and isinstance(p.get("icon"), str)})
for n in names:
    prefix, _, rest = n.partition("-")
    for d in dirs.get(prefix, []):
        if os.path.exists(d + rest + ".svg"):
            print(n, d + rest + ".svg")
            break
PY
mkdir png
i=0
while read -r name file; do
  rsvg-convert -a -w $CELL -h $CELL "$file" -o "png/$(printf %04d $i).png"
  echo "$name" >> names.txt
  i=$((i + 1))
done < list.txt
magick montage png/*.png -background none -gravity center -geometry ${CELL}x${CELL}+0+0 -tile ${COLS}x "$TMP/atlas.png"
# White, keeping the shape in the alpha channel: the app tints them.
magick "$TMP/atlas.png" -channel RGB -evaluate set 100% +channel "$OUT/poi-icons.png"
{
  echo "# Map point icons: name per cell, row by row, $COLS columns of ${CELL}px (scripts/make-poi-icons.sh)"
  cat names.txt
} > "$OUT/poi-icons.txt"
cat > "$OUT/LICENSES.md" <<'TXT'
# Point icons

Rasterized from:

- Maki 8.2.0 (Mapbox) — CC0 1.0
- Temaki 5.13.0 (Rapid Editor) — CC0 1.0
- Pinhead 16.26.0 (Wayside Mapping) — CC0 1.0
- Font Awesome Free 7.3.1 (Fonticons) — icons CC BY 4.0, https://fontawesome.com/license/free
- Röntgen 0.16.0 (Sergey Vartanov) — CC BY 4.0, https://github.com/enzet/Roentgen

As named by iD's tagging schema presets.
TXT
echo "$(wc -l < names.txt) icons"
