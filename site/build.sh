#!/bin/sh
# The page as published: site/index.html with a release's version and tag
# filled in, the contributors from .all-contributorsrc, and its images
# (the round logo, a screenshot of the README's), into a folder.
#
#   site/build.sh v2026.12.7c _site
#
# The Site workflow runs it with the latest release; run it here to look
# at the page (needs jq).
set -eu
[ $# = 2 ] || { echo "usage: site/build.sh <tag> <folder>" >&2; exit 2; }
tag=$1
out=$2
cd "$(dirname "$0")/.."
mkdir -p "$out"
# One avatar each, linking to their profile; names and addresses escaped.
people=$(jq -r '.contributors[] | @html "<a href=\"\(.profile)\" title=\"\(.name)\"><img src=\"\(.avatar_url)&s=96\" alt=\"\(.name)\" width=\"48\" height=\"48\" loading=\"lazy\"></a>"' .all-contributorsrc)
PEOPLE=$people awk -v tag="$tag" -v version="${tag#v}" '
    /@CONTRIBUTORS@/ { print ENVIRON["PEOPLE"]; next }
    { gsub(/@TAG@/, tag); gsub(/@VERSION@/, version); print }
' site/index.html > "$out/index.html"
cp logo/mapache_logo_round.png "$out/mapache.png"
cp docs/images/madrid.webp "$out/madrid.webp"
