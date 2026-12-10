#!/bin/sh
# Run with POSIX sh, dash, or BusyBox sh.
set -eu

bootstrap="$PWD/run.sh"
bootstrap_exec() {
  if [ "${YABS_TEST_BUSYBOX:-0}" = 1 ]; then
    exec busybox ash "$bootstrap" "$@"
  fi
  exec sh "$bootstrap" "$@"
}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' 0
mkdir "$tmp/bin" "$tmp/work" "$tmp/local files"
export YABS_TMPDIR="$tmp/work"
export PATH="$tmp/bin:$PATH"
for downloader in curl wget; do
  cat > "$tmp/bin/$downloader" <<'MOCK'
#!/bin/sh
printf '%s\n' called > "$YABS_TMPDIR/network-called"
exit 1
MOCK
  chmod 700 "$tmp/bin/$downloader"
done

binary="$tmp/local files/benchmark"
cat > "$binary" <<'MOCK'
#!/bin/sh
printf '%s\n' "$*"
MOCK
chmod 600 "$binary"

if command -v sha256sum >/dev/null 2>&1; then
  digest=$(sha256sum "$binary")
else
  digest=$(LC_ALL=C shasum -a 256 "$binary")
fi
digest=${digest%% *}
printf '%s  %s\n' "$digest" benchmark > "$tmp/local files/SHA256SUMS"
test "$(bootstrap_exec --offline-bin "$binary" --quick)" = "run --quick"
test "$(bootstrap_exec --offline-bin "$binary" --audit)" = "run --audit"
test "$(bootstrap_exec --offline-bin "$binary" run --audit --full)" = "run --audit --full"
test "$(bootstrap_exec --offline-bin "$binary" --sha256 "$digest" diff base target)" = "diff base target"

bad=0000000000000000000000000000000000000000000000000000000000000000
if (bootstrap_exec --offline-bin "$binary" --sha256 "$bad" --quick) > "$tmp/stdout" 2> "$tmp/stderr"; then
  echo "Mismatched checksum was accepted" >&2
  exit 1
fi
grep -q 'SHA256 mismatch' "$tmp/stderr"
test ! -s "$tmp/stdout"
test -z "$(ls -A "$YABS_TMPDIR")"
test -f "$binary"

cat > "$binary" <<'MOCK'
#!/bin/sh
trap 'exit 0' TERM
printf '%s\n' ready > "$YABS_TMPDIR/../ready"
while :; do sleep 1; done
MOCK
if command -v sha256sum >/dev/null 2>&1; then
  digest=$(sha256sum "$binary")
else
  digest=$(LC_ALL=C shasum -a 256 "$binary")
fi
digest=${digest%% *}
bootstrap_exec --offline-bin "$binary" --sha256 "$digest" --quick &
pid=$!
for second in 1 2 3 4 5; do
  [ ! -f "$tmp/ready" ] || break
  sleep 1
done
kill -s TERM "$pid"
rc=0
wait "$pid" || rc=$?
test "$rc" -eq 143
test -z "$(ls -A "$YABS_TMPDIR")"
test ! -e "$YABS_TMPDIR/network-called"
printf 'PASS %s offline verification, checksum rejection, TERM cleanup\n' "$0"
