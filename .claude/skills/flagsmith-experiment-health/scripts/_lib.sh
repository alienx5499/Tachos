#!/usr/bin/env bash
# Shared helpers for flagsmith-experiment-health scripts.

export FLAGSMITH_NO_INPUT=1

die() {
  local code="$1"
  shift
  local msg
  msg="$(printf '%s' "$*" | tr '\r\n' ' ' | sed 's/  */ /g; s/^ //; s/ $//')"
  printf 'error: %s\n' "$msg" >&2
  exit "$code"
}

require_json() {
  local raw="$1"
  [ -n "$raw" ] || die 1 "empty response from server"
  local first
  first="$(printf '%s' "$raw" | sed -e 's/^[[:space:]]*//' | head -c 1)"
  if [ "$first" = "<" ]; then
    die 1 "non-JSON HTML response from server (check API URL and path)"
  fi
  printf '%s' "$raw" | python3 -c 'import json,sys; json.load(sys.stdin)' 2>/dev/null \
    || die 1 "invalid JSON response from server"
}

resolve_api_context() {
  local url="${FLAGSMITH_API_URL:-https://api.flagsmith.com}"
  url="${url%/}"
  case "$url" in
    */api/v1)
      die 3 "FLAGSMITH_API_URL must not end with /api/v1 (got $url)"
      ;;
  esac
  API_URL="$url"

  # Extract host[:port] to match Flagsmith CLI envcred.go rules
  local hostport="${url#*://}"
  hostport="${hostport%%/*}"

  if [ "$hostport" = "api.flagsmith.com" ]; then
    if [ -n "${FLAGSMITH_API_KEY:-}" ]; then
      CRED_VAR="FLAGSMITH_API_KEY"
    elif [ -n "${FLAGSMITH_ACCESS_TOKEN:-}" ]; then
      CRED_VAR="FLAGSMITH_ACCESS_TOKEN"
    else
      CRED_VAR="keyring"
    fi
  else
    local mangled
    mangled="$(printf '%s' "$hostport" | sed 's/-/\_\_/g; s/\./_/g; s/:/_/g')"
    local key_var="FLAGSMITH_API_KEY_${mangled}"
    local tok_var="FLAGSMITH_ACCESS_TOKEN_${mangled}"
    local key_val="" tok_val=""
    key_val="$(printenv "$key_var" 2>/dev/null || true)"
    tok_val="$(printenv "$tok_var" 2>/dev/null || true)"
    if [ -n "$key_val" ]; then
      CRED_VAR="$key_var"
    elif [ -n "$tok_val" ]; then
      CRED_VAR="$tok_var"
    else
      die 3 "missing host-scoped credential env var $key_var for $API_URL"
    fi
  fi
}

fs_api_call() {
  local err_file out rc
  err_file="$(mktemp)"
  set +e
  out="$(flagsmith api "$@" 2>"$err_file")"
  rc=$?
  set -e
  local err_txt=""
  if [ -s "$err_file" ]; then
    err_txt="$(cat "$err_file")"
  fi
  rm -f "$err_file"

  if [ "$rc" -ne 0 ]; then
    if printf '%s' "$err_txt" | grep -qiE '429|throttl'; then
      local wait_s
      wait_s="$(printf '%s' "$err_txt" | grep -oE '[0-9]+(\.[0-9]+)?' | tail -n 1 || true)"
      die 6 "rate limited (429); retry after ${wait_s:-300}s (min 5 min between refreshes)"
    fi
    die 1 "${err_txt:-flagsmith api failed with exit $rc}"
  fi
  # 202 refresh replies have no body; callers that expect that set FS_ALLOW_EMPTY=1.
  if [ -z "$out" ] && [ "${FS_ALLOW_EMPTY:-0}" = "1" ]; then
    return 0
  fi
  require_json "$out"
  printf '%s' "$out"
}
