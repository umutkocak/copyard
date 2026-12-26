#!/usr/bin/env bash
# Installs the packages for Linux and asks each copy of Copyard for its version. For the computers
# of GitHub: it changes the system it runs on, and needs Docker for the package of Fedora.
#
# Usage: packaging/linux/try.sh <version> <folder with the packages>
set -euo pipefail

version=$1
packages=$(realpath "$2")
name=Copyard-linux-x64

expect() {
  local what=$1 answer
  shift
  answer=$("$@")
  echo "$what says: $answer"
  [[ $answer == "Copyard $version" ]] || exit 1
}

work=$(mktemp -d)
tar --extract --gzip --file "$packages/$name.tar.gz" --directory "$work"
expect "The archive" "$work/copyard-$version/bin/copyard" --version

# Works without FUSE, which not every system has.
expect "The AppImage" env APPIMAGE_EXTRACT_AND_RUN=1 "$packages/$name.AppImage" --version

sudo apt-get install --yes "$packages/$name.deb"
expect "The Debian package" /usr/bin/copyard --version
sudo apt-get remove --yes copyard
[[ ! -e /usr/bin/copyard ]]

# shellcheck disable=SC2016
expect "The rpm package" docker run --rm --volume "$packages:/packages:ro" fedora:latest \
  bash -c 'dnf install --assumeyes --quiet "/packages/$1.rpm" >&2 && copyard --version' - "$name"
