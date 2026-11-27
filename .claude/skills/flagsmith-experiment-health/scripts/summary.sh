#!/usr/bin/env bash
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=_lib.sh
source "$DIR/_lib.sh"

if [ "${1:-}" = "--help" ] || [ "${1:-}" = "-h" ]; then
  cat <<'EOF'
Usage: summary.sh <env_key> <id>
Reads Flagsmith results/exposures (and TACHOS_RESULTS_URL if set) and prints <=1KB JSON verdict.
Exit codes: 0 ok, 1 API/non-JSON, 2 usage, 3 auth.
EOF
  exit 0
fi

[ $# -ge 2 ] || die 2 "usage: summary.sh <env_key> <id>"
env_key="$1"
exp_id="$2"

resolve_api_context

detail_jq='{id,name,status,started_at,ended_at,feature:{name:.feature.name,initial_value:.feature.initial_value,variants:(.feature.multivariate_options // [] | map({key,value:(.string_value // .integer_value // .boolean_value),weight:.default_percentage_allocation}))},metrics:(.metrics // [] | map({id,metric,metric_name,aggregation,direction,expected_direction}))}'
results_jq='{results:(if .results == null then null else {as_of:.results.as_of,is_final:.results.is_final,last_error_at:.results.last_error_at,srm_p_value:.results.payload.srm_p_value,quarantined_identities:(.results.payload.quarantined_identities // .results.payload.quarantined_count // 0),metrics:(.results.payload.metrics // [])} end)}'
exposures_jq='{exposures:(if .exposures == null then null else {as_of:.exposures.as_of,quarantined_identities:(.exposures.payload.quarantined_identities // 0),variants:(.exposures.payload.variants // [])} end)}'

detail_json="$(fs_api_call "api/v1/environments/${env_key}/experiments/${exp_id}/" --jq "$detail_jq")"
results_json="$(fs_api_call "api/v1/environments/${env_key}/experiments/${exp_id}/results/" --jq "$results_jq")"
exposures_json="$(fs_api_call "api/v1/environments/${env_key}/experiments/${exp_id}/exposures/" --jq "$exposures_jq")"

tachos_json="null"
if [ -n "${TACHOS_RESULTS_URL:-}" ]; then
  turl="${TACHOS_RESULTS_URL%/}"
  fetch_tachos() {
    local u="$1"
    if [[ "$u" == file://* ]]; then
      cat "${u#file://}" 2>/dev/null || true
    elif command -v curl >/dev/null 2>&1; then
      curl -fsS -m 5 "$u" 2>/dev/null || true
    else
      python3 -c 'import urllib.request,sys; print(urllib.request.urlopen(sys.argv[1], timeout=5).read().decode())' "$u" 2>/dev/null || true
    fi
  }
  t_raw="$(fetch_tachos "$turl")"
  if [ -z "$t_raw" ] && [[ "$turl" != */results ]] && [[ "$turl" != file://* ]]; then
    t_raw="$(fetch_tachos "${turl}/results")"
  fi
  if [ -n "$t_raw" ]; then
    require_json "$t_raw"
    tachos_json="$t_raw"
  else
    die 1 "failed to fetch TACHOS_RESULTS_URL ($turl)"
  fi
fi

python3 - "$env_key" "$detail_json" "$results_json" "$exposures_json" "$tachos_json" <<'PY'
import json, sys

env_key = sys.argv[1]
detail = json.loads(sys.argv[2])
res_wrap = json.loads(sys.argv[3])
exp_wrap = json.loads(sys.argv[4])
tachos = json.loads(sys.argv[5])

exp_id = detail.get("id")
flag = (detail.get("feature") or {}).get("name")
control_val = (detail.get("feature") or {}).get("initial_value")
status = detail.get("status")
started = (detail.get("started_at") or "")[:10] or None

warnings = []
for v in (detail.get("feature") or {}).get("variants") or []:
    if not v.get("key"):
        warnings.append("variant without key: exposures are not counted")
        break

res = res_wrap.get("results")
exp_data = exp_wrap.get("exposures")

srm_p = res.get("srm_p_value") if res else None
quarantined = (res or {}).get("quarantined_identities")
if quarantined is None and exp_data:
    quarantined = exp_data.get("quarantined_identities")

metric_meta = {m.get("metric") if isinstance(m.get("metric"), int) else m.get("id"): m for m in detail.get("metrics") or []}

def norm_variants(m):
    """Flagsmith returns variants as a list (newer) or a dict keyed by variant (2.294)."""
    raw = m.get("variants") or []
    inf = m.get("inference") or {}
    items = raw.items() if isinstance(raw, dict) else [((v.get("variant_key") or v.get("key") or v.get("variant")), v) for v in raw]
    out = []
    for key, v in items:
        n = v.get("n", v.get("exposures", v.get("count", 0))) or 0
        mean = v.get("mean")
        if mean is None and n and isinstance(v.get("sum"), (int, float)):
            mean = v["sum"] / n
        i = (inf.get(key) if isinstance(inf, dict) else None) or {}
        ctw = i.get("chance_to_win", i.get("chance_to_beat_control", i.get("probability_to_be_best", v.get("chance_to_win"))))
        ci = i.get("credible_interval") or i.get("ci") or [v.get("ci_low"), v.get("ci_high")]
        out.append({"key": key, "exposures": n, "mean": mean, "chance_to_win": ctw,
                    "ci_low": ci[0] if isinstance(ci, (list, tuple)) and ci else None,
                    "ci_high": ci[1] if isinstance(ci, (list, tuple)) and len(ci) > 1 else None,
                    "conversions": v.get("conversions")})
    return out

metrics = []
for m in (res or {}).get("metrics") or []:
    meta = metric_meta.get(m.get("metric_id"), {})
    metrics.append({"name": m.get("metric_name") or m.get("name") or meta.get("metric_name"),
                    "aggregation": m.get("aggregation") or meta.get("aggregation"),
                    "expected_direction": m.get("expected_direction") or meta.get("expected_direction"),
                    "variants": norm_variants(m)})

primary_vars = []
if metrics:
    for v in metrics[0]["variants"]:
        primary_vars.append({
            "k": v["key"],
            "exp": v["exposures"],
            "val": round(v["mean"], 1) if isinstance(v["mean"], (int, float)) else None,
            "p": round(v["chance_to_win"], 3) if isinstance(v["chance_to_win"], (int, float)) else None,
        })
elif exp_data:
    for v in exp_data.get("variants") or []:
        primary_vars.append({"k": v.get("variant_key") or v.get("key"), "exp": v.get("exposures", 0)})

# Evaluate verdict rules deterministically
srm_alarm = isinstance(srm_p, (int, float)) and srm_p < 0.001
if isinstance(tachos, dict) and (tachos.get("split") or {}).get("mismatch") is True:
    srm_alarm = True

guardrail_bad = False
guardrail_reason = None
for m in metrics:
    exp_dir = m.get("expected_direction")
    for v in m.get("variants") or []:
        vk = v.get("key")
        if vk == control_val:
            continue
        ctw = v.get("chance_to_win")
        ci_low = v.get("ci_low")
        ci_high = v.get("ci_high")
        if exp_dir in ("not_increase", "not_decrease"):
            if isinstance(ctw, (int, float)) and ctw < 0.05:
                guardrail_bad = True
                guardrail_reason = f"{vk} failed guardrail {m.get('name')}"
            elif exp_dir == "not_increase" and isinstance(ci_low, (int, float)) and ci_low > 0:
                guardrail_bad = True
                guardrail_reason = f"{vk} raised guardrail {m.get('name')}"
            elif exp_dir == "not_decrease" and isinstance(ci_high, (int, float)) and ci_high < 0:
                guardrail_bad = True
                guardrail_reason = f"{vk} lowered guardrail {m.get('name')}"

tachos_compact = None
if isinstance(tachos, dict):
    arms = tachos.get("arms") or []
    health = tachos.get("health") or {}
    guard_ms = tachos.get("guardrail_p75_regression_ms")
    p75_map, diffs = {}, {}
    for a_ in arms:
        lp = a_.get("lcp_p75")
        if isinstance(lp, dict):
            p75_map[a_.get("variant")] = round(lp["p75"])
        d = a_.get("p75_diff_vs_control")
        if isinstance(d, dict):
            diffs[a_.get("variant")] = [round(d["low"]), round(d["mid"]), round(d["high"])]
            if not health and isinstance(guard_ms, (int, float)) and d["low"] > guard_ms:
                guardrail_bad = True
                guardrail_reason = f"{a_.get('variant')} slower than control by {round(d['low'])}-{round(d['high'])} ms at p75 (guardrail {round(guard_ms)} ms)"
    if health.get("status") == "unhealthy":
        guardrail_bad = True
        guardrail_reason = (health.get("reasons") or ["Tachos guard reports unhealthy"])[0]
    if (tachos.get("loss") or {}).get("imbalanced") is True:
        guardrail_bad = True
        guardrail_reason = guardrail_reason or "Tachos measurement loss imbalanced"
    plan = tachos.get("plan") or {}
    tachos_compact = {
        "plan": plan.get("state"),
        "have": plan.get("have_per_arm"),
        "need": plan.get("need_per_arm"),
        "health": health.get("status"),
        "guardrail_ms": guard_ms,
        "p75": p75_map,
        "diff_vs_control": diffs,
    }

collecting = False
if res is None or not metrics:
    collecting = True
else:
    for m in metrics:
        for v in m.get("variants") or []:
            if (v.get("exposures") or 0) < 50:
                collecting = True
            if m.get("aggregation") == "occurrence" and isinstance(v.get("conversions"), (int, float)) and v["conversions"] < 5:
                collecting = True

if isinstance(tachos, dict) and (tachos.get("plan") or {}).get("state") == "too_early":
    collecting = True

winner = None
for m in metrics:
    if m.get("expected_direction") in ("not_increase", "not_decrease"):
        continue
    best = None
    for v in m.get("variants") or []:
        if v.get("key") == control_val:
            continue
        ctw = v.get("chance_to_win")
        if isinstance(ctw, (int, float)) and ctw >= 0.95:
            if best is None or ctw > best[1]:
                best = (v.get("key"), ctw)
    if best:
        winner = best[0]
        break

if srm_alarm:
    verdict = "stop_investigate"
    reason = "SRM alarm (p<0.001); split skewed, no winner"
    cmd = f"bash scripts/act.sh pause {env_key} {exp_id}"
elif guardrail_bad:
    verdict = "pause_guardrail"
    reason = guardrail_reason or "guardrail metric surely worse"
    cmd = f"bash scripts/act.sh pause {env_key} {exp_id}"
elif status == "paused":
    verdict = "already_paused"
    reason = "experiment is paused"
    cmd = f"bash scripts/act.sh complete {env_key} {exp_id}"
elif status == "completed":
    verdict = "already_completed"
    reason = "experiment completed"
    cmd = f"bash scripts/act.sh rollout {env_key} {flag} {winner or control_val}"
elif collecting:
    verdict = "keep_running"
    reason = "collecting data or plan not met"
    cmd = f"bash scripts/refresh.sh {env_key} {exp_id}"
elif winner:
    verdict = "complete_and_rollout"
    reason = f"plan met; {winner} wins (>=95%)"
    cmd = f"bash scripts/act.sh complete {env_key} {exp_id} && bash scripts/act.sh rollout {env_key} {flag} {winner}"
else:
    verdict = "complete_keep_control"
    reason = "plan met; no winner"
    cmd = f"bash scripts/act.sh complete {env_key} {exp_id}"

out = {
    "id": exp_id,
    "name": detail.get("name"),
    "flag": flag,
    "status": status,
    "started": started,
    "srm_p": srm_p,
    "quarantined": quarantined,
    "variants": primary_vars,
    "verdict": verdict,
    "winner": winner,
    "reason": reason,
    "command": cmd,
}
if warnings:
    out["warnings"] = warnings
if tachos_compact:
    out["tachos"] = tachos_compact

def dump(o):
    return json.dumps(o, separators=(",", ":"))

encoded = dump(out)
# Guarantee <= 1024 bytes for compact agent consumption
if len(encoded.encode("utf-8")) > 1024:
    out.pop("name", None)
    out.pop("started", None)
    encoded = dump(out)
if len(encoded.encode("utf-8")) > 1024 and "tachos" in out:
    out["tachos"].pop("p75", None)
    encoded = dump(out)
print(encoded)
PY
