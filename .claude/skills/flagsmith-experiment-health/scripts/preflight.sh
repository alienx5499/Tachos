#!/usr/bin/env bash
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=_lib.sh
source "$DIR/_lib.sh"

if [ "${1:-}" = "--help" ] || [ "${1:-}" = "-h" ]; then
  cat <<'EOF'
Usage: preflight.sh [env_key]
Checks CLI v2+, API URL, credentials, server reachability, and JSON responses.
Exit codes: 0 ok, 1 API/non-JSON error, 2 usage, 3 missing CLI/auth/URL.
EOF
  exit 0
fi

env_key="${1:-}"

command -v flagsmith >/dev/null 2>&1 || die 3 "flagsmith CLI not found (install @flagsmith/cli@2.0.0)"
ver_raw="$(flagsmith --version 2>&1 || true)"
ver="$(printf '%s' "$ver_raw" | grep -oE '[0-9]+\.[0-9]+\.[0-9]+' | head -n 1 || true)"
[ -n "$ver" ] || die 3 "could not parse flagsmith --version ($ver_raw)"
major="${ver%%.*}"
[ "$major" -ge 2 ] 2>/dev/null || die 3 "flagsmith CLI v2+ required (found $ver)"

resolve_api_context

auth_json="$(flagsmith auth status --json 2>&1 || true)"
require_json "$auth_json"

# Prove API reachability and valid credentials with a tiny filtered read
orgs_count="$(fs_api_call "api/v1/organisations/" --jq 'length')"

ver_info="$(fs_api_call "version/" --jq '{image_tag,experimentation_enabled}')"
env_info="null"
if [ -n "$env_key" ]; then
  env_info="$(fs_api_call "api/v1/environments/${env_key}/" --jq '{name,api_key,minimum_change_request_approvals}')"
fi

python3 - "$ver" "$API_URL" "$CRED_VAR" "$orgs_count" "$ver_info" "$env_info" <<'PY'
import json, sys

cli_ver, api_url, cred_var, orgs_count, ver_raw, env_raw = sys.argv[1:7]
ver_obj = json.loads(ver_raw)
env_obj = json.loads(env_raw)
srv_ver = ver_obj.get("image_tag")
exp_on = ver_obj.get("experimentation_enabled")

out = {
    "ok": True,
    "cli_version": cli_ver,
    "api_url": api_url,
    "credential_var": cred_var,
    "orgs": int(orgs_count) if str(orgs_count).isdigit() else orgs_count,
    "server_version": srv_ver,
    "experimentation_enabled": exp_on,
}
if env_obj is not None:
    out["environment"] = env_obj
print(json.dumps(out, separators=(",", ":")))
PY
