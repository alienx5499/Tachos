#!/usr/bin/env bash
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=_lib.sh
source "$DIR/_lib.sh"

if [ "${1:-}" = "--help" ] || [ "${1:-}" = "-h" ]; then
  cat <<'EOF'
Usage: find.sh <env_key> [name_or_id]
Lists experiments and picks the named one or the single running experiment.
Exit codes: 0 ok, 1 API/non-JSON, 2 usage/ambiguous, 3 auth, 4 not found.
EOF
  exit 0
fi

[ $# -ge 1 ] || die 2 "usage: find.sh <env_key> [name_or_id]"
env_key="$1"
query="${2:-}"

resolve_api_context

jq_filter='.results // . | map({id,name,status,started_at,ended_at,flag:.feature.name,feature_id:.feature.id,control_value:.feature.initial_value,variants:(.feature.multivariate_options // [] | map({id,key,value:(.string_value // .integer_value // .boolean_value),weight:.default_percentage_allocation}))})'
raw="$(fs_api_call "api/v1/environments/${env_key}/experiments/" --jq "$jq_filter")"

python3 - "$raw" "$query" <<'PY'
import json, sys

exps = json.loads(sys.argv[1])
query = sys.argv[2].strip()

if not exps:
    sys.stderr.write("error: no experiments found in environment\n")
    sys.exit(4)

if query:
    if query.isdigit():
        qid = int(query)
        matches = [e for e in exps if e.get("id") == qid]
    else:
        ql = query.lower()
        matches = [e for e in exps if (e.get("name") or "").lower() == ql or (e.get("flag") or "").lower() == ql]
        if not matches:
            matches = [e for e in exps if ql in (e.get("name") or "").lower() or ql in (e.get("flag") or "").lower()]
    if not matches:
        sys.stderr.write(f"error: experiment '{query}' not found\n")
        sys.exit(4)
    if len(matches) > 1:
        ids = ",".join(f"{m['id']}:{m['name']}" for m in matches)
        sys.stderr.write(f"error: multiple experiments match '{query}': {ids}\n")
        sys.exit(2)
    picked = matches[0]
else:
    running = [e for e in exps if e.get("status") == "running"]
    if len(running) == 1:
        picked = running[0]
    elif len(running) > 1:
        ids = ",".join(f"{m['id']}:{m['name']}" for m in running)
        sys.stderr.write(f"error: multiple running experiments ({ids}); pass id or name\n")
        sys.exit(2)
    elif len(exps) == 1:
        picked = exps[0]
    else:
        sys.stderr.write("error: no single running experiment found; pass id or name\n")
        sys.exit(4)

warnings = []
for v in picked.get("variants") or []:
    if not v.get("key"):
        warnings.append("variant without key: exposures are not counted")
        break

picked["warnings"] = warnings
print(json.dumps(picked, separators=(",", ":")))
PY
