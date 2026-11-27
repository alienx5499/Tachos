#!/usr/bin/env bash
# One call for the whole read-only check: preflight, find, refresh, summary.
# Fewer agent turns means the agent re-reads its context fewer times.
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=_lib.sh
source "$DIR/_lib.sh"

if [ "${1:-}" = "--help" ] || [ "${1:-}" = "-h" ] || [ $# -lt 1 ]; then
  cat <<'EOF'
Usage: check.sh <env_key> [name_or_id]
Runs preflight, find, refresh and summary, then prints one compact JSON verdict.
A refresh throttle (429) is not fatal: the summary uses the last computed results.
Exit codes: as preflight/find/summary; 0 when a verdict was produced.
EOF
  [ $# -ge 1 ] && exit 0 || exit 2
fi
env_key="$1"
target="${2:-}"

bash "$DIR/preflight.sh" "$env_key" >/dev/null
found="$(bash "$DIR/find.sh" "$env_key" ${target:+"$target"})"
exp_id="$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["id"])' "$found")"

exp_status="$(python3 -c 'import json,sys; print(json.loads(sys.argv[1]).get("status") or "")' "$found")"

# Flagsmith answers 400 to a refresh on a paused or completed experiment; its last results stand.
refresh_rc=0
if [ "$exp_status" = "running" ]; then
  set +e
  refreshed="$(bash "$DIR/refresh.sh" "$env_key" "$exp_id" --no-exposures 2>&1)"
  refresh_rc=$?
  set -e
  [ "$refresh_rc" -eq 0 ] || [ "$refresh_rc" -eq 6 ] || die "$refresh_rc" "$refreshed"
fi

summary="$(bash "$DIR/summary.sh" "$env_key" "$exp_id")"

python3 - "$found" "$summary" "$refresh_rc" "$exp_status" <<'PY'
import json, sys
found, summary, rc, status = json.loads(sys.argv[1]), json.loads(sys.argv[2]), sys.argv[3], sys.argv[4]
if found.get("warnings"):
    summary["warnings"] = sorted(set(summary.get("warnings", []) + found["warnings"]))
if rc == "6":
    summary["refresh"] = "throttled: using the last computed results"
elif status != "running":
    summary["refresh"] = f"skipped: experiment is {status or 'not running'}"
print(json.dumps(summary, separators=(",", ":")))
PY
