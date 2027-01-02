#!/usr/bin/env bash
# Sets what people see and find first: the description, the web page and the topics. GitHub's search
# looks for words in the name, the description and the topics, so the words that people type have to
# be in there. Needs the GitHub command line tool, signed in as someone who may edit the repository.
#
# Topics can be seen by everybody, also those of a private repository.
set -euo pipefail

repository=umutkocak/copyard
page=https://umutkocak.github.io/copyard/

# GitHub takes 350 characters. The page has this text as its title, so it begins with the words that
# say what Copyard is.
description="Clipboard manager and screenshot tool with local AI, an MCP server for Claude, Codex and \
Cursor, and a terminal (CLI). Folders that learn, search by meaning, OCR, and the same clips on your Android phone, \
with a keyboard. Native Rust, fast, no account. Open-source alternative to Ditto, Maccy and Flameshot for Windows, \
macOS, Linux and Android."

# GitHub takes 20. Many people look at the large ones, and a new project is easy to find in the small.
topics=(
  clipboard-manager clipboard-history clipboard screenshot-tool ocr
  ai local-ai mcp mcp-server claude-code cli terminal
  rust gpui windows macos linux android
  ditto-alternative flameshot-alternative
)

((${#description} <= 350)) || { echo "The description has ${#description} characters." >&2 && exit 1; }
((${#topics[@]} <= 20)) || { echo "There are ${#topics[@]} topics." >&2 && exit 1; }

gh repo edit "$repository" --description "$description" --homepage "$page"
gh api --method PUT "repos/$repository/topics" "${topics[@]/#/--raw-field=names[]=}" --silent
