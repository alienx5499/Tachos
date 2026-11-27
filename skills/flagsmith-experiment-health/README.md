# flagsmith-experiment-health

An Agent Skill that checks a running Flagsmith experiment and tells you whether it is safe to keep running, should be paused, or is ready to ship. It drives the Flagsmith CLI for every read and every write. It never changes anything until you type the environment name.

## What it does

I wrote this skill so an agent can answer "how is my experiment doing?" in one script call instead of exploring the API. It checks three things:

- **Sample ratio mismatch.** If traffic is not splitting the way the experiment says it should, the results can't be trusted, so it says stop and investigate.
- **Guardrails.** If a variant is surely worse on a guardrail metric, or the optional Tachos results show it is slower at p75 LCP, it recommends a pause.
- **Winner readiness.** It won't call a winner while Flagsmith is still collecting data. Once the sample is met and a variant beats control at 95%, it recommends complete and roll out.

Each answer is one verdict with one command: `keep_running`, `stop_investigate`, `pause_guardrail`, `already_paused`, `already_completed`, `complete_and_rollout` or `complete_keep_control`. The rules and their order are in [`references/verdicts.md`](references/verdicts.md).

## Workflow

1. The agent runs `scripts/check.sh <env_key> [name_or_id]`. It runs preflight, find, refresh and summary in order and prints one JSON object under 1 KB.
2. The agent reports the numbers, any warnings, the verdict, the reason and the one suggested command.
3. If you want to act, the agent previews the write with `--dry-run`, shows you the exact CLI calls and the state change, and asks you to type the environment name.
4. Only then does it run `scripts/act.sh` with `--confirm-env "<name you typed>"`, re-read the state, and report whether it matches what was asked for.

A paused or completed experiment is not refreshed, because Flagsmith refuses that. The verdict uses its last results.

## CLI commands it runs

Reads (all through `flagsmith api` or `flagsmith flag get`):

| Step | Command |
|---|---|
| CLI version | `flagsmith --version` |
| Auth | `flagsmith auth status --json` |
| Reachability | `flagsmith api api/v1/organisations/`, `flagsmith api version/` |
| Environment | `flagsmith api api/v1/environments/<env_key>/` |
| Find experiment | `flagsmith api api/v1/environments/<env_key>/experiments/` |
| Experiment detail | `flagsmith api api/v1/environments/<env_key>/experiments/<id>/` |
| Results | `flagsmith api api/v1/environments/<env_key>/experiments/<id>/results/` |
| Exposures | `flagsmith api api/v1/environments/<env_key>/experiments/<id>/exposures/` |
| Flag state | `flagsmith flag get <flag> --project <id> --environment <env_key> --json` |

The check also sends `flagsmith api -X POST .../experiments/<id>/results/refresh/` on a running experiment. That asks Flagsmith to recompute the numbers and changes no experiment or flag state.

Writes (only after you type the environment name):

| Action | Command |
|---|---|
| Pause | `flagsmith api -X POST api/v1/environments/<env_key>/experiments/<id>/pause/` |
| Complete | `flagsmith api -X POST api/v1/environments/<env_key>/experiments/<id>/complete/` |
| Roll out | `flagsmith flag update <flag> --project <id> --environment <env_key> --enable --weight <winner>=100 --weight <other>=0 --yes --json` |

## Safety

- **Human approval.** `act.sh` refuses to write unless `--confirm-env` matches the environment name exactly. "yes" doesn't count, and neither does `--no-input`.
- **Production.** If the environment name contains `prod`, the agent writes only when you typed that exact name in the same turn.
- **Dry run.** `act.sh <action> ... --dry-run` reads the current state and prints `commands` (the exact CLI calls) and `would` (the state after the write). It writes nothing, even if `--confirm-env` is also passed. The skill pre-approves only this form of `act.sh`.
- **Verified writes.** After a write it reads the state back. `verified` is false when the state doesn't match.
- **No secrets in output.** Scripts name the credential variable they use, never its value. HTML replies (the self-hosted HTTP 200 trap) are treated as errors.
- **Rate limits.** A 429 on refresh is not fatal. The summary uses the last results and never retries faster than every 5 minutes.

## Install

Into a project, so any agent working there can load it:

```bash
bash skills/flagsmith-experiment-health/scripts/install.sh /path/to/project
```

That copies `SKILL.md`, `scripts/` and `references/` into `/path/to/project/.claude/skills/flagsmith-experiment-health`. Use `--user` instead of a path to install into `~/.claude/skills`. Running it again replaces only that folder.

The installer also checks the Flagsmith CLI version, `python3`, and the credential variable the CLI will read. It prints the variable's name and whether it is set, never its value. A missing prerequisite is a warning, not a failed install.

Credentials:

- Flagsmith cloud: `FLAGSMITH_API_KEY`, or a `flagsmith login` session.
- Self-hosted: set `FLAGSMITH_API_URL` (no `/api/v1` suffix) and a host-scoped Organisation API key. For `http://localhost:18101` that is `FLAGSMITH_API_KEY_localhost_18101`. The CLI ignores plain `FLAGSMITH_API_KEY` on other hosts. See [`references/endpoints.md`](references/endpoints.md).

## Compatibility

- Tested against self-hosted Flagsmith 2.294.0 and `@flagsmith/cli` 2.0.0. It needs Flagsmith 2.263 or later for weight rollouts and CLI v2 or later.
- Needs `bash` and `python3`. `curl` is optional, for reading external Tachos results from `TACHOS_RESULTS_URL`.
- It uses the Agent Skills `SKILL.md` format, so any agent that supports Agent Skills can load it.

## Token use

I ran the same question ("check my experiment" on the load test experiment, against live Flagsmith) as a headless agent run with and without the skill. The receipts are the raw run outputs in [`evals/receipts`](evals/receipts).

| Run | Tokens | Turns | Time |
|---|---:|---:|---:|
| With the skill | 72,424 | 4 | 21.1 s |
| Without the skill | 416,514 | 19 | 54.3 s |

Tokens are input, cache creation, cache read and output added together.

## Tests and evals

- `bash tests/run.sh` runs the scripts against a fake Flagsmith CLI in `tests/bin`. It covers verdicts, the HTML trap, throttling, paused and completed experiments, dry runs that never write, the confirmation gate, verified writes and the installer.
- `evals/evals.json` holds 10 agent cases with expected verdicts and assertions, including a dry-run-only request, a missing experiment, an unconfigured self-hosted URL and a guardrail breach where the user says no.
- `python3 -I evals/run.py [id ...]` runs those cases as real headless agent runs against the fake CLI and saves a receipt per case with its token count and any writes the fake CLI saw. It needs an agent login token in the environment; the script header names the variables.
