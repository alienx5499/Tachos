#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SCRIPTS="$ROOT/scripts"
FIX="$ROOT/tests/fixtures"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

export PATH="$ROOT/tests/bin:$PATH"
export FLAGSMITH_API_URL="http://localhost:18101"
export FLAGSMITH_API_KEY_localhost_18101="fs_test.secret_not_real"
unset TACHOS_RESULTS_URL || true

pass=0
fail=0

assert_eq() {
  local label="$1" got="$2" want="$3"
  if [ "$got" = "$want" ]; then
    pass=$((pass + 1))
    echo "PASS: $label"
  else
    fail=$((fail + 1))
    echo "FAIL: $label (got='$got' want='$want')" >&2
  fi
}

assert_contains() {
  local label="$1" hay="$2" needle="$3"
  if printf '%s' "$hay" | grep -qF -- "$needle"; then
    pass=$((pass + 1))
    echo "PASS: $label"
  else
    fail=$((fail + 1))
    echo "FAIL: $label (missing '$needle' in '$hay')" >&2
  fi
}

json_get() {
  python3 -c 'import json,sys; d=json.load(sys.stdin); print(eval(sys.argv[1], {"d": d}))' "$1"
}

# 1. Preflight happy path
out="$(bash "$SCRIPTS/preflight.sh" "env_staging_key")"
assert_eq "preflight ok" "$(printf '%s' "$out" | json_get 'd["ok"]')" "True"
assert_eq "preflight cred var" "$(printf '%s' "$out" | json_get 'd["credential_var"]')" "FLAGSMITH_API_KEY_localhost_18101"

# 2. Preflight rejects /api/v1 suffix and missing key
set +e
err="$(FLAGSMITH_API_URL="http://localhost:18101/api/v1" bash "$SCRIPTS/preflight.sh" 2>&1 >/dev/null)"
rc=$?
set -e
assert_eq "preflight rejects /api/v1 rc" "$rc" "3"
assert_contains "preflight rejects /api/v1 msg" "$err" "/api/v1"

set +e
err="$( (unset FLAGSMITH_API_KEY_localhost_18101; bash "$SCRIPTS/preflight.sh") 2>&1 >/dev/null )"
rc=$?
set -e
assert_eq "preflight missing key rc" "$rc" "3"
assert_contains "preflight names host-scoped var" "$err" "FLAGSMITH_API_KEY_localhost_18101"

# 3. Find running experiment + variant without key warning
out="$(FAKE_SCENARIO=winner bash "$SCRIPTS/find.sh" "env_staging_key")"
assert_eq "find picks running exp" "$(printf '%s' "$out" | json_get 'd["id"]')" "1"
assert_eq "find no key warnings" "$(printf '%s' "$out" | json_get 'len(d.get("warnings", []))')" "0"

out="$(FAKE_SCENARIO=nokey bash "$SCRIPTS/find.sh" "env_staging_key")"
assert_contains "find warns variant without key" "$out" "without key"

# 4. Non-JSON HTML 200 trap
set +e
err="$(FAKE_SCENARIO=html200 bash "$SCRIPTS/find.sh" "env_staging_key" 2>&1 >/dev/null)"
rc=$?
set -e
assert_eq "html 200 exits non-zero" "$((rc != 0))" "1"
assert_contains "html 200 one-line error" "$err" "non-JSON"

# 5. Refresh happy path (polls until as_of moves) and 429 throttle
export FAKE_FLAGSMITH_STATE="$TMP/state_refresh.json"
out="$(FAKE_SCENARIO=winner REFRESH_POLL_MAX=3 REFRESH_POLL_SLEEP=0 bash "$SCRIPTS/refresh.sh" "env_staging_key" 1)"
assert_eq "refresh ok" "$(printf '%s' "$out" | json_get 'd["ok"]')" "True"
assert_eq "refresh as_of moved" "$(printf '%s' "$out" | json_get 'd["results_as_of"]')" "2026-11-27T06:45:00Z"
unset FAKE_FLAGSMITH_STATE

set +e
err="$(FAKE_SCENARIO=throttle429 bash "$SCRIPTS/refresh.sh" "env_staging_key" 1 2>&1 >/dev/null)"
rc=$?
set -e
assert_eq "429 throttle rc" "$rc" "6"
assert_contains "429 throttle wait time" "$err" "287"

