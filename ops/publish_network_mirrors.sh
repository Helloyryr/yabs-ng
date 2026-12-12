#!/bin/sh
# Print a commit only when the manifest changes. The workflow owns the authenticated push.
set -eu

manifest=$1
ref=refs/heads/mirrors-data
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
parent=
if git ls-remote --exit-code --heads origin "$ref" >/dev/null; then
    git fetch --no-tags origin "$ref" >&2
    parent=$(git rev-parse FETCH_HEAD)
    if git show "$parent:mirrors-v1.json" > "$tmp/previous.json"; then
        if python3 - "$tmp/previous.json" "$manifest" <<'PY'
import json
from pathlib import Path
import sys
sys.path.insert(0, "ops")
from probe_network_mirrors import manifest_changed
try:
    previous = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
except (UnicodeError, json.JSONDecodeError):
    previous = None
current = json.loads(Path(sys.argv[2]).read_text(encoding="utf-8"))
sys.exit(manifest_changed(previous, current))
PY
        then
            # No output tells the caller to skip the push.
            exit 0
        fi
    fi
else
    status=$?
    # ls-remote returns 2 only when no remote ref matches.
    if [ "$status" -ne 2 ]; then exit "$status"; fi
fi

export GIT_INDEX_FILE="$tmp/index"
if [ -n "$parent" ]; then
    git read-tree "$parent"
else
    git read-tree --empty
fi
blob=$(git hash-object -w "$manifest")
git update-index --add --cacheinfo "100644,$blob,mirrors-v1.json"
tree=$(git write-tree)
set --
if [ -n "$parent" ]; then set -- -p "$parent"; fi
git -c user.name='github-actions[bot]' \
    -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
    commit-tree "$tree" "$@" -m "Update healthy public network mirrors"
