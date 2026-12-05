#!/bin/sh
# yabs-ng zero-trust bootstrapper (POSIX sh, no bash required)
# Verifies SHA256 against release SHA256SUMS before executing the static binary.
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

fetch() {
  url="$1"
  dest="$2"
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --connect-timeout 10 "$url" -o "$dest"
  elif command -v wget >/dev/null 2>&1; then
    wget -qO "$dest" --timeout=10 "$url"
  else
    echo "Error: neither curl nor wget is available." >&2
    exit 1
  fi
}

TMPDIR="$(mktemp -d)"
trap 'rm -rf "$TMPDIR"' EXIT INT TERM

fetch "${BASE_URL}/${BIN}" "${TMPDIR}/${BIN}"
fetch "${BASE_URL}/SHA256SUMS" "${TMPDIR}/SHA256SUMS"

# Strictly verify SHA256 before setting executable bit
if command -v sha256sum >/dev/null 2>&1; then
  (cd "$TMPDIR" && grep "  ${BIN}\$" SHA256SUMS | sha256sum -c - >/dev/null)
elif command -v shasum >/dev/null 2>&1; then
  (cd "$TMPDIR" && grep "  ${BIN}\$" SHA256SUMS | shasum -a 256 -c - >/dev/null)
else
  echo "Error: sha256sum/shasum not found; refusing to execute unverified binary." >&2
  exit 1
fi

chmod 755 "${TMPDIR}/${BIN}"

# Support installing to PATH via `--install`, otherwise run directly
if [ "${1:-}" = "--install" ]; then
  INSTALL_DIR="${YABS_INSTALL_DIR:-/usr/local/bin}"
  if [ ! -w "$INSTALL_DIR" ]; then
    INSTALL_DIR="${HOME}/.local/bin"
    mkdir -p "$INSTALL_DIR"
  fi
  cp "${TMPDIR}/${BIN}" "${INSTALL_DIR}/yabs-ng"
  chmod 755 "${INSTALL_DIR}/yabs-ng"
  echo "Installed verified yabs-ng (${TARGET}) to ${INSTALL_DIR}/yabs-ng"
  exit 0
fi

# Default to `run` subcommand when invoked with no args or option flags (e.g. --net)
case "${1:-}" in
  run|inspect-env|diff|verify|demo-verdict|--help|-h|--version|-V)
    exec "${TMPDIR}/${BIN}" "$@"
    ;;
  *)
    exec "${TMPDIR}/${BIN}" run "$@"
    ;;
esac
