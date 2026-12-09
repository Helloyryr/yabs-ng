#!/usr/bin/env bash
# ops/fleet-bench.sh — 极薄编排层：不触碰任何硬件解析与评分逻辑，只消费结构化退出码
# Exit codes from yabs-ng:
#   0 = pass
#   2 = stability downgrade gate triggered
#   diff 1 = invalid input or BREAKING envelope with --fail-on-drift
#   diff 2 = significant performance regression
set -euo pipefail

BASELINE="${1:?usage: $0 <baseline.json> <hosts.txt> [remote_bin]}"
HOSTS_FILE="${2:?usage: $0 <baseline.json> <hosts.txt> [remote_bin]}"
REMOTE_BIN="${3:-/usr/local/bin/yabs-ng}"
SEED="${YABS_SEED:-0x59414253}"
LOCAL_BIN="${YABS_LOCAL_BIN:-./target/release/yabs-ng}"

mkdir -p artifacts
failed=0

while IFS= read -r host; do
  [[ -z "$host" || "$host" == \#* ]] && continue
  ts="$(date -u +%Y%m%dT%H%M%SZ)"
  out="artifacts/${host}-${ts}.json"
  echo "[ORCH] Probing ${host} (seed=${SEED})..."

  set +e
  ssh -o BatchMode=yes -o ConnectTimeout=5 "$host" \
    "${REMOTE_BIN} run --seed ${SEED} --fail-on-downgrade --json-out -" > "$out"
  rc=$?
  set -e

  if [[ $rc -eq 2 ]]; then
    echo "[GATE] ${host}: stability downgrade triggered (exit=2), saved to ${out}" >&2
    failed=1
  elif [[ $rc -ne 0 ]]; then
    echo "[ERR ] ${host}: remote benchmark failed (exit=${rc})" >&2
    failed=1
    continue
  fi

  set +e
  "${LOCAL_BIN}" diff "${BASELINE}" "${out}" --mode regression --fail-on-drift --fail-on-regression 10
  drc=$?
  set -e
  if [[ $drc -ne 0 ]]; then
    echo "[DIFF] ${host}: drift/regression gate failed (exit=${drc})" >&2
    failed=1
  fi
done < "$HOSTS_FILE"

exit "$failed"
