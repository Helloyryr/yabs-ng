#!/bin/sh
# yabs-ng zero-trust bootstrapper (POSIX sh, no bash required)
# Verifies SHA256 against release SHA256SUMS and probes around noexec/SELinux before executing.
set -eu

REPO="Helloyryr/yabs-ng"
if [ -n "${YABS_VERSION:-}" ]; then
  BASE_URL="https://github.com/${REPO}/releases/download/${YABS_VERSION}"
else
  BASE_URL="https://github.com/${REPO}/releases/latest/download"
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
    curl -fsSL --connect-timeout 10 "$url" -o "$dest"
  elif command -v wget >/dev/null 2>&1; then
    wget -qO "$dest" --timeout=10 "$url"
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
    cand="$(mktemp -d "${base%/}/yabs-ng.XXXXXX" 2>/dev/null || true)"
    if [ -z "$cand" ]; then
      cand="${base\%/}/yabs-ng.$$"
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

TMPDIR="$(pick_exec_tmpdir)"
trap 'rm -rf "$TMPDIR"' EXIT INT TERM

status "Downloading ${BIN}..."
fetch "${BASE_URL}/${BIN}" "${TMPDIR}/${BIN}"
status "Verifying SHA256 checksum..."
fetch "${BASE_URL}/SHA256SUMS" "${TMPDIR}/SHA256SUMS"

if command -v sha256sum >/dev/null 2>&1; then
  (cd "$TMPDIR" && grep "  ${BIN}\$" SHA256SUMS | sha256sum -c - >/dev/null)
elif command -v shasum >/dev/null 2>&1; then
  (cd "$TMPDIR" && grep "  ${BIN}\$" SHA256SUMS | shasum -a 256 -c - >/dev/null)
else
  echo "" >&2
  echo "Error: sha256sum/shasum not found; refusing to execute unverified binary." >&2
  exit 1
fi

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

rc=0
case "${1:-}" in
  run|inspect-env|diff|verify|demo-verdict|--help|-h|--version|-V)
    "${TMPDIR}/${BIN}" "$@" \vert{}\vert{} rc=$?
    ;;
  *)
    "${TMPDIR}/${BIN}" run "$@" \vert{}\vert{} rc=$?
    ;;
esac
exit "$rc"
