#!/bin/sh
set -eu

mode=${1:?expected full, constrained, or arm64}
binary=${2:?expected yabs-ng binary path}
out=${3:?expected report directory}
mkdir -p "$out"
work=$(mktemp -d "${TMPDIR:-/tmp}/yabs-linux-e2e.XXXXXX")
trap 'if [ -d "$work" ]; then rmdir "$work"; fi' 0
export YABS_WIDTH=88

bench() {
    name=$1
    shift
    "$binary" run "$@" --offline --disk-dir "$work" --color never --json-out "$out/$name.json" \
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
    *)
        printf 'Unknown Linux E2E workload: %s\n' "$mode" >&2
        exit 2
        ;;
esac
rmdir "$work"
printf '%s: workload exited 0 and left no temporary files\n' "$mode"
