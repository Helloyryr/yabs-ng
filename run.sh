#!/bin/sh
# yabs-ng zero-trust bootstrapper (POSIX sh, BusyBox/Alpine compatible)
# Verifies SHA256 against release SHA256SUMS and probes around noexec/SELinux before executing.
set -eu

REPO="Helloyryr/yabs-ng"
if [ -n "${YABS_VERSION:-}" ]; then
  BASE_URL="https://github.com/${REPO}/releases/download/${YABS_VERSION}"
else
  BASE_URL="https://github.com/${REPO}/releases/latest/download"
fi

if [ -n "${YABS_MIRROR:-}" ]; then
  BASE_URL="${YABS_MIRROR%/}/${BASE_URL}"
fi

OS="$(uname -s)"
if [ "$OS" != "Linux" ]; then
  echo "Error: yabs-ng prebuilt binaries target Linux (detected: ${OS})." >&2
  exit 1
fi

ARCH="$(uname -m)"
case "$ARCH" in
  x86_64|amd64)   TARGET="x86_64-unknown-linux-musl" ;;
  aarch64|arm64)  TARGET="aarch64-unknown-linux-musl" ;;
  riscv64)        TARGET="riscv64gc-unknown-linux-musl" ;;
  *)
    echo "Error: unsupported Linux architecture '${ARCH}'." >&2
    exit 1
    ;;
esac

BIN="yabs-ng-${TARGET}"

status() {
  printf '\r\033[2K[yabs-ng] %s' "$1" >&2
}

fetch() {
  url="$1"
  dest="$2"
  if command -v curl >/dev/null 2>&1; then
    if ! curl -fsSL --connect-timeout 10 --retry 2 --retry-delay 1 "$url" -o "$dest"; then
      echo "" >&2
      echo "Error: failed to download ${url}" >&2
      echo "Hint: check DNS / IPv4-IPv6 connectivity to github.com (IPv6-only hosts may need NAT64/DNS64 or YABS_MIRROR=<proxy-prefix>)." >&2
      exit 1
    fi
  elif command -v wget >/dev/null 2>&1; then
    if ! wget -qO "$dest" -T 10 "$url"; then
      echo "" >&2
      echo "Error: failed to download ${url}" >&2
      echo "Hint: check DNS / IPv4-IPv6 connectivity to github.com or set YABS_MIRROR=<proxy-prefix>." >&2
      exit 1
    fi
  else
    echo "" >&2
    echo "Error: neither curl nor wget is available." >&2
    exit 1
  fi
}

pick_exec_tmpdir() {
  for base in \
    "${YABS_TMPDIR:-}" \
    "${XDG_RUNTIME_DIR:-}" \
    "/tmp" \
    "/dev/shm" \
    "${HOME:+${HOME}/.cache/yabs-ng}" \
    "${PWD}/.yabs-ng-tmp"
  do
    [ -n "$base" ] || continue
    mkdir -p "$base" 2>/dev/null || continue
    cand=""
    if command -v mktemp >/dev/null 2>&1; then
      cand="$(mktemp -d "${base%/}/yabs-ng.XXXXXX" 2>/dev/null)" || cand=""
    fi
    if [ -z "$cand" ]; then
      cand="${base%/}/yabs-ng.$$"
      mkdir -p "$cand" 2>/dev/null || continue
    fi
    probe="${cand}/.exec-probe"
    if printf '#!/bin/sh\nexit 0\n' > "$probe" 2>/dev/null \
      && chmod 700 "$probe" 2>/dev/null \
      && "$probe" >/dev/null 2>&1; then
      rm -f "$probe"
      printf '%s\n' "$cand"
      return 0
    fi
    rm -rf "$cand" 2>/dev/null || true
  done
  echo "Error: no writable and executable temporary directory found (check noexec/SELinux or set YABS_TMPDIR)." >&2
  return 1
}

verify_sha256() {
  expected=""
  while read -r hash fname; do
    fname="${fname#\*}"
    if [ "$fname" = "$BIN" ]; then
      expected="$hash"
      break
    fi
  done < "${TMPDIR}/SHA256SUMS"

  if [ -z "$expected" ]; then
    echo "" >&2
    echo "Error: checksum entry for ${BIN} not found in SHA256SUMS." >&2
    exit 1
  fi

  if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "${TMPDIR}/${BIN}")"
    actual="${actual%% *}"
  elif command -v shasum >/dev/null 2>&1; then
    actual="$(shasum -a 256 "${TMPDIR}/${BIN}")"
    actual="${actual%% *}"
  elif command -v busybox >/dev/null 2>&1 && busybox sha256sum /dev/null >/dev/null 2>&1; then
    actual="$(busybox sha256sum "${TMPDIR}/${BIN}")"
    actual="${actual%% *}"
  elif command -v openssl >/dev/null 2>&1; then
    actual="$(openssl dgst -sha256 "${TMPDIR}/${BIN}")"
    actual="${actual##* }"
  else
    echo "" >&2
    echo "Error: sha256sum/shasum/busybox/openssl not found; refusing to execute unverified binary." >&2
    exit 1
  fi

  if [ "$actual" != "$expected" ]; then
    echo "" >&2
    echo "Error: SHA256 mismatch for ${BIN} (expected ${expected}, got ${actual})." >&2
    exit 1
  fi
}

TMPDIR="$(pick_exec_tmpdir)"
trap 'rm -rf "$TMPDIR"' EXIT INT TERM

status "Downloading ${BIN}..."
fetch "${BASE_URL}/${BIN}" "${TMPDIR}/${BIN}"
status "Verifying SHA256 checksum..."
fetch "${BASE_URL}/SHA256SUMS" "${TMPDIR}/SHA256SUMS"

verify_sha256
chmod 755 "${TMPDIR}/${BIN}"

if [ "${1:-}" = "--install" ]; then
  INSTALL_DIR="${YABS_INSTALL_DIR:-/usr/local/bin}"
  if [ ! -w "$INSTALL_DIR" ]; then
    INSTALL_DIR="${HOME}/.local/bin"
    mkdir -p "$INSTALL_DIR"
  fi
  cp "${TMPDIR}/${BIN}" "${INSTALL_DIR}/yabs-ng"
  chmod 755 "${INSTALL_DIR}/yabs-ng"
  printf '\r\033[2KInstalled verified yabs-ng (%s) to %s/yabs-ng\n' "$TARGET" "$INSTALL_DIR" >&2
  exit 0
fi

printf '\r\033[2K' >&2

set +e
case "${1:-}" in
  run|inspect-env|diff|verify|demo-verdict|--help|-h|--version|-V)
    "${TMPDIR}/${BIN}" "$@"
    rc=$?
    ;;
  *)
    "${TMPDIR}/${BIN}" run "$@"
    rc=$?
    ;;
esac
set -e
exit "$rc"
