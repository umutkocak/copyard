#!/usr/bin/env bash
# Writes the licenses of everything Copyard contains into one text file. Every package has to
# include it. Run "cargo fetch --locked" first; this script does not use the network.
#
# Usage: packaging/licenses/collect.sh <cargo-about program> <output file>
set -euo pipefail

cargo_about=$1
output=$2
here=$(dirname "$0")
root=$here/../..

"$cargo_about" generate --frozen --fail \
  --manifest-path "$root/crates/copyard/Cargo.toml" \
  --config "$here/about.toml" \
  --output-file "$output" \
  "$here/about.hbs"

# Icons, fonts and other files from elsewhere bring a LICENSE file in their folder.
assets=$root/crates/copyard/assets
find "$assets" -type f -name 'LICENSE*' | sort | while read -r license; do
  printf '\n%s\n%s\n%s\n\n' \
    ================================================================================ \
    "Files in crates/copyard/assets/$(dirname "${license#"$assets"/}")" \
    --------------------------------------------------------------------------------
  cat "$license"
done >>"$output"
