#!/usr/bin/env bash
# Prints the text of a GitHub release: release-header.md with the downloads, the section of
# CHANGELOG.md for one version, then release-footer.md.
#
# Usage: packaging/release-notes.sh <version>
set -euo pipefail

(($# == 1)) || {
  echo "usage: release-notes.sh <version>" >&2
  exit 1
}
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

# Everything between "## [version]" and the next heading of that level, without the blank
# lines at the top and the link targets at the end of the file.
notes=$(awk -v heading="## [$1]" '
  /^## / { inside = index($0, heading) == 1; next }
  /^\[[^]]+\]: / { next }
  inside && (started || NF) { started = 1; print }
' "$here/../CHANGELOG.md")

if [[ -z $notes ]]; then
  echo "CHANGELOG.md has no notes for version $1" >&2
  exit 1
fi

# GitHub shows every line break of a release text. This puts each paragraph and each list item
# on one line. Tables stay as they are.
join_lines() {
  awk '
    function finish() { if (text != "") print text; text = "" }
    /^```/ { finish(); print; code = !code; next }
    code { print; next }
    NF == 0 || /^[#|]/ { finish(); print; next }
    /^ *([-*]|[0-9]+\.) / { finish(); text = $0; next }
    { sub(/^ +/, ""); text = text == "" ? $0 : text " " $0 }
    END { finish() }
  '
}

{
  sed "s/{version}/$1/g" "$here/release-header.md"
  printf '%s\n\n' "$notes"
  cat "$here/release-footer.md"
} | join_lines
