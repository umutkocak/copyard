#!/usr/bin/env bash
# Makes the bundle with which AI assistants find Copyard: package.sh <version> <output folder>
#
# It is a ZIP file with a manifest, https://github.com/modelcontextprotocol/mcpb. The MCP registry points
# to it, see .github/workflows/mcp-registry.yml.
set -euo pipefail

version=${1:?a version}
output=$(mkdir -p "${2:?an output folder}" && cd "$2" && pwd)
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$here/../..
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

mkdir "$work/server"
sed "s/{version}/$version/" "$here/manifest.json" >"$work/manifest.json"
cp "$here/server/index.js" "$work/server/"
cp "$root/crates/copyard/assets/app/copyard-256.png" "$work/icon.png"
cp "$root/LICENSE" "$work/"
jq --exit-status '.version and .server.entry_point' "$work/manifest.json" >/dev/null
node --check "$work/server/index.js"
# The same files give the same bundle.
find "$work" -exec touch --date=2026-01-01T00:00:00Z {} +
rm -f "$output/Copyard.mcpb"
(cd "$work" && zip --quiet -X -r "$output/Copyard.mcpb" manifest.json icon.png LICENSE server)
echo "$output/Copyard.mcpb"
