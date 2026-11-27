# Flagsmith CLI and experiment endpoints

## Self-hosted credentials

- `FLAGSMITH_API_URL`: Base URL **without** `/api/v1` (example: `http://localhost:18101`).
- Host-scoped key variable: CLI v2 ignores plain `FLAGSMITH_API_KEY` on non-default hosts. Mangle `<host>:<port>` by replacing `-` with `__`, `.` with `_`, and `:` with `_`:
  - `http://localhost:18101` -> `FLAGSMITH_API_KEY_localhost_18101=<org_api_key>`
- Use an Organisation (Master) API key. `flagsmith login` fails on self-hosted instances when the OAuth issuer URL differs from `FLAGSMITH_API_URL`.
- Never print or write the key value to any file.

## The HTML-200 trap

Self-hosted Flagsmith serves the dashboard HTML with HTTP 200 on unknown `/api/v1/...` paths (`SERVE_FE_ASSETS` catch-all). All scripts validate JSON and reject HTML (`<...`) as an error.

## Endpoints used (`flagsmith api <path>`)

| Action | Method & Path | Status Codes |
|---|---|---|
| Reachability / version | `GET version/` | `200` JSON (`image_tag`, `experimentation_enabled`) |
| Environment metadata | `GET api/v1/environments/<env_key>/` | `200` JSON (`name`, `minimum_change_request_approvals`) |
| List experiments | `GET api/v1/environments/<env_key>/experiments/` | `200` paginated `{count, results}` |
| Experiment detail | `GET api/v1/environments/<env_key>/experiments/<id>/` | `200` JSON |
| Refresh results | `POST api/v1/environments/<env_key>/experiments/<id>/results/refresh/` | `202` queued; `400` not running or already final; `429` throttled (5 min cooldown) |
| Read results | `GET api/v1/environments/<env_key>/experiments/<id>/results/` | `200` `{results: null \| {as_of, is_final, payload}}` |
| Refresh exposures | `POST api/v1/environments/<env_key>/experiments/<id>/exposures/refresh/` | `202` queued; `400` / `429` |
| Read exposures | `GET api/v1/environments/<env_key>/experiments/<id>/exposures/` | `200` `{exposures: null \| {as_of, payload}}` |
| Pause experiment | `POST api/v1/environments/<env_key>/experiments/<id>/pause/` | `200` (`status: paused`) |
| Complete experiment | `POST api/v1/environments/<env_key>/experiments/<id>/complete/` | `200` (`status: completed`); roll out separately on Flagsmith 2.294 |
| Roll out winner | `flagsmith flag update <flag> -e <env_key> --weight <key>=100 --yes` | Needs Flagsmith `>= 2.263.0` |

## Variant weights read 0% during an experiment

While an experiment runs, the flag's own variant weights can show 0%. The split lives on the experiment (`experiment_rollout`), not on the flag. Read the split from the experiment, not from `flagsmith flag get`.
