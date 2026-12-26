#!/usr/bin/env bash
# Packs a release build of Copyard for Linux: .tar.gz, .deb, .rpm and AppImage.
#
# Usage: packaging/linux/package.sh <version> <binary> <licenses file> <output folder>
#
# Needs curl, desktop-file-utils, dpkg-dev, patchelf, rpm and squashfs-tools. The packages run on
# systems with at least the glibc version of the computer that built the binary.
set -euo pipefail

app_id=io.github.umutkocak.copyard

# The AppImage brings these along, because not every desktop has them installed. The first
# two share internals and have to come from the same version.
bundled_libraries=(libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1)

# What every desktop has. The AppImage project advises against bundling these.
system_libraries=(
  ld-linux-x86-64.so.2 libc.so.6 libdl.so.2 libgcc_s.so.1 libm.so.6 libpthread.so.0 librt.so.1
  libfontconfig.so.1 libfreetype.so.6 libxcb.so.1
)

# The program at the start of every AppImage. It mounts the files behind it and starts them.
runtime_url=https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
runtime_sha256=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

fail() {
  echo "package.sh: $*" >&2
  exit 1
}

(($# == 4)) || fail "usage: package.sh <version> <binary> <licenses file> <output folder>"
[[ -f $2 ]] || fail "there is no binary at $2"
[[ -f $3 ]] || fail "there is no licenses file at $3"
mkdir -p "$4"

version=$1
binary=$(realpath "$2")
licenses=$(realpath "$3")
output=$(realpath "$4")
here=$(dirname "$(realpath "${BASH_SOURCE[0]}")")
root=$(realpath "$here/../..")

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# tar, dpkg-deb, rpmbuild and mksquashfs all use this instead of the current time.
SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-$(git -C "$root" log -1 --format=%ct)}
export SOURCE_DATE_EPOCH

# Debian and rpm sort "1.0.0~rc.1" before "1.0.0", but "1.0.0-rc.1" after it.
sortable_version=${version/-/\~}

# The version is not in the names, so that a link to the newest package stays the same.
name=Copyard-linux-x64

# The files that every package has, laid out as below /usr.
stage_files() {
  local prefix=$1
  install -Dm755 "$binary" "$prefix/bin/copyard"
  install -Dm644 "$here/$app_id.desktop" "$prefix/share/applications/$app_id.desktop"
  install -Dm644 "$root/crates/copyard/assets/app/copyard-256.png" \
    "$prefix/share/icons/hicolor/256x256/apps/$app_id.png"
  install -Dm644 "$root/LICENSE" "$prefix/share/doc/copyard/LICENSE"
  install -Dm644 "$licenses" "$prefix/share/doc/copyard/THIRD-PARTY-LICENSES.txt"
}

make_tarball() {
  local folder=copyard-$version
  stage_files "$work/$folder"
  install -m644 "$here/INSTALL.txt" "$work/$folder/INSTALL.txt"
  tar --create --gzip --file "$output/$name.tar.gz" --directory "$work" \
    --sort=name --mtime="@$SOURCE_DATE_EPOCH" --owner=0 --group=0 --numeric-owner "$folder"
}

# The Debian packages that contain the libraries the binary is linked to.
library_packages() {
  # dpkg-shlibdeps refuses to run without a debian/control file next to it.
  mkdir -p "$work/shlibs/debian"
  printf 'Source: copyard\n\nPackage: copyard\nArchitecture: any\n' >"$work/shlibs/debian/control"
  (cd "$work/shlibs" && dpkg-shlibdeps -O "$binary") | sed -n 's/^shlibs:Depends=//p'
}

make_deb() {
  local package=$work/deb size libraries
  stage_files "$package/usr"
  size=$(du --summarize --apparent-size --block-size=1K "$package/usr" | cut -f1)
  libraries=$(library_packages)
  [[ -n $libraries ]] || fail "dpkg-shlibdeps found no libraries"

  mkdir "$package/DEBIAN"
  sed -e "s/@VERSION@/$sortable_version/" \
    -e "s/@INSTALLED_SIZE@/$size/" \
    -e "s/@LIBRARIES@/$libraries/" \
    "$here/control" >"$package/DEBIAN/control"
  # xz, because older Debian releases cannot unpack the zstd that Ubuntu uses by default.
  dpkg-deb --build --root-owner-group -Zxz "$package" "$output/$name.deb"
}

make_rpm() {
  local build=$work/rpm
  stage_files "$build/files/usr"
  rpmbuild -bb --quiet --target x86_64 \
    --define "_topdir $build" \
    --define "_buildhost localhost" \
    --define "use_source_date_epoch_as_buildtime 1" \
    --define "clamp_mtime_to_source_date_epoch 1" \
    --define "copyard_version $sortable_version" \
    --define "copyard_files $build/files" \
    "$here/copyard.spec"
  mv "$build"/RPMS/x86_64/*.rpm "$output/$name.rpm"
}

check_libraries() {
  local library
  while read -r library; do
    [[ " ${system_libraries[*]} ${bundled_libraries[*]} " == *" $library "* ]] ||
      fail "the binary now needs $library: add it to one of the two lists in this script"
  done < <(patchelf --print-needed "$binary")
}

# Where the dynamic linker finds a library that a program needs.
library_path() {
  ldd "$1" | awk -v name="$2" '$1 == name { print $3 }'
}

bundle_libraries() {
  local prefix=$1 library path
  mkdir -p "$prefix/lib"
  for library in "${bundled_libraries[@]}"; do
    path=$(library_path "$binary" "$library")
    [[ -f $path ]] || fail "$library is not installed on this computer"
    install -m644 "$path" "$prefix/lib/$library"
    # shellcheck disable=SC2016 # The dynamic linker replaces $ORIGIN, not the shell.
    patchelf --set-rpath '$ORIGIN' "$prefix/lib/$library"
  done
  # shellcheck disable=SC2016
  patchelf --set-rpath '$ORIGIN/../lib' "$prefix/bin/copyard"

  for library in "${bundled_libraries[@]}"; do
    path=$(library_path "$prefix/bin/copyard" "$library")
    [[ $path == "$prefix"/* ]] || fail "the AppImage would load $library from ${path:-nowhere}"
  done
}

# An AppImage is the runtime with a squashfs image of the files behind it.
make_appimage() {
  local app_dir=$work/AppDir target=$output/$name.AppImage
  check_libraries
  stage_files "$app_dir/usr"
  bundle_libraries "$app_dir/usr"
  ln -s usr/bin/copyard "$app_dir/AppRun"
  ln -s "usr/share/applications/$app_id.desktop" "$app_dir/$app_id.desktop"
  ln -s "usr/share/icons/hicolor/256x256/apps/$app_id.png" "$app_dir/$app_id.png"
  ln -s "$app_id.png" "$app_dir/.DirIcon"

  curl --fail --location --silent --show-error --retry 3 --output "$work/runtime" "$runtime_url"
  echo "$runtime_sha256  $work/runtime" | sha256sum --check --quiet
  mksquashfs "$app_dir" "$work/files.squashfs" \
    -comp zstd -root-owned -noappend -no-progress -exit-on-error
  cat "$work/runtime" "$work/files.squashfs" >"$target"
  chmod 755 "$target"
}

desktop-file-validate "$here/$app_id.desktop"
make_tarball
make_deb
make_rpm
make_appimage
