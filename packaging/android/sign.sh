#!/usr/bin/env bash
# Signs the Android app that the release workflow has built, and puts it into the draft of the release. Every version has
# to have the same signature, or phones refuse the update, so the key stays on the computer of whoever makes the releases.
#
#     packaging/android/sign.sh <run of the workflow> <output folder> [<version>]
#
# With a version, such as 0.3.0, the signed app goes into its draft, and into the checksums there. Needs the GitHub
# command line tool, Java, and the build tools of Android. COPYARD_KEYSTORE names the file with `file`, `alias` and
# `password`, as in android/app/build.gradle.kts.
set -euo pipefail

(($# == 2 || $# == 3)) || { echo "usage: sign.sh <run> <output folder> [<version>]" >&2; exit 1; }
run=$1 out=$2 version=${3:-}
properties=${COPYARD_KEYSTORE:?the file that says where the key is}
value() { sed -n "s/^$1=//p" "$properties" | tr -d '\r'; }
# What belongs to the key. Anything else would make an app that nobody can install over the one they have.
certificate=1ad5a270e9a2ad8882e2bd7c809476fb28160f9f8b4feaf49a8c5ba13467fac1

sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:?the folder of the Android SDK}}
tools=$(find "${sdk//\\//}/build-tools" -mindepth 1 -maxdepth 1 -type d | sort -V | tail -n 1)
apksigner() { java -jar "$tools/lib/apksigner.jar" "$@"; }

name=Copyard-android-arm64
mkdir -p "$out"
gh run download "$run" --name android-unsigned --dir "$out"
COPYARD_PASSWORD=$(value password) apksigner sign --ks "$(value file)" --ks-key-alias "$(value alias)" \
  --ks-pass env:COPYARD_PASSWORD --out "$out/$name.apk" "$out/$name-unsigned.apk"
rm -f "$out/$name-unsigned.apk" "$out/$name.apk.idsig"
apksigner verify --print-certs "$out/$name.apk" | grep -i "certificate SHA-256 digest: $certificate" ||
  { echo "This is not the key of the other versions." >&2; exit 1; }

[[ -n $version ]] || exit 0
[[ $(gh release view "v$version" --json isDraft --jq .isDraft) == true ]] ||
  { echo "There is no draft for $version." >&2; exit 1; }
gh release download "v$version" --pattern SHA256SUMS --dir "$out" --clobber
(cd "$out" && { grep -v " [ *]$name.apk$" SHA256SUMS || true; sha256sum -- "$name.apk" | sed 's/ \*/  /'; } >sums && mv sums SHA256SUMS)
gh release upload "v$version" "$out/$name.apk" "$out/SHA256SUMS" --clobber