# 6. Summary verdicts & <= 1 KB output cap
for scen in collecting winner srm guardrail; do
  out="$(FAKE_SCENARIO="$scen" bash "$SCRIPTS/summary.sh" "env_staging_key" 1)"
  bytes="${#out}"
  assert_eq "summary $scen <= 1024 bytes ($bytes)" "$((bytes <= 1024))" "1"
  got_verdict="$(printf '%s' "$out" | json_get 'd["verdict"]')"
  case "$scen" in
    collecting) assert_eq "collecting verdict" "$got_verdict" "keep_running" ;;
    winner)     assert_eq "winner verdict" "$got_verdict" "complete_and_rollout" ;;
    srm)        assert_eq "srm verdict" "$got_verdict" "stop_investigate" ;;
    guardrail)  assert_eq "guardrail verdict" "$got_verdict" "pause_guardrail" ;;
  esac
done

# 7. Summary with Tachos optional evidence (file:// URL for offline test)
out="$(FAKE_SCENARIO=winner TACHOS_RESULTS_URL="file://$FIX/tachos_guardrail.json" bash "$SCRIPTS/summary.sh" "env_staging_key" 1)"
assert_eq "tachos guardrail overrides winner" "$(printf '%s' "$out" | json_get 'd["verdict"]')" "pause_guardrail"
assert_eq "tachos summary <= 1024 bytes (${#out})" "$((${#out} <= 1024))" "1"

# Real 2.294 payload (variants keyed by name, no inference yet) + guard healthy, too early, gap below guardrail
out="$(FAKE_SCENARIO=real2294 TACHOS_RESULTS_URL="file://$FIX/tachos_live_healthy.json" bash "$SCRIPTS/summary.sh" "env_staging_key" 1)"
assert_eq "real payload: keep running below guardrail" "$(printf '%s' "$out" | json_get 'd["verdict"]')" "keep_running"
assert_eq "real payload: per-user mean read" "$(printf '%s' "$out" | json_get '[v["val"] for v in d["variants"] if v["k"]=="lazy"][0]')" "2180.0"
assert_eq "real payload: exposures read" "$(printf '%s' "$out" | json_get '[v["exp"] for v in d["variants"] if v["k"]=="eager"][0]')" "1046"

out="$(FAKE_SCENARIO=winner TACHOS_RESULTS_URL="file://$FIX/tachos_ready.json" bash "$SCRIPTS/summary.sh" "env_staging_key" 1)"
assert_eq "tachos ready + winner" "$(printf '%s' "$out" | json_get 'd["verdict"]')" "complete_and_rollout"

# 7b. One-call check runs every read step and keeps the 1 KB budget
out="$(FAKE_SCENARIO=winner bash "$SCRIPTS/check.sh" "env_staging_key" 2>&1)"
assert_eq "check.sh verdict" "$(printf '%s' "$out" | json_get 'd["verdict"]')" "complete_and_rollout"
assert_eq "check.sh <= 1024 bytes (${#out})" "$((${#out} <= 1024))" "1"
out="$(FAKE_SCENARIO=throttle429 bash "$SCRIPTS/check.sh" "env_staging_key" 2>&1)"
assert_eq "check.sh survives 429" "$(printf '%s' "$out" | json_get 'd.get("refresh","")[:9]')" "throttled"

# 8. Write safety: refused without confirmation, refused on mismatch, refused on prod without exact name
export FAKE_FLAGSMITH_LOG="$TMP/writes.log"
: > "$FAKE_FLAGSMITH_LOG"

set +e
err="$(FAKE_SCENARIO=winner bash "$SCRIPTS/act.sh" pause "env_staging_key" 1 2>&1 >/dev/null)"
rc=$?
set -e
assert_eq "write without confirm rc" "$rc" "5"
assert_eq "no write logged without confirm" "$(wc -l < "$FAKE_FLAGSMITH_LOG" | tr -d ' ')" "0"

set +e
err="$(FAKE_SCENARIO=prod bash "$SCRIPTS/act.sh" pause "LosEu5xWj2CxEmPw3u2tiQ" 1 --confirm-env "yes" 2>&1 >/dev/null)"
rc=$?
set -e
assert_eq "prod write with 'yes' refused" "$rc" "5"
assert_eq "no write logged on prod mismatch" "$(wc -l < "$FAKE_FLAGSMITH_LOG" | tr -d ' ')" "0"

set +e
err="$(FAKE_SCENARIO=prod bash "$SCRIPTS/act.sh" rollout "LosEu5xWj2CxEmPw3u2tiQ" "sv_visualizer_load" "eager" --confirm-env "staging" 2>&1 >/dev/null)"
rc=$?
set -e
assert_eq "prod rollout with wrong env refused" "$rc" "5"
assert_eq "no write logged on wrong env" "$(wc -l < "$FAKE_FLAGSMITH_LOG" | tr -d ' ')" "0"

