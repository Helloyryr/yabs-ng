#!/usr/bin/env bash
set -euo pipefail

log="$(mktemp)"
trap 'rm -f "$log"' EXIT
if cargo test --workspace --locked --color never > "$log" 2>&1; then
  cat "$log"
else
  cat "$log"
  # Publish the failing test names and assertions in the check annotation.
  # Raw Actions logs may require sign-in even when the repository is public.
  python3 - "$log" <<'PY'
from pathlib import Path
import sys

lines = Path(sys.argv[1]).read_text(errors="replace").splitlines()
failed = [i for i, line in enumerate(lines) if line == "failures:"]
excerpt = lines[failed[0]:] if failed else lines[-35:]
message = "\n".join(excerpt[-45:])[-5000:]
message = message.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")
print(f"::error title=Workspace tests failed::{message}")
PY
  exit 1
fi
