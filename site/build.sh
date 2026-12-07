#!/bin/sh
# The website as published, into a folder: site/index.html with a
# release's version and tag filled in, the contributors from
# .all-contributorsrc, and its images (the round logo, a screenshot of the
# README's); and the user guide in guide/ (VitePress, site/guide).
#
#   site/build.sh v2026.12.7c _site
#
# The Site workflow runs it with the latest release; run it here to look
# at the site (needs jq and Node). It is made for /mapache/: serve the
# folder's parent with the folder named mapache.
set -eu
[ $# = 2 ] || { echo "usage: site/build.sh <tag> <folder>" >&2; exit 2; }
tag=$1
# The folder as given, from where it was run.
case $2 in
    /*) out=$2 ;;
    *) out=$PWD/$2 ;;
esac
cd "$(dirname "$0")/.."
mkdir -p "$out"
# One avatar each, linking to their profile; names and addresses escaped.
# The avatar asked at twice its size (s=), its address with or without a
# query already.
people=$(jq -r '.contributors[] | (.avatar_url + (if (.avatar_url | contains("?")) then "&" else "?" end) + "s=96") as $src
    | @html "<a href=\"\(.profile)\" title=\"\(.name)\"><img src=\"\($src)\" alt=\"\(.name)\" width=\"48\" height=\"48\" loading=\"lazy\"></a>"' .all-contributorsrc)
PEOPLE=$people awk -v tag="$tag" -v version="${tag#v}" '
    /@CONTRIBUTORS@/ { print ENVIRON["PEOPLE"]; next }
    { gsub(/@TAG@/, tag); gsub(/@VERSION@/, version); print }
' site/index.html > "$out/index.html"
cp logo/mapache_logo_round.png "$out/mapache.png"
cp docs/images/madrid.webp "$out/madrid.webp"
# The guide (its packages installed the first time).
cd site/guide
[ -d node_modules ] || npm ci --no-audit --no-fund
npx vitepress build --outDir "$out/guide"
