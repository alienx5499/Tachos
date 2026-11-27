#!/usr/bin/env bash
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=_lib.sh
source "$DIR/_lib.sh"

if [ "${1:-}" = "--help" ] || [ "${1:-}" = "-h" ]; then
  cat <<'EOF'
Usage: refresh.sh <env_key> <id> [--no-exposures]
Triggers results (and exposures) refresh and bounds-polls until as_of moves.
Exit codes: 0 ok, 1 API/400, 2 usage, 3 auth, 6 rate-limited (429).
EOF
  exit 0
fi

[ $# -ge 2 ] || die 2 "usage: refresh.sh <env_key> <id> [--no-exposures]"
env_key="$1"
exp_id="$2"
with_exposures=1
if [ "${3:-}" = "--no-exposures" ]; then
  with_exposures=0
fi

resolve_api_context

poll_max="${REFRESH_POLL_MAX:-5}"
poll_sleep="${REFRESH_POLL_SLEEP:-2}"

get_as_of() {
  local endpoint="$1" field="$2"
  fs_api_call "api/v1/environments/${env_key}/experiments/${exp_id}/${endpoint}/" \
    | python3 -c 'import json,sys; d=json.load(sys.stdin).get(sys.argv[1]) or {}; print(d.get("as_of") or "")' "$field"
}

prev_res_as_of="$(get_as_of results results)"

# POST refresh; 429 exits 6 immediately without looping faster than 5 min
FS_ALLOW_EMPTY=1 fs_api_call -X POST "api/v1/environments/${env_key}/experiments/${exp_id}/results/refresh/" >/dev/null

polls=0
new_res_as_of="$prev_res_as_of"
while [ "$polls" -lt "$poll_max" ]; do
  polls=$((polls + 1))
  [ "$poll_sleep" -gt 0 ] && sleep "$poll_sleep"
  new_res_as_of="$(get_as_of results results)"
  if [ -n "$new_res_as_of" ] && [ "$new_res_as_of" != "$prev_res_as_of" ]; then
    break
  fi
done

exp_as_of=""
exp_throttled=false
if [ "$with_exposures" -eq 1 ]; then
  set +e
  FS_ALLOW_EMPTY=1 fs_api_call -X POST "api/v1/environments/${env_key}/experiments/${exp_id}/exposures/refresh/" >/dev/null 2>&1
  exp_rc=$?
  set -e
  if [ "$exp_rc" -eq 6 ]; then
    exp_throttled=true
  fi
  exp_as_of="$(get_as_of exposures exposures || true)"
fi

stale=false
if [ -z "$new_res_as_of" ] || [ "$new_res_as_of" = "$prev_res_as_of" ]; then
  stale=true
fi

python3 - "$exp_id" "$new_res_as_of" "$exp_as_of" "$polls" "$stale" "$exp_throttled" <<'PY'
import json, sys
exp_id, res_as_of, exp_as_of, polls, stale, exp_th = sys.argv[1:7]
out = {
    "ok": True,
    "id": int(exp_id) if exp_id.isdigit() else exp_id,
    "results_as_of": res_as_of or None,
    "exposures_as_of": exp_as_of or None,
    "polls": int(polls),
    "stale": stale == "true",
}
if exp_th == "true":
    out["exposures_throttled"] = True
print(json.dumps(out, separators=(",", ":")))
PY
