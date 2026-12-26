#!/bin/sh
# Puts the web page together in a folder, ready to look at or to publish.
#
#     sh site/build.sh out
#
# The page has no build step of its own. Its pictures are the ones of the README and of the app, and
# they are kept only once, so this copies them next to the page.
set -eu
out=${1:?name a folder for the page}
root=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$out/media/apps" "$out/media/films"
cp "$root"/site/*.html "$root"/site/*.css "$root"/site/*.js "$root"/site/*.txt "$out"
cp -r "$root/site/fonts" "$root/site/media" "$out"
cp "$root"/crates/copyard/assets/demo/*.png "$out/media/apps"
cp "$root"/crates/copyard/assets/app/copyard*.svg "$root/crates/copyard/assets/app/copyard-256.png" "$out/media"
cp "$root/crates/copyard/assets/app/copyard.ico" "$out/favicon.ico"
cp "$root/docs/images/social.png" "$out/media"
grep -oh 'media/films/[a-z0-9-]*\.webp' "$root"/site/*.html "$root"/site/*.js | sort -u |
    while read -r name; do
        cp "$root/docs/images/${name##*/}" "$out/$name"
    done
