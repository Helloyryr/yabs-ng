#!/usr/bin/env bash
# Run identical full workloads for all three terminal layouts on one platform.
set -euo pipefail
platform=$1
work="$RUNNER_TEMP/yabs-full"
mkdir -p "$work/test" "$work/out"
chmod 0777 "$work/test" "$work/out"

for variant in simple-88 audit-88 simple-50; do
    case "$variant" in
        simple-88) width=88; view=--simple ;;
        audit-88) width=88; view=--audit ;;
        simple-50) width=50; view=--simple ;;
    esac
    name="$platform-$variant"
    args=(run --full "$view" --offline --no-html --no-md --force-native-disk --disk-mb 64 --cpu-secs 2 --color never)
    export YABS_WIDTH="$width"
    case "$platform" in
        ubuntu)
            command=(target/release/yabs-ng "${args[@]}" --disk-dir "$work/test" --json-out "$work/out/$name.json")
            ;;
        alpine)
            command=(docker run --rm --network none -e "YABS_WIDTH=$width"
                -v "$PWD/dist/yabs-ng-x86_64-unknown-linux-musl:/usr/local/bin/yabs-ng:ro"
                -v "$work:/work" alpine:latest yabs-ng "${args[@]}" --disk-dir /work/test --json-out "/work/out/$name.json")
            ;;
        *) printf 'Unknown Linux contract platform: %s\n' "$platform" >&2; exit 2 ;;
    esac
    if ! "${command[@]}" > "$work/out/$name.txt" 2> "$work/out/$name.stderr"; then
        cat "$work/out/$name.stderr"
        printf '::error title=%s::Benchmark process failed to return a report\n' "$name"
        exit 1
    fi
    if ! result=$(/usr/bin/python3 ops/verify_report_contract.py "$work/out/$name.json" \
        --terminal "$work/out/$name.txt" --width "$width" --disk-dir "$work/test" --full --platform linux --strict-fields 2>&1); then
        printf '::error title=%s::%s\n' "$name" "${result//$'\n'/%0A}"
        exit 1
    fi
    printf '%s\n' "$result"
done
