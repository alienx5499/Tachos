# Verdict rules

`scripts/summary.sh` evaluates checks in strict priority order:

| Priority | Condition | Verdict | Command |
|---|---|---|---|
| 1 | `srm_p < 0.001` OR Tachos `split.mismatch == true` | `stop_investigate` | `act.sh pause <env_key> <id>` |
| 2 | Guardrail metric surely worse (`chance_to_win < 0.05` or 95% CI outside safe side), OR Tachos `loss.imbalanced == true`, OR Tachos `variant.lcp_p75.low > control.lcp_p75.high` | `pause_guardrail` | `act.sh pause <env_key> <id>` |
| 3 | Experiment status is `paused` | `already_paused` | `act.sh complete <env_key> <id>` |
| 4 | Experiment status is `completed` | `already_completed` | `act.sh rollout <env_key> <flag> <winner_or_control>` |
| 5 | `results == null`, OR any variant `< 50` exposures, OR occurrence metric `< 5` conversions, OR Tachos `plan.state == "too_early"` | `keep_running` | `refresh.sh <env_key> <id>` |
| 6 | Sample met (`ready` / `stopped_short`) and a variant has `chance_to_win >= 0.95` | `complete_and_rollout` | `act.sh complete <env_key> <id> && act.sh rollout <env_key> <flag> <winner>` |
| 7 | Sample met and no variant beats control at 95% | `complete_keep_control` | `act.sh complete <env_key> <id>` |

## Notes

- **Missing variant key:** A variant without `key` records zero exposures in Flagsmith; warn and fix before trusting results.
- **No peeking:** Never ship a variant while Flagsmith reports collecting data (`< 50` exposures) or Tachos reports `plan.state == "too_early"`.
- **Tachos evidence:** When `TACHOS_RESULTS_URL` is set, `summary.sh` reads `<url>` (or `<url>/results`) for p75 LCP intervals, split check, measurement loss check, visitor-level diff if present, and sample-plan state (`too_early`, `ready`, `stopped_short`).
