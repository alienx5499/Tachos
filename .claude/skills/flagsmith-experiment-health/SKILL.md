---
name: flagsmith-experiment-health
description: Checks a running Flagsmith experiment for sample ratio mismatch, guardrails, and winner readiness via the Flagsmith CLI, then recommends and safely executes pause, complete, or rollout actions. Use when the user asks to check an A/B test or experiment, inspect experiment results or health, decide whether to ship a variant, or pause or roll out a Flagsmith experiment, even if the CLI is not mentioned.
license: MIT
compatibility: Requires Flagsmith CLI v2 (>= 2.0), Flagsmith >= 2.263, bash, and python3; curl optional for external Tachos results.
metadata:
  version: "0.1.0"
allowed-tools:
  - Bash(bash *flagsmith-experiment-health/scripts/check.sh*)
  - Bash(bash *flagsmith-experiment-health/scripts/preflight.sh*)
  - Bash(bash *flagsmith-experiment-health/scripts/find.sh*)
  - Bash(bash *flagsmith-experiment-health/scripts/refresh.sh*)
  - Bash(bash *flagsmith-experiment-health/scripts/summary.sh*)
  - Bash(bash *flagsmith-experiment-health/scripts/act.sh * --dry-run)
  - Read
---

# Flagsmith experiment health

## Hard rules

- I never print, log, or write `FLAGSMITH_API_KEY` or host-scoped keys.
- I treat any non-JSON or HTML response as an error.
- I never loop `refresh.sh` faster than every 5 minutes on a 429 throttle.
- I never run `act.sh` without showing the exact command and environment name first.
- I require the user to type the exact environment name in chat before any write.
- `--no-input` never counts as consent.
- If the environment name contains `prod` (any case), I refuse writes unless the user typed that exact name in this turn.
- After any write, I re-read state to verify it.

## Workflow

1. Check, in one call: `bash scripts/check.sh <env_key> [name_or_id]`. Scripts live next to this file; use their full path.
2. Report the numbers, any `warnings`, the `verdict`, the `reason` and the one `command` from its JSON.
3. Act only after the user types the environment name (below).

`check.sh` runs preflight, find, refresh and summary in order and prints one JSON object under 1 KB. If it exits non-zero, its one-line error names the problem (a missing credential variable, a non-JSON reply, no running experiment). Then run that step alone for detail: `preflight.sh`, `find.sh`, `refresh.sh` or `summary.sh` (each takes `<env_key>`, and `<id>` after find). A 429 on refresh is not fatal: the summary uses the last computed results and says so.

A paused or completed experiment is not refreshed; its last results stand.

A variant without a key gets a warning: Flagsmith does not count its exposures.

## Acting, only after explicit confirmation

Never run `act.sh` on my own:

- Preview: `bash scripts/act.sh <pause|complete|rollout> <env_key> <target> --dry-run`. It reads only and prints `commands` (the exact CLI calls) and `would` (the state after). Show both. If the user only asked for a dry run, stop here.
- Ask the user to type the exact environment name.
- Run with `--confirm-env "<typed_env_name>"` only after they type it.
- Report `"verified"` and the `"after"` state. `verified` is false when the re-read state does not match.

## References

- Read `references/verdicts.md` when explaining a verdict threshold or Tachos signal.
- Read `references/endpoints.md` if any script fails with an HTTP, auth, or HTML-200 error.
