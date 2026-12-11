#!/bin/sh
# POSIX bootstrapper with SHA256 verification and an explicit local-only path.
set -eu
umask 077

die() {
  printf '%s\n' "Error: $*" >&2
  exit 1
}

status() {
  printf '\r\033[2K[yabs-ng] %s' "$1" >&2
}

run_child() {
  "$@" <&0 &
  child_pid=$!
  child_status=0
  wait "$child_pid" || child_status=$?
  child_pid=
  return "$child_status"
}

fetch() {
  if command -v curl >/dev/null 2>&1; then
    run_child curl -fsSL --connect-timeout 10 --max-time 90 --retry 2 --retry-delay 1 "$1" -o "$2" ||
      die "failed to download $1. Check DNS, routing or YABS_MIRROR."
  elif command -v wget >/dev/null 2>&1; then
    run_child wget -qO "$2" -T 10 "$1" ||
      die "failed to download $1. Check DNS, routing or YABS_MIRROR."
  else
    die "neither curl nor wget is available"
  fi
}

pick_exec_tmpdir() {
  cache_dir=${XDG_CACHE_HOME:-${HOME:+$HOME/.cache}}
  for base in \
    "${YABS_TMPDIR:-}" \
    "${TMPDIR:-}" \
    "/tmp" \
    "/var/tmp" \
    "$cache_dir" \
    "$PWD"
  do
    [ -n "$base" ] || continue
    case "$base" in /*) ;; *) base="$PWD/$base" ;; esac
    mkdir -p "$base" 2>/dev/null || continue
    # Track the directory before attempting execution so every exit cleans it.
    workdir=$(mktemp -d "${base%/}/yabs-ng.XXXXXX" 2>/dev/null) || continue
    probe="$workdir/.exec-probe"
    if printf '#!/bin/sh\nexit 0\n' > "$probe" 2>/dev/null &&
      chmod 700 "$probe" 2>/dev/null && "$probe" >/dev/null 2>&1; then
      rm -f "$probe"
      return 0
    fi
    rm -rf "$workdir"
    workdir=
  done
  die "no writable, executable temporary directory (check noexec or set YABS_TMPDIR=/path/to/exec-dir)"
}

checksum_entry() {
  [ -f "$1" ] || die "missing SHA256SUMS at $1"
  expected=
  while IFS=' 	' read -r hash fname || [ -n "${hash:-}" ]; do
    fname=${fname#\*}
    if [ "$fname" = "$2" ]; then
      [ -z "$expected" ] || die "duplicate checksum entry for $2"
      expected=$hash
    fi
  done < "$1"
  [ -n "$expected" ] || die "checksum entry for $2 not found in $1"
}

verify_sha256() {
  case "$expected" in *[!0-9A-Fa-f]*) die "invalid SHA256 digest" ;; esac
  [ "${#expected}" -eq 64 ] || die "invalid SHA256 digest"
  expected=$(printf '%s' "$expected" | LC_ALL=C tr 'A-F' 'a-f')
  if command -v sha256sum >/dev/null 2>&1 && actual=$(sha256sum "$1" 2>/dev/null); then
    actual=${actual%% *}
  elif command -v shasum >/dev/null 2>&1 && actual=$(LC_ALL=C shasum -a 256 "$1" 2>/dev/null); then
    actual=${actual%% *}
  elif command -v openssl >/dev/null 2>&1 && actual=$(openssl dgst -sha256 "$1" 2>/dev/null); then
    actual=${actual##* }
  elif command -v busybox >/dev/null 2>&1 && actual=$(busybox sha256sum "$1" 2>/dev/null); then
    actual=${actual%% *}
  else
    die "sha256sum, shasum, busybox or openssl is required for verification"
  fi
  [ "$actual" = "$expected" ] || die "SHA256 mismatch (expected $expected, got $actual)"
}

release_target() {
  platform=$(uname -s)
  [ "$platform" = Linux ] || die "prebuilt binaries target Linux (detected: $platform)"
  arch=$(uname -m)
  case "$arch" in
    x86_64|amd64) target=x86_64-unknown-linux-musl ;;
    aarch64|arm64) target=aarch64-unknown-linux-musl ;;
    riscv64) target=riscv64gc-unknown-linux-musl ;;
    *) die "unsupported Linux architecture '$arch'" ;;
  esac
}

# Called by trap 0.
# shellcheck disable=SC2317,SC2329
cleanup() {
  if [ -n "$workdir" ]; then
    rm -rf "$workdir"
  fi
}

# Called by the INT, TERM and HUP traps.
# shellcheck disable=SC2317,SC2329
on_signal() {
  trap '' INT TERM HUP
  if [ -n "$child_pid" ]; then
    # POSIX shells can mask INT for an asynchronous child. TERM remains catchable.
    kill -s TERM "$child_pid" 2>/dev/null || :
    remaining=2
    while [ "$remaining" -gt 0 ] && kill -0 "$child_pid" 2>/dev/null; do
      sleep 1
      remaining=$((remaining - 1))
    done
    kill -s KILL "$child_pid" 2>/dev/null || :
    wait "$child_pid" || :
  fi
  exit "$1"
}

local_binary=
offline=0
expected=
if [ "${1:-}" = "--offline-bin" ]; then
  offline=1
  if [ "$#" -lt 2 ] || [ -z "$2" ]; then die "--offline-bin requires a path"; fi
  local_binary=$2
  case "$local_binary" in /*) ;; *) local_binary="$PWD/$local_binary" ;; esac
  shift 2
  if [ "${1:-}" = "--sha256" ]; then
    if [ "$#" -lt 2 ] || [ -z "$2" ]; then die "--sha256 requires a digest"; fi
    expected=$2
    shift 2
  fi
  [ -f "$local_binary" ] || die "local binary is not a regular file"
  if [ -z "$expected" ]; then
    checksum_entry "${local_binary%/*}/SHA256SUMS" "${local_binary##*/}"
  fi
