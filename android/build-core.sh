#!/usr/bin/env bash
# Builds the part of the Android app that is written in Rust, and puts it where Gradle looks for it.
#
# Usage: android/build-core.sh [--debug] [arm64-v8a] [x86_64]
#
# Without a name it builds for phones, which is arm64-v8a. The emulator of a PC wants x86_64. Needs the
# targets (`rustup target add aarch64-linux-android x86_64-linux-android`) and the NDK, which is looked
# for in ANDROID_NDK_HOME and then in the folder of the SDK.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
profile=release
abis=()
for argument in "$@"; do
  case $argument in
    --debug) profile=dev ;;
    *) abis+=("$argument") ;;
  esac
done
[ ${#abis[@]} -gt 0 ] || abis=(arm64-v8a)

sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}
ndk=${ANDROID_NDK_HOME:-}
if [ -z "$ndk" ]; then
  [ -n "$sdk" ] || { echo "Set ANDROID_HOME or ANDROID_NDK_HOME." >&2; exit 1; }
  # The newest one.
  ndk=$(find "${sdk//\\//}/ndk" -mindepth 1 -maxdepth 1 -type d | sort -V | tail -n 1)
fi
tools=$(find "${ndk//\\//}/toolchains/llvm/prebuilt" -mindepth 1 -maxdepth 1 -type d | head -n 1)/bin
suffix=
[ -e "$tools/clang.exe" ] && suffix=.exe

# The oldest Android the app runs on, as in app/build.gradle.kts.
api=29
target_dir=${CARGO_TARGET_DIR:-$(cargo metadata --no-deps --format-version 1 --manifest-path "$here/../Cargo.toml" |
  sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p' | sed 's/\\\\/\//g')}

for abi in "${abis[@]}"; do
  case $abi in
    arm64-v8a) target=aarch64-linux-android ;;
    x86_64) target=x86_64-linux-android ;;
    *) echo "There is no build for $abi." >&2; exit 1 ;;
  esac
  name=${target//-/_}
  upper=$(echo "$name" | tr '[:lower:]' '[:upper:]')
  export "CC_$name=$tools/clang$suffix" "CFLAGS_$name=--target=$target$api" "AR_$name=$tools/llvm-ar$suffix"
  # The translation has one part in C++. Its library goes into ours, so that the app needs no other file.
  export "CXX_$name=$tools/clang++$suffix" "CXXFLAGS_$name=--target=$target$api" "CXXSTDLIB_$name=c++_static"
  export "CARGO_TARGET_${upper}_LINKER=$tools/clang$suffix"
  # Newer phones have memory pages of 16 KB.
  export "CARGO_TARGET_${upper}_RUSTFLAGS=-Clink-arg=--target=$target$api -Clink-arg=-Wl,-z,max-page-size=16384"
  cargo build --manifest-path "$here/../Cargo.toml" --package copyard-mobile --lib --locked --target "$target" --profile "$profile"
  folder=$here/app/src/main/jniLibs/$abi
  mkdir -p "$folder"
  cp "$target_dir/$target/$([ $profile = dev ] && echo debug || echo release)/libcopyard_mobile.so" "$folder/"
  "$tools/llvm-strip$suffix" --strip-unneeded "$folder/libcopyard_mobile.so"
done