# Dry run previews without writing
out="$(FAKE_SCENARIO=prod bash "$SCRIPTS/act.sh" complete "LosEu5xWj2CxEmPw3u2tiQ" 1 --dry-run)"
assert_eq "dry run ok" "$(printf '%s' "$out" | json_get 'd["dry_run"]')" "True"
assert_eq "dry run env_name" "$(printf '%s' "$out" | json_get 'd["env_name"]')" "Production"
assert_eq "no write logged on dry-run" "$(wc -l < "$FAKE_FLAGSMITH_LOG" | tr -d ' ')" "0"

# Dry run prints the exact calls and the state it would set, for every action, and writes nothing
export FAKE_FLAGSMITH_STATE="$TMP/state_dry.json"
out="$(FAKE_SCENARIO=winner bash "$SCRIPTS/act.sh" pause "env_staging_key" 1 --dry-run)"
assert_eq "dry pause command" "$(printf '%s' "$out" | json_get 'd["commands"][0]')" "flagsmith api -X POST api/v1/environments/env_staging_key/experiments/1/pause/"
assert_eq "dry pause verify call" "$(printf '%s' "$out" | json_get 'd["commands"][1]')" "flagsmith api api/v1/environments/env_staging_key/experiments/1/"
assert_eq "dry pause would" "$(printf '%s' "$out" | json_get 'd["would"]["status"]')" "paused"
assert_eq "dry pause before untouched" "$(printf '%s' "$out" | json_get 'd["before"]["status"]')" "running"
out="$(FAKE_SCENARIO=winner bash "$SCRIPTS/act.sh" rollout "env_staging_key" "sv_visualizer_load" "eager" --dry-run)"
assert_contains "dry rollout command" "$(printf '%s' "$out" | json_get 'd["command"]')" "--enable --weight eager=100 --weight lazy=0 --yes --json"
assert_eq "dry rollout would" "$(printf '%s' "$out" | json_get 'd["would"]["weights"]')" "{'eager': 100, 'lazy': 0}"
out="$(FAKE_SCENARIO=winner bash "$SCRIPTS/act.sh" rollout "env_staging_key" "sv_visualizer_load" "control" --dry-run)"
assert_eq "dry control rollout would" "$(printf '%s' "$out" | json_get 'd["would"]["weights"]')" "{'eager': 0, 'lazy': 0}"
# dry-run ignores a matching --confirm-env: preview still wins
out="$(FAKE_SCENARIO=winner bash "$SCRIPTS/act.sh" complete "env_staging_key" 1 --confirm-env "staging" --dry-run)"
assert_eq "dry run beats confirm" "$(printf '%s' "$out" | json_get 'd["dry_run"]')" "True"
assert_eq "no write logged on any dry-run" "$(wc -l < "$FAKE_FLAGSMITH_LOG" | tr -d ' ')" "0"
assert_eq "no state change on dry-run" "$([ -e "$FAKE_FLAGSMITH_STATE" ] && echo changed || echo untouched)" "untouched"
set +e
err="$(FAKE_SCENARIO=winner bash "$SCRIPTS/act.sh" rollout "env_staging_key" "sv_visualizer_load" "nope" --dry-run 2>&1 >/dev/null)"
rc=$?
set -e
assert_eq "dry rollout unknown winner rc" "$rc" "2"
assert_contains "dry rollout unknown winner msg" "$err" "not in variant keys"

# Pure plan logic: verify compares the re-read state with what was asked for
assert_eq "plan verify control rollout" "$(python3 "$SCRIPTS/_plan.py" verify '{"enabled":true,"weights":{"a":0,"b":0}}' '{"enabled":true,"weights":[{"key":"a","weight":0},{"key":"b","weight":0}]}' && echo yes || echo no)" "yes"
assert_eq "plan verify rejects half rollout" "$(python3 "$SCRIPTS/_plan.py" verify '{"enabled":true,"weights":{"a":100,"b":0}}' '{"enabled":true,"weights":[{"key":"a","weight":50},{"key":"b","weight":50}]}' && echo yes || echo no)" "no"
assert_eq "plan verify status" "$(python3 "$SCRIPTS/_plan.py" verify '{"status":"completed"}' '{"status":"paused"}' && echo yes || echo no)" "no"

# Confirmed write executes and re-reads state to verify
export FAKE_FLAGSMITH_STATE="$TMP/state_write.json"
out="$(FAKE_SCENARIO=winner bash "$SCRIPTS/act.sh" pause "env_staging_key" 1 --confirm-env "staging")"
assert_eq "confirmed pause ok" "$(printf '%s' "$out" | json_get 'd["ok"]')" "True"
assert_eq "confirmed pause verified" "$(printf '%s' "$out" | json_get 'd["after"]["status"]')" "paused"