else
  release_target
fi

child_pid=
workdir=
trap cleanup 0
trap 'on_signal 130' INT
trap 'on_signal 143' TERM
trap 'on_signal 129' HUP
pick_exec_tmpdir
binary="$workdir/yabs-ng"

if [ "$offline" -eq 1 ]; then
  # Execute the private copy that was verified even if the original changes.
  cp "$local_binary" "$binary"
else
  release="https://github.com/Helloyryr/yabs-ng/releases"
  if [ -n "${YABS_VERSION:-}" ]; then
    base_url="$release/download/$YABS_VERSION"
  else
    base_url="$release/latest/download"
  fi
  if [ -n "${YABS_MIRROR:-}" ]; then
    base_url="${YABS_MIRROR%/}/$base_url"
  fi
  name="yabs-ng-$target"
  status "Downloading $name..."
  fetch "$base_url/$name" "$binary"
  fetch "$base_url/SHA256SUMS" "$workdir/SHA256SUMS"
  checksum_entry "$workdir/SHA256SUMS" "$name"
  status "Verifying SHA256 checksum..."
fi

verify_sha256 "$binary"
chmod 700 "$binary"

if [ "${1:-}" = "--install" ]; then
  install_dir=${YABS_INSTALL_DIR:-/usr/local/bin}
  if [ ! -w "$install_dir" ]; then
    install_dir="${HOME:?HOME is required to install without root}/.local/bin"
    mkdir -p "$install_dir"
  fi
  install -m 755 "$binary" "$install_dir/yabs-ng"
  printf '\nInstalled verified yabs-ng to %s/yabs-ng\n' "$install_dir" >&2
  exit 0
fi

if [ "$offline" -eq 0 ]; then
  printf '\r\033[2K' >&2
fi
rc=0
case "${1:-}" in
  run|inspect-env|diff|verify|demo-verdict|--help|-h|--version|-V)
    run_child "$binary" "$@" || rc=$?
    ;;
  *)
    run_child "$binary" run "$@" || rc=$?
    ;;
esac
exit "$rc"
