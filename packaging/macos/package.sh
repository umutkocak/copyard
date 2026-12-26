#!/usr/bin/env bash
# Packs release builds of Copyard for macOS: one app for both processors, in a disk image.
#
# Usage: MACOSX_DEPLOYMENT_TARGET=<version> packaging/macos/package.sh \
#          <version> <arm64 binary> <x86_64 binary> <licenses file> <output folder>
#
# MACOSX_DEPLOYMENT_TARGET has to be the one the binaries were built with. The app gets an
# ad-hoc signature: Apple silicon needs one to run it at all, but Gatekeeper does not trust it.
set -euo pipefail

fail() {
  echo "package.sh: $*" >&2
  exit 1
}

(($# == 5)) ||
  fail "usage: package.sh <version> <arm64 binary> <x86_64 binary> <licenses file> <output folder>"
[[ -n ${MACOSX_DEPLOYMENT_TARGET:-} ]] || fail "MACOSX_DEPLOYMENT_TARGET is not set"
for file in "$2" "$3" "$4"; do
  [[ -f $file ]] || fail "there is no file at $file"
done

version=$1
arm64=$2
x86_64=$3
licenses=$4
output=$5
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../.." && pwd)

icon=$root/crates/copyard/assets/app/copyard.icns

work=$(mktemp -d)
mounted=
clean_up() {
  [[ -z $mounted ]] || hdiutil detach "$mounted" -force || true
  rm -rf "$work"
}
trap clean_up EXIT
image=$work/image
app=$image/Copyard.app

make_app() {
  local contents=$app/Contents
  mkdir -p "$contents/MacOS" "$contents/Resources"
  lipo -create "$arm64" "$x86_64" -output "$contents/MacOS/copyard"
  chmod 755 "$contents/MacOS/copyard"
  cp "$icon" "$root/LICENSE" "$contents/Resources/"
  cp "$licenses" "$contents/Resources/THIRD-PARTY-LICENSES.txt"

  # Apple only allows numbers here, so 1.0.0-rc.1 becomes 1.0.0.
  sed -e "s/@VERSION@/${version%%-*}/" \
    -e "s/@MINIMUM_SYSTEM@/$MACOSX_DEPLOYMENT_TARGET/" \
    "$here/Info.plist" >"$contents/Info.plist"
  plutil -lint "$contents/Info.plist"

  codesign --force --sign - "$app"
  codesign --verify --strict --verbose=2 "$app"
}

# hdiutil sometimes reports "Resource busy" and works a moment later.
patiently() {
  local attempt
  for attempt in 1 2 3; do
    "$@" && return
    echo "$1 $2 failed, attempt $attempt of 3" >&2
    sleep 5
  done
  fail "$1 $2 does not work"
}

make_image() {
  local target=$output/Copyard-macos-universal.dmg
  local draft=$work/draft.dmg volume=$work/volume
  ln -s /Applications "$image/Applications"
  cp "$icon" "$image/.VolumeIcon.icns"

  # The Finder only finds the picture of the window on HFS+.
  patiently hdiutil create -volname Copyard -srcfolder "$image" -fs HFS+ -format UDRW -ov "$draft"
  mkdir "$volume"
  patiently hdiutil attach "$draft" -mountpoint "$volume" -nobrowse -noautoopen
  mounted=$volume
  python3 "$here/arrange.py" "$volume" "$here/images/window.jpg"
  # This says that the volume has an icon of its own.
  xattr -wx com.apple.FinderInfo "$(printf '00%.0s' {1..8})04$(printf '00%.0s' {1..23})" "$volume"
  rm -rf "$volume/.fseventsd"
  patiently hdiutil detach "$volume"
  mounted=

  patiently hdiutil convert "$draft" -format ULMO -ov -o "$target"
  hdiutil verify "$target"
}

mkdir -p "$output"
make_app
make_image
