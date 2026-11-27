#!/usr/bin/env bash
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=_lib.sh
source "$DIR/_lib.sh"

if [ "${1:-}" = "--help" ] || [ "${1:-}" = "-h" ]; then
  cat <<'EOF'
Usage:
  act.sh pause <env_key> <exp_id> [--confirm-env <env_name>] [--dry-run]
  act.sh complete <env_key> <exp_id> [--confirm-env <env_name>] [--dry-run]
  act.sh rollout <env_key> <flag> <winner_key_or_control> [--confirm-env <env_name>] [--dry-run]
Refuses any write unless --confirm-env matches the exact environment name.
--dry-run reads only and prints the exact CLI calls ("commands") and the state it would set ("would").
Exit codes: 0 ok, 1 API error, 2 usage, 3 auth, 5 confirmation refused.
EOF
  exit 0
fi

[ $# -ge 3 ] || die 2 "usage: act.sh <pause|complete|rollout> <env_key> <target> [opts]"
action="$1"
env_key="$2"
target="$3"
shift 3

winner=""
if [ "$action" = "rollout" ]; then
  [ $# -ge 1 ] || die 2 "usage: act.sh rollout <env_key> <flag> <winner_key_or_control> [--confirm-env <name>]"
  winner="$1"
  shift
fi

confirm_env=""
dry_run=0
while [ $# -gt 0 ]; do
  case "$1" in
    --confirm-env)
      [ $# -ge 2 ] || die 2 "--confirm-env requires environment name"
      confirm_env="$2"
      shift 2
      ;;
    --dry-run)
      dry_run=1
      shift
      ;;
    *)
      die 2 "unknown option: $1"
      ;;
  esac
done

case "$action" in
  pause|complete|rollout) ;;
  *) die 2 "invalid action '$action' (expected pause|complete|rollout)" ;;
esac

resolve_api_context

# Always inspect environment name first
env_json="$(fs_api_call "api/v1/environments/${env_key}/" --jq '{name,api_key,project,minimum_change_request_approvals}')"
env_name="$(python3 -c 'import json,sys; print(json.loads(sys.argv[1]).get("name",""))' "$env_json")"
# Flag commands need the project; take it from the environment so no config file is required.
project_id="$(python3 -c 'import json,sys; print(json.loads(sys.argv[1]).get("project") or "")' "$env_json")"
[ -n "$env_name" ] || die 1 "could not read environment name for $env_key"

# Read before state and build the exact CLI calls; decisions live in _plan.py (pure, no I/O)
flag_raw=""
if [ "$action" = "pause" ] || [ "$action" = "complete" ]; then
  before_json="$(fs_api_call "api/v1/environments/${env_key}/experiments/${target}/" --jq '{id,name,status}')"
  cmd_preview="flagsmith api -X POST api/v1/environments/${env_key}/experiments/${target}/${action}/"
  verify_preview="flagsmith api api/v1/environments/${env_key}/experiments/${target}/"
else
  flag_raw="$(flagsmith flag get "$target" --project "$project_id" --environment "$env_key" --json 2>&1 || true)"
  require_json "$flag_raw"
  before_json="$(python3 "$DIR/_plan.py" flag-state "$flag_raw")"
  rollout_args="$(python3 "$DIR/_plan.py" rollout-args "$flag_raw" "$winner")"
  cmd_preview="flagsmith flag update ${target} --project ${project_id} --environment ${env_key} ${rollout_args} --yes --json"
  verify_preview="flagsmith flag get ${target} --project ${project_id} --environment ${env_key} --json"
fi
expected_json="$(python3 "$DIR/_plan.py" expect "$action" "$flag_raw" "$winner")"

if [ "$dry_run" -eq 1 ]; then
  # Reads only: nothing above writes, and nothing below runs.
  python3 - "$action" "$env_name" "$cmd_preview" "$verify_preview" "$before_json" "$expected_json" <<'PY'
import json, sys
action, env_name, cmd, verify, before, would = sys.argv[1:7]
print(json.dumps({
    "ok": False,
    "dry_run": True,
    "env_name": env_name,
    "action": action,
    "command": cmd,
    "commands": [cmd, verify],
    "before": json.loads(before),
    "would": json.loads(would),
}, separators=(",", ":")))
PY
  exit 0
fi

# Confirmation gate: exact environment name must be typed by user (never --no-input)
[ -n "$confirm_env" ] || die 5 "confirmation required for env '$env_name'; pass --confirm-env \"$env_name\" after user confirms (command: $cmd_preview)"
if [ "$confirm_env" != "$env_name" ]; then
  die 5 "--confirm-env '$confirm_env' does not match environment name '$env_name'"
fi

# Execute write and re-read state to verify
if [ "$action" = "pause" ] || [ "$action" = "complete" ]; then
  fs_api_call -X POST "api/v1/environments/${env_key}/experiments/${target}/${action}/" >/dev/null
  after_json="$(fs_api_call "api/v1/environments/${env_key}/experiments/${target}/" --jq '{id,name,status}')"
else
  # shellcheck disable=SC2086
  err_file="$(mktemp)"
  set +e
  flag_out="$(flagsmith flag update "$target" --project "$project_id" --environment "$env_key" $rollout_args --yes --json 2>"$err_file")"
  rc=$?
  set -e
  err_txt="$(cat "$err_file" || true)"
  rm -f "$err_file"
  [ "$rc" -eq 0 ] || die 1 "${err_txt:-flagsmith flag update failed}"
  require_json "$flag_out"

  after_raw="$(flagsmith flag get "$target" --project "$project_id" --environment "$env_key" --json 2>&1 || true)"
  require_json "$after_raw"
  after_json="$(python3 "$DIR/_plan.py" flag-state "$after_raw")"
fi

# Verified means the re-read state matches what was asked for, not that the command exited 0.
verified=false
python3 "$DIR/_plan.py" verify "$expected_json" "$after_json" && verified=true
python3 - "$action" "$env_name" "$before_json" "$after_json" "$verified" <<'PY'
import json, sys
action, env_name, before, after, verified = sys.argv[1], sys.argv[2], json.loads(sys.argv[3]), json.loads(sys.argv[4]), sys.argv[5] == "true"
print(json.dumps({"ok": verified, "action": action, "env_name": env_name, "before": before, "after": after,
                  "verified": verified}, separators=(",", ":")))
PY
[ "$verified" = true ]