out="$(FAKE_SCENARIO=winner bash "$SCRIPTS/act.sh" rollout "env_staging_key" "sv_visualizer_load" "eager" --confirm-env "staging")"
assert_eq "confirmed rollout ok" "$(printf '%s' "$out" | json_get 'd["ok"]')" "True"
assert_eq "confirmed rollout weight" "$(printf '%s' "$out" | json_get 'd["after"]["weights"][0]["weight"]')" "100"

out="$(FAKE_SCENARIO=winner bash "$SCRIPTS/act.sh" rollout "env_staging_key" "sv_visualizer_load" "control" --confirm-env "staging")"
assert_eq "confirmed control rollout verified" "$(printf '%s' "$out" | json_get 'd["verified"]')" "True"

# 9. Paused and completed experiments: no refresh (Flagsmith answers 400), verdict from last results
printf '{"exp_status": "paused"}' > "$TMP/state_paused.json"
out="$(FAKE_FLAGSMITH_STATE="$TMP/state_paused.json" FAKE_SCENARIO=winner bash "$SCRIPTS/check.sh" "env_staging_key" 2>&1)"
assert_eq "check paused verdict" "$(printf '%s' "$out" | json_get 'd["verdict"]')" "already_paused"
assert_eq "check paused skips refresh" "$(printf '%s' "$out" | json_get 'd["refresh"]')" "skipped: experiment is paused"
printf '{"exp_status": "completed"}' > "$TMP/state_done.json"
out="$(FAKE_FLAGSMITH_STATE="$TMP/state_done.json" FAKE_SCENARIO=winner bash "$SCRIPTS/check.sh" "env_staging_key" 2>&1)"
assert_eq "check completed verdict" "$(printf '%s' "$out" | json_get 'd["verdict"]')" "already_completed"

# 10. Experiment not found
set +e
err="$(FAKE_SCENARIO=winner bash "$SCRIPTS/check.sh" "env_staging_key" "no_such_test" 2>&1 >/dev/null)"
rc=$?
set -e
assert_eq "check not found rc" "$rc" "4"
assert_contains "check not found msg" "$err" "'no_such_test' not found"

# 11. Installer: idempotent, skips tests/evals, names the credential variable, never prints its value
proj="$TMP/proj"
mkdir -p "$proj"
out="$(bash "$SCRIPTS/install.sh" "$proj")"
assert_contains "install reports path" "$out" "installed: $proj/.claude/skills/flagsmith-experiment-health"
assert_contains "install sees CLI" "$out" "ok: flagsmith CLI 2.0.0"
assert_contains "install names credential var" "$out" "credential variable FLAGSMITH_API_KEY_localhost_18101 is set"
assert_eq "install never prints secret" "$(printf '%s' "$out" | grep -c 'secret_not_real' || true)" "0"
echo "stale" > "$proj/.claude/skills/flagsmith-experiment-health/stale.txt"
bash "$SCRIPTS/install.sh" "$proj" >/dev/null
assert_eq "install idempotent" "$(diff -r -x tests -x evals -x README.md "$ROOT" "$proj/.claude/skills/flagsmith-experiment-health" >/dev/null && echo same || echo differ)" "same"
assert_eq "install skips tests and evals" "$(LC_ALL=C ls "$proj/.claude/skills/flagsmith-experiment-health" | tr '\n' ' ')" "SKILL.md references scripts "
assert_eq "install leaves no stage dirs" "$(ls -A "$proj/.claude/skills" | tr '\n' ' ')" "flagsmith-experiment-health "
out="$(cd "$proj" && unset FLAGSMITH_API_KEY_localhost_18101 && FAKE_CLI_VERSION=1.9.0 bash "$SCRIPTS/install.sh")"
assert_contains "install warns old CLI" "$out" "warning: flagsmith CLI v2+ required (found 1.9.0)"
assert_contains "install warns missing var" "$out" "warning: missing host-scoped credential env var FLAGSMITH_API_KEY_localhost_18101"
out="$(HOME="$TMP/home" bash "$SCRIPTS/install.sh" --user)"
assert_contains "install --user" "$out" "installed: $TMP/home/.claude/skills/flagsmith-experiment-health"
out="$(bash "$proj/.claude/skills/flagsmith-experiment-health/scripts/install.sh" "$proj")"
assert_contains "install onto itself is a no-op" "$out" "already installed"
assert_eq "self install kept files" "$([ -f "$proj/.claude/skills/flagsmith-experiment-health/SKILL.md" ] && echo kept || echo lost)" "kept"

echo "---"
echo "Passed: $pass, Failed: $fail"
[ "$fail" -eq 0 ]
