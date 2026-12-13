#!/bin/sh
set -eu

version=3.22.1
source_sha256=de018b5252e2a7068c89fac8b35a295d83334f2b7814aa9532a2a8107b04a4a9
source_date_epoch=1795124640

build() {
    target=$1
    case "$target" in
        x86_64-unknown-linux-musl|aarch64-unknown-linux-musl) ;;
        *) echo "unsupported iperf3 target $target" >&2; exit 1 ;;
    esac
    case "$(cc -dumpmachine)" in
        "${target%%-*}"-*-linux-musl) ;;
        *) echo "a native ${target%%-*} musl compiler is required" >&2; exit 1 ;;
    esac
    mkdir -p "$2"
    output=$(cd "$2" && pwd)
    scratch=$(mktemp -d)
    trap 'rm -rf "$scratch"' EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    cd "$scratch"
    archive="iperf-$version.tar.gz"
    wget -T 30 -q -O "$archive" "https://downloads.es.net/pub/iperf/$archive"
    printf '%s  %s\n' "$source_sha256" "$archive" | sha256sum -c -
    tar -xzf "$archive"
    cd "iperf-$version"
    export LC_ALL=C TZ=UTC SOURCE_DATE_EPOCH="$source_date_epoch"
    CC=cc CFLAGS="-O2 -ffile-prefix-map=$scratch=/usr/src -fno-ident" \
        LDFLAGS='-static -no-pie -Wl,--build-id=none' \
        ./configure --disable-shared --enable-static-bin --without-openssl --without-sctp
    make -j 2 -C src iperf3
    strip --strip-all src/iperf3
    readelf -lW src/iperf3 > "$scratch/segments"
    if grep -Eq '^[[:space:]]*(INTERP|DYNAMIC)[[:space:]]' "$scratch/segments"; then
        echo 'iperf3 has an ELF interpreter or dynamic segment' >&2
        exit 1
    fi
    linkage=$(ldd src/iperf3 2>&1 || true)
    case "$linkage" in
        *'not a dynamic executable'*|*'Not a valid dynamic program'*|*'statically linked'*) ;;
        *) printf 'ldd did not confirm a static executable: %s\n' "$linkage" >&2; exit 1 ;;
    esac
    cp src/iperf3 "$output/iperf3-$target"
    cp LICENSE "$output/iperf3-LICENSE"
}

manifest() {
    python3 - "$1" "$2" "$version" "$source_date_epoch" <<'PY'
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import sys
from urllib.parse import urlsplit

directory, base, version, epoch = sys.argv[1:]
directory = Path(directory)
base = base.rstrip("/")
url = urlsplit(base)
if (url.scheme != "https" or not url.hostname or url.username is not None
        or url.query or url.fragment or any(c.isspace() for c in base)):
    raise SystemExit("asset base must be an HTTPS directory URL without credentials, query or fragment")

entries = []
sums = []
for arch in ("x86_64", "aarch64"):
    binary = directory / f"iperf3-{arch}-unknown-linux-musl"
    with binary.open("rb") as stream:
        sha256 = hashlib.file_digest(stream, "sha256").hexdigest()
    entries.append({
        "name": "iperf3", "version": version, "arch": arch,
        "sha256": sha256, "url": f"{base}/{binary.name}",
        "size_bytes": binary.stat().st_size,
    })
    sums.append(f"{sha256}  {binary.name}\n")
published = datetime.fromtimestamp(int(epoch), tz=timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
result = {"schema_version": 1, "published_utc": published, "components": entries}
(directory / "tools-manifest-v1.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
(directory / "SHA256SUMS").write_text("".join(sums), encoding="ascii")
PY
}

case "${1:-}:$#" in
    build:3) build "$2" "$3" ;;
    manifest:3) manifest "$2" "$3" ;;
    *) echo "usage: $0 build TARGET OUTPUT_DIR | manifest OUTPUT_DIR HTTPS_ASSET_BASE" >&2; exit 2 ;;
esac
