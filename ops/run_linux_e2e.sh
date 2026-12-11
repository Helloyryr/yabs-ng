#!/bin/sh
set -eu

mode=${1:?expected full, constrained, arm64, or disk-safety}
binary=${2:?expected yabs-ng binary path}
out=${3:?expected report directory}
mkdir -p "$out"
work=$(mktemp -d "${TMPDIR:-/tmp}/yabs-linux-e2e.XXXXXX")
trap 'if [ -d "$work" ]; then rmdir "$work"; fi' 0
export YABS_WIDTH=88
disk_directory=$work

bench() {
    name=$1
    shift
    "$binary" run "$@" --offline --disk-dir "$disk_directory" --color never --json-out "$out/$name.json" \
        > "$out/$name.txt" 2> "$out/$name.stderr"
}

case "$mode" in
    full)
        bench full --full --disk-size 32 --html-out "$out/full.html" --md-out "$out/full.md"
        ;;
    constrained)
        status=0
        bench lowram --full --no-html --no-md || status=$?
        cat /sys/fs/cgroup/memory.events > "$out/lowram.memory-events"
        test "$status" -eq 0
        ;;
    arm64)
        "$binary" inspect-env > "$out/arm64-env.json"
        awk '/^Features[[:space:]]*:/{print}' /proc/cpuinfo > "$out/arm64-features.txt"
        bench arm64-quick --quick --disk-size 32
        bench arm64-audit --audit --skip-mem --skip-disk
        ;;
    disk-safety)
        # Leave 140 MiB available so the small-volume reserve leaves less
        # than the 32 MiB minimum workload.
        dd if=/dev/zero of=/small/fixture bs=1M count=160
        disk_directory=/small
        bench low-disk --audit --skip-mem --cpu-secs 2 --disk-size 2048 --no-html --no-md
        test "$(ls -A /small)" = fixture
        test "$(wc -c < /small/fixture)" -eq 167772160
        rm -f /small/fixture
        echo '300 MiB tmpfs with 140 MiB free: fixture unchanged and no benchmark files'

        disk_directory=/large
        bench resized-disk --audit --skip-mem --cpu-secs 2 --disk-size 2048 --no-html --no-md
        test -z "$(ls -A /large)"
        echo '640 MiB tmpfs: no benchmark files remain'

        rc=0
        "$binary" run --offline --disk-dir /sys > "$out/read-only.txt" 2> "$out/read-only.stderr" || rc=$?
        test "$rc" -eq 2
        test ! -s "$out/read-only.txt"
        grep -F 'Choose an existing writable directory' "$out/read-only.stderr"
        ;;
    *)
        printf 'Unknown Linux E2E workload: %s\n' "$mode" >&2
        exit 2
        ;;
esac
rmdir "$work"
printf '%s: workload exited 0 and left no temporary files\n' "$mode"
