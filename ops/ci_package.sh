#!/bin/sh
# Package a static binary already built by the calling CI job.
set -eu
target=$1
architecture=$2
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["workspace"]["package"]["version"])')
config=$(mktemp)
trap 'rm -f "$config"' EXIT
mkdir -p dist
binary="$PWD/dist/yabs-ng-$target"
install -m 0755 "target/$target/release/yabs-ng" "$binary"
sed -e "s|\${VERSION}|$version|g" \
    -e "s|\${NFPM_ARCH}|$architecture|g" \
    -e "s|\${BIN_PATH}|$binary|g" ops/nfpm.yaml > "$config"
for format in deb rpm apk archlinux; do
    nfpm pkg --config "$config" --packager "$format" --target dist/
done
file "$binary"
ls -lh dist/
