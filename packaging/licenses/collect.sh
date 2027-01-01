#!/usr/bin/env bash
# Writes the licenses of everything Copyard contains into one text file. Every package has to
# include it. Run "cargo fetch --locked" first; this script does not use the network.
#
# Usage: packaging/licenses/collect.sh <cargo-about program> <output file> [crate]
#
# The crate is `copyard` unless you name another one, such as `copyard-mobile` for the phone.
set -euo pipefail

cargo_about=$1
output=$2
crate=${3:-copyard}
here=$(dirname "$0")
root=$here/../..

"$cargo_about" generate --frozen --fail \
  --manifest-path "$root/crates/$crate/Cargo.toml" \
  --config "$here/about.toml" \
  --output-file "$output" \
  "$here/about.hbs"

# Icons, fonts and other files from elsewhere bring a LICENSE file in their folder.
folders=(crates/copyard/assets)
if [ "$crate" = copyard-mobile ]; then
  folders+=(android/licenses)
fi
(cd "$root" && find "${folders[@]}" -type f -name 'LICENSE*' | sort) | while read -r license; do
  printf '\n%s\n%s\n%s\n\n' \
    ================================================================================ \
    "Files in $(dirname "$license")" \
    --------------------------------------------------------------------------------
  cat "$root/$license"
done >>"$output"
