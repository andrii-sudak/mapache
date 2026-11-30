#!/bin/sh
# Update the bundled Lucide icon font and its name → codepoint table.
#
#   scripts/update-lucide.sh 1.76.0
#
# The font from lucide-static also maps letters (for its ligatures); it goes
# first in every font family (Inter has glyphs in the private use area that
# would shadow the icons), so it is cut down to the private use area, where
# the icons are. Needs python3 (fonttools is installed in a temporary venv).
set -e
VERSION="${1:?usage: $0 <lucide-static version>}"
DIR="$(cd "$(dirname "$0")/.." && pwd)/crates/app/assets/fonts"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
curl -sfL "https://unpkg.com/lucide-static@$VERSION/font/lucide.ttf" -o "$TMP/lucide.ttf"
curl -sfL "https://unpkg.com/lucide-static@$VERSION/font/info.json" -o "$TMP/info.json"
curl -sfL "https://unpkg.com/lucide-static@$VERSION/LICENSE" -o "$DIR/Lucide-LICENSE.txt"
python3 -m venv "$TMP/venv"
"$TMP/venv/bin/pip" install -q fonttools
"$TMP/venv/bin/python" - "$TMP" "$DIR" "$VERSION" <<'PY'
import json, sys
from fontTools.ttLib import TTFont
from fontTools import subset
tmp, out, version = sys.argv[1:]
f = TTFont(f"{tmp}/lucide.ttf", lazy=True)
for t in ("GSUB", "GPOS", "GDEF"):  # ligatures only (GSUB may not even parse)
    if t in f:
        del f[t]
f.save(f"{tmp}/plain.ttf")
opts = subset.Options()
opts.layout_features = []
opts.name_IDs = ["*"]
opts.notdef_outline = True
font = subset.load_font(f"{tmp}/plain.ttf", opts)
s = subset.Subsetter(opts)
s.populate(unicodes=range(0xE000, 0xF900))
s.subset(font)
subset.save_font(font, f"{out}/lucide.ttf", opts)
info = json.load(open(f"{tmp}/info.json"))
lines = [f"# Lucide {version} icon name -> codepoint (hex), from lucide-static font/info.json"]
lines += [f"{name} {info[name]['encodedCode'].lstrip(chr(92))}" for name in sorted(info)]
open(f"{out}/lucide-codepoints.txt", "w").write("\n".join(lines) + "\n")
print(f"Lucide {version}: {len(info)} icons")
PY
