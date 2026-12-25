#!/usr/bin/env bash
set -eou pipefail

if [[ $# -ne 1 || -z $1 ]]; then
  echo "usage: $0 <release-tag>" >&2
  exit 1
fi

release_tag=$1

version=${release_tag#v}
dist_dir=dist
aur_dir="$dist_dir/aur"
tarball="$dist_dir/video-converter-daemon-$version-x86_64.tar.gz"

strip target/release/video-converter-daemon
mkdir -p "$dist_dir" "$aur_dir"
tar -czf "$tarball" \
  -C target/release video-converter-daemon \
  -C "$PWD" LICENSE.txt \
  -C "$PWD/packaging/linux/common" video-converter-daemon.service

checksum=$(sha256sum "$tarball")
checksum=${checksum%% *}

sed -e "s/@PKGVER@/$version/g" \
  -e "s/@RELEASE_TAG@/$release_tag/g" \
  -e "s/@SHA256SUM@/$checksum/g" \
  packaging/linux/aur/PKGBUILD >"$aur_dir/PKGBUILD"

cp packaging/linux/aur/video-converter-daemon.install "$aur_dir/"
