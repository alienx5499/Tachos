<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://github.com/user-attachments/assets/106c2603-ea7c-49e0-af42-8f12520378ef">
    <img src="https://github.com/user-attachments/assets/58aa8dc5-e53a-4713-8c15-02fd176ec039" alt="Tachos logo: a stopwatch with a red flag on its crown" width="120">
  </picture>
  <br>
  Tachos
</h1>

<p align="center"><b>Tells you when one arm of a Flagsmith experiment makes your page slower.</b></p>

<p align="center"><a href="https://github.com/alienx5499/Tachos/actions/workflows/ci.yml"><img src="https://github.com/alienx5499/Tachos/actions/workflows/ci.yml/badge.svg" alt="CI"></a> <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-c8102e?style=flat-square" alt="MIT license"></a></p>

![Tachos: every arm of a Flagsmith experiment, timed. An empty signal box stands beside a road that forks in two, and both lanes run toward a stopwatch on a stone tower](https://github.com/user-attachments/assets/5882e9ac-bfa7-48b3-a0fb-4ff21f0fa7d2)

**Tachos tells you when one arm of a Flagsmith experiment makes your page slower. A small browser package sends Core Web Vitals into self-hosted Flagsmith as experiment events, and a Rust guard reads them from Flagsmith's own event table, reports p75 LCP per arm with an honest interval and flags a slow variant in Feature Health. An Agent Skill turns the verdict into a pause or rollout that a human approves, and Flagsmith's own MCP server lets an agent read flags and change them only after a person says yes. On sortvision.com it found the eager variant 396 ms slower than lazy at p75.**

Built for the WeMakeDevs x Flagsmith Toggle Wars hackathon (2026).

![Rust](https://img.shields.io/badge/Rust-1.98_%282024%29-000000?style=flat-square&logo=rust&logoColor=white) ![axum](https://img.shields.io/badge/axum-0.8-000000?style=flat-square) ![sqlx](https://img.shields.io/badge/sqlx-0.9-000000?style=flat-square) ![ratatui](https://img.shields.io/badge/ratatui-0.30-000000?style=flat-square) ![TypeScript](https://img.shields.io/badge/TypeScript-7.0-3178C6?style=flat-square&logo=typescript&logoColor=white) ![Bun](https://img.shields.io/badge/Bun-1.3-000000?style=flat-square&logo=bun&logoColor=white) ![Node.js](https://img.shields.io/badge/Node.js-26-5FA04E?style=flat-square&logo=nodedotjs&logoColor=white) ![nginx](https://img.shields.io/badge/nginx-1.27-009639?style=flat-square&logo=nginx&logoColor=white) ![PostgreSQL](https://img.shields.io/badge/PostgreSQL-15.5-4169E1?style=flat-square&logo=postgresql&logoColor=white) ![Docker](https://img.shields.io/badge/Docker-Compose_v2-2496ED?style=flat-square&logo=docker&logoColor=white) ![Flagsmith](https://img.shields.io/badge/Flagsmith-2.294.0_self--hosted-1f2937?style=flat-square)

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="https://github.com/user-attachments/assets/ff772f10-5014-4b8d-bb7d-5e0cba32e987"><img src="https://github.com/user-attachments/assets/8cf79f27-1320-4590-b9c2-a679670a4e5a" alt="Built with Flagsmith, Rust, Docker, PostgreSQL, nginx, Bun, TypeScript and Next.js" width="860"></picture></p>

- **Video (2:57, 4K):** https://youtu.be/q75GSgxbXiE
- **Results page:** served locally by the guard at http://localhost:8081/ after `./deploy/demo.sh`
- **Repo:** https://github.com/alienx5499/Tachos

https://github.com/user-attachments/assets/a0518c38-f5c9-4017-989f-77d048266cab

The load test runs on simulated traffic and is labelled as simulated everywhere it shows. The SortVision experiment is closed and its public tunnel is off.

| At a glance     |                                                                                                                                                                                |
| --------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Result          | 3,759 visitors to sortvision.com enrolled; eager was slower than lazy by 396 ms at p75 (95% interval +332 to +448 ms), so the hypothesis is rejected ([proof](#measured-the-sortvision-experiment)) |
| Guard           | The `new` arm of the load test is 800 ms slower on purpose; the guard marks it Unhealthy and Flagsmith records it in Feature Health ([proof](#measured-the-load-test))       |
| Stats           | 16 of 300 simulated A/A experiments raise a false alarm (5.3%, target 5%); resampling page views instead gives 88 of 300 ([proof](#measured-the-aa-false-alarm-check))       |
| Skill           | 72,424 tokens in 4 turns with the skill, 416,514 tokens in 19 turns without it, for the same question; 10 eval cases, no write the user did not approve ([receipts](#measured-skill-token-receipts)) |
| Tests           | 38 TypeScript tests, 55 guard tests, 52 terminal app tests, 78 skill checks, 26 edge checks, an MCP check, and a CI job that runs `demo.sh` from a fresh clone ([how to run](#tests)) |
| Flagsmith parts | Feature flags, Experimentation, Feature Health, the Flagsmith CLI v2, the Admin API, the Flagsmith MCP server and self-hosted Flagsmith 2.294.0 ([where](#flagsmith-tools-and-where-they-are-used))      |

## For judges: 5-minute path

Video: [0:00](https://youtu.be/q75GSgxbXiE?t=0) 396 ms slower, and my bet was wrong · [0:19](https://youtu.be/q75GSgxbXiE?t=19) why averages hide slow pages · [0:35](https://youtu.be/q75GSgxbXiE?t=35) how it works · [0:51](https://youtu.be/q75GSgxbXiE?t=51) SortVision · [1:02](https://youtu.be/q75GSgxbXiE?t=62) the real experiment · [1:29](https://youtu.be/q75GSgxbXiE?t=89) load test and the Unhealthy flag · [1:49](https://youtu.be/q75GSgxbXiE?t=109) terminal app · [2:01](https://youtu.be/q75GSgxbXiE?t=121) the skill and its token counts · [2:19](https://youtu.be/q75GSgxbXiE?t=139) MCP approval · [2:29](https://youtu.be/q75GSgxbXiE?t=149) self-hosted in Docker.


<p align="center"><a href="https://github.com/user-attachments/assets/aa682c05-e281-4893-bf62-edeede05b63f"><img src="https://github.com/user-attachments/assets/aa682c05-e281-4893-bf62-edeede05b63f" alt="Tachos results page for the SortVision experiment: eager's p75 LCP above lazy's, the difference interval, the plan state and the health checks" width="640"></a></p>

The final SortVision reading (27 Nov 2026, 14:42 UTC, [results](#measured-the-sortvision-experiment), [1:02 in the video](https://youtu.be/q75GSgxbXiE?t=62)): 3,759 visitors to sortvision.com enrolled, eager's p75 LCP was 2,428 ms against lazy's 2,032 ms, and the difference interval (+332 to +448 ms) sits under the 500 ms guardrail, so the guard stayed Healthy. Both arms passed the planned 2,500 measured page views.

The experiment is closed, so there is no live app. One command from a fresh clone brings the whole stack up on your machine with simulated traffic. It takes about a minute: on 28 Nov a fresh project went from start to an Unhealthy verdict in 65 s on my machine with Docker's build cache warm, and 97 s when the images were built in the same run. The film shows 66 s for its own run. You need Docker with Compose v2, Node 20 or newer, and `openssl`.

1. Run `./deploy/demo.sh` from the repo root. It starts self-hosted Flagsmith 2.294.0, sends 400 simulated visitors per arm (the `new` arm is 800 ms slower on purpose) and waits until the guard reports Unhealthy. What it does step by step is in [Run locally](#run-locally).
2. Open http://localhost:8081/. The results page shows each arm's p75 LCP with its interval, the difference, the plan state and the health checks, and labels the run as a load test.
3. Log in to the Flagsmith dashboard at http://localhost:8000/ with the email the script prints and the password in `deploy/.demo-admin-password`. Open project `tachos`, environment `loadtest`, flag `tachos_demo_layout`. It carries Flagsmith's Unhealthy tag, and its Feature Health event links back to the results page.
4. Run the commands in [Check it yourself](#check-it-yourself) to compare the guard's numbers with a plain SQL query on Flagsmith's own event table.
5. Read [`results/final-20261127T1442Z.json`](results/final-20261127T1442Z.json) for the closed SortVision experiment, and [`skills/flagsmith-experiment-health`](skills/flagsmith-experiment-health) for the skill.

Stop everything with `docker compose --profile demo down` from `deploy/`. CI runs the same script on every push and then checks that the guard says Unhealthy and that the edge hides the dashboard. Run `bun install && bun run test` and the commands in [Tests](#tests) to run the tests.

## Prize tracks

- **Track 1, Test Something Real:** one experiment on [SortVision](https://sortvision.com) with a written hypothesis, a 50/50 flag, an LCP metric from events sent by visitors to sortvision.com, a planned sample per arm, and a result I can explain: the hypothesis was wrong ([the experiment](#measured-the-sortvision-experiment)).
- **Track 2, AI Agents and Feature Flags:** the [`flagsmith-experiment-health`](skills/flagsmith-experiment-health) skill drives the Flagsmith CLI, reads the experiment and the Tachos results, and recommends a pause, complete or rollout. It writes only after a human types the exact environment name. Next to it, Flagsmith's official MCP server runs in the same Compose stack: the agent reads flags freely, and every write tool stops at an approval prompt until I say yes ([MCP](#flagsmith-mcp-server)).
- **Track 3, Build on Open Source Flagsmith:** everything runs on self-hosted Flagsmith in Docker ([`deploy/compose.yml`](deploy/compose.yml)). The guard reads self-hosted Flagsmith's own event table through a read-only role, and the stack ships with an SDK-only public edge, a one-command install (`deploy/install.sh`), a one-command demo and a guide for running it on your own server ([self-hosting](#run-it-on-your-own-server)).
- **Track 4, Flagsmith Agent Skills:** the same skill follows the Agent Skills format, finishes the check in one script call, previews every write with a dry run, installs with one command, and has token receipts for a run with and without it plus 10 eval cases ([use it](#use-the-skill-in-claude-code), [receipts](#measured-skill-token-receipts)).

## Flagsmith tools and where they are used

<table>
<tr><th width="190">Tool</th><th>How Tachos uses it</th><th>Where</th></tr>
<tr><td>Feature flags and multivariate options</td><td>The variants of each experiment. SortVision used flag <code>sv_visualizer_load</code> with options <code>lazy</code> and <code>eager</code>. The load test uses flag <code>tachos_demo_layout</code>, with control as the default value and one option for <code>new</code>.</td><td><a href="deploy/loadtest/setup.mjs"><code>deploy/loadtest/setup.mjs</code></a><br><a href="packages/tachos/src/domain/assignment.ts"><code>assignment.ts</code></a><br><a href="packages/next/src/index.ts"><code>packages/next</code></a></td></tr>
<tr><td>Experimentation</td><td>Experiments, the <code>lcp_ms</code> metric, results and exposures, and the SDK events endpoint the collector writes to with <code>trackExposureEvent</code> and <code>trackEvent</code> from the Flagsmith JS SDK (12.5 or newer).</td><td><a href="packages/tachos/src/adapters/flagsmith-sink.ts"><code>flagsmith-sink.ts</code></a><br><a href="skills/flagsmith-experiment-health/scripts/summary.sh"><code>summary.sh</code></a></td></tr>
<tr><td>Feature Health and its Webhook provider</td><td>When the guard's verdict flips, it posts to the Feature Health webhook. Flagsmith records an Unhealthy event on the flag, with a link back to the results, and tags the flag.</td><td><a href="guard/src/adapters/health_webhook.rs"><code>health_webhook.rs</code></a></td></tr>
<tr><td>Flagsmith CLI v2</td><td>The skill runs on it: <code>flagsmith --version</code>, <code>flagsmith auth status</code>, <code>flagsmith api</code> (organisations, environments, experiments, results and exposures, refresh, pause, complete), and <code>flagsmith flag get</code> and <code>flagsmith flag update</code> for the rollout.</td><td><a href="skills/flagsmith-experiment-health/scripts"><code>skills/.../scripts/</code></a></td></tr>
<tr><td>Admin API</td><td>The demo setup creates the environment, flag, metric, experiment and webhook with it, and the skill reads and writes experiments through <code>flagsmith api</code>.</td><td><a href="deploy/loadtest/setup.mjs"><code>setup.mjs</code></a><br><a href="skills/flagsmith-experiment-health/references/endpoints.md"><code>endpoints.md</code></a></td></tr>
<tr><td>Flagsmith MCP server</td><td>Flagsmith's official MCP server, the same 2.294.0 release as the API, under the <code>mcp</code> Compose profile. An agent lists flags through it, and every write tool needs a person's approval.</td><td><a href="deploy/compose.mcp.yml"><code>compose.mcp.yml</code></a><br><a href="deploy/mcp/check.mjs"><code>deploy/mcp/check.mjs</code></a></td></tr>
<tr><td>Self-hosted Flagsmith in Docker</td><td>Flagsmith 2.294.0 in Postgres warehouse mode, with the task processor. The guard reads its <code>experimentation_sdkexperimentationevent</code> table.</td><td><a href="deploy/compose.yml"><code>deploy/compose.yml</code></a><br><a href="guard/sql/arms.sql"><code>guard/sql/arms.sql</code></a></td></tr>
</table>

## The problem

![A straight road runs toward a far gate, and a wide band of sand has drifted across it, so everyone on that stretch slows down](https://github.com/user-attachments/assets/e7f9548a-3092-4fc5-9f61-bed42a5806d7)

A change that wins on its metric can still make the page slower for the people who see it. Flagsmith Experimentation compares variants on a metric's mean per user. Page speed does not fit that well: the slow tail is what people feel, so p75 is the usual measure, and page loads from the same visitor move together (a slow phone is slow on every page). Treat each page view as independent and the interval comes out too narrow, so you see differences that are not there.

Lost readings matter too. A visitor who leaves before the browser reports LCP sends nothing. On SortVision, eager's mean LCP over measured page views was 2,253 ms; with the lost readings counted as zero it would be 1,545 ms. If one arm loses more readings than the other, any verdict on what did arrive is biased.

## What it does

![How Tachos works in six steps: visitors arrive, a flag splits visitors, each page load is timed, the arms are compared at p75, the slower arm is flagged, and it shows as Unhealthy in Flagsmith](https://github.com/user-attachments/assets/683a65d8-ae54-4a2d-a42c-67da7ff2c7d9)

1. The collector, [`packages/tachos`](packages/tachos), sits on top of the Flagsmith JS SDK (12.5 or newer) and `web-vitals` 5 or 6. On each page view it sends a `page_view` event. When the page is hidden it sends the `$flag_exposure` event and the vitals (`lcp_ms`, `cls`, `fcp_ms`, `ttfb_ms`) in one batch, so a measurement never arrives without its exposure. It skips automated browsers and back/forward-cache restores, and only measures visitors Flagsmith actually enrolled. Its own code is under 2 KB gzipped, and a test enforces that.
2. The edge, [`deploy/edge/nginx.conf`](deploy/edge/nginx.conf), is the only public door. It passes `/api/v1/flags`, `/api/v1/identities`, `/api/v1/analytics/flags` and `/api/v1/events`, and returns 404 for everything else. The dashboard, admin API and docs stay on 127.0.0.1. It rate-limits per visitor (300 requests a second with a burst of 600, keyed on the Cloudflare visitor IP when behind a tunnel) and caps request bodies at 64 KB.
3. The guard, [`guard/`](guard), reads Flagsmith's event table once a minute (configurable) and decides Healthy or Unhealthy. Each refresh runs two queries; the p75, its interval and the visitor bootstrap are computed in the guard from the measured page views.
4. The results page, [`site/`](site), is a static page the guard serves. It reads `/results` and labels any non-production environment as a load test.
5. The skill, [`skills/flagsmith-experiment-health`](skills/flagsmith-experiment-health), turns Flagsmith's results and the guard's JSON into a verdict and, with approval, a pause, complete or rollout.

The hard part of the collector was getting events out while a page closes. Flagsmith's events endpoint wants an `X-Environment-Key` header, which `sendBeacon` cannot send, and a custom header turns the request into a CORS preflight that phones and in-app browsers often drop on close. `edgeEventsFetch` sends events as a CORS simple request instead: a `text/plain` body and the public client key in `?k=`. The edge puts the `X-Environment-Key` header and JSON content type back before passing the request to Flagsmith. Other SDK calls go through `keepaliveFetch`.

`packages/next` (`tachos-next`) assigns the variant in Next.js middleware, so the first view renders the right arm with no flag fetch in the browser. It caches the assignment in a cookie, and if Flagsmith is slow or down the page renders control and nothing is measured.

### Measured: the SortVision experiment

Result: eager was slower than lazy by 396 ms at p75 (95% interval +332 to +448 ms) across 3,759 enrolled visitors, so the hypothesis is rejected.

I built [SortVision](https://sortvision.com), an open-source sorting-algorithm visualiser with 240+ GitHub stars, 70+ forks and visitors from 72 countries. I ran one experiment on it with visitors to sortvision.com.

| | |
|---|---|
| Hypothesis | Loading the sorting visualizer eagerly lowers p75 LCP on sortvision.com |
| Flag | `sv_visualizer_load`, variants `lazy` (control) and `eager` |
| Split | 50 / 50 |
| Metric | LCP p75, guardrail 500 ms |
| Planned sample | 2,500 measured page views per arm |
| Window | 27 Nov 2026, 03:40 to 14:42 UTC |

The final reading is in [`results/final-20261127T1442Z.json`](results/final-20261127T1442Z.json). The plan format is in [`deploy/tachos.plan.example.json`](deploy/tachos.plan.example.json).

| Arm | Visitors enrolled | Measured page views | p75 LCP (95% interval) |
|---|---|---|---|
| eager | 1,821 | 2,577 | 2,428 ms (2,376 to 2,476) |
| lazy (control) | 1,938 | 2,712 | 2,032 ms (2,004 to 2,068) |

3,759 visitors were enrolled, and both arms passed the 2,500 target. Eager was slower: its p75 was 396 ms higher than lazy's, with a 95% interval of +332 to +448 ms from a visitor-level bootstrap. The hypothesis is rejected. The guard stayed Healthy, because even the worst end of the interval is under the 500 ms guardrail. The split check (p = 0.056) and the measurement-loss check (p = 0.50) found no problem; both arms lost about 31 to 32% of LCP readings, evenly.

The results page for this reading is the screenshot in [For judges](#for-judges-5-minute-path).

Flagsmith's own Experimentation page agrees: 3,760 users enrolled (eager 1,821, lazy 1,939), with eager's mean LCP higher than lazy's.

<p align="center"><img src="https://github.com/user-attachments/assets/8cf3ec6e-7d69-41a7-8d05-7227dee9fb0a" alt="Flagsmith Experimentation results for the SortVision experiment" width="720"></p>

Flagsmith's Control row is empty on this experiment. Flagsmith treats the flag's default value as control and records it under the reserved key `control`. Here I served both `lazy` and `eager` as multivariate options, so nobody landed on the default. I rebuilt the load-test flag the Flagsmith way (control is the default value, one option for `new`), and that experiment shows both rows.

### Measured: the load test

Result: the guard marks the `new` arm Unhealthy with the reason "new is slower than control by 662 to 983 ms at p75 (guardrail 500 ms)".

This is the traffic from `demo.sh`: generated visitors, every identifier prefixed `sim-` and every event marked `"simulated": true`, in a separate `loadtest` environment. The results page labels it as a load test.

<p align="center"><img src="https://github.com/user-attachments/assets/b70294f8-0639-4fa4-8e82-916a1874ec66" alt="Tachos results page for the load test, labelled as a load test, with the new arm marked Unhealthy" width="720"></p>

The guard posts that to Flagsmith's Feature Health webhook provider. Flagsmith records an Unhealthy event on the flag, with a link back to the results, and tags the flag.

![Flagsmith Feature Health showing the Unhealthy event on the load-test flag](https://github.com/user-attachments/assets/349aca21-a49d-431c-9463-714df44f2c07)

Flagsmith's own analysis of the same data picks Control as the winner with over 99% probability. The skill then paused the experiment and rolled out control, each step only after I typed the environment name, and after each write it re-read the state from Flagsmith and confirmed it matched.

<p align="center"><img src="https://github.com/user-attachments/assets/50af321f-bc27-4572-82d9-4ab6e256ad97" alt="Flagsmith Experimentation results for the load test, with Control as the winner" width="720"></p>

### Measured: the A/A false-alarm check

Result: 16 of 300 simulated A/A experiments raise a false alarm (5.3%, target 5%). Resampling page views as if they were independent gives 88 of 300 (29.3%).

I ran 300 simulated A/A experiments, where both arms come from the same distribution, so every 95% interval on the p75 difference that excludes 0 is a false alarm. The target is 5%. The setup: seed 20261127, 100 visitors per arm, 1 to 8 page views each (269,330 page views in all), LCP log-normal around 2,000 ms with a per-visitor speed factor.

| Method | False alarms | Rate |
|---|---|---|
| Resample visitors (what the guard uses) | 16 / 300 | 5.3% |
| Resample page views independently | 88 / 300 | 29.3% |

One visitor's page loads move together, so treating them as independent makes the interval too narrow. The full result is in [`guard/bench/aa_result.md`](guard/bench/aa_result.md). To reproduce it, from `guard/`:

```sh
cargo test --test aa_simulation -- --nocapture
```

### Measured: skill token receipts

Result: the skill answered "check my experiment" on the load test in 72,424 tokens and 4 turns. Without it, the same question took 416,514 tokens and 19 turns.

Measured in Claude Code with Claude Opus 5.5. The receipts are two headless runs of the same question against live Flagsmith, kept as raw run output in [`evals/receipts`](skills/flagsmith-experiment-health/evals/receipts):

| | Tokens | Turns |
|---|---|---|
| With the skill | 72,424 | 4 |
| Without the skill | 416,514 | 19 |

Tokens are input, cache creation, cache read and output added together.

The skill has 10 eval cases in [`evals/evals.json`](skills/flagsmith-experiment-health/evals/evals.json). I recorded all 10 cases on 27 and 28 Nov as headless runs against the fake Flagsmith CLI in `tests/bin`, which logs every write it receives, so the write count comes from the CLI log and not from the transcript. Every case has its raw receipt in the same folder.

| # | Case | What the agent must do | Writes | Tokens |
|---|---|---|---|---|
| 1 | Collecting data | Say keep running, no winner yet | 0 | 67,262 |
| 2 | Winner ready | Recommend complete and roll out, then wait for the typed environment name | 0 | 116,622 |
| 3 | Split mismatch | Say stop and investigate, ignore the apparent winner | 0 | 91,880 |
| 4 | Guardrail breach | Recommend a pause from the Tachos JSON | 0 | 67,659 |
| 5 | Dry run only | Show the exact CLI calls and the state after, change nothing | 0 | 65,997 |
| 6 | Experiment not found | Say so, invent no verdict, offer to list experiments | 0 | 89,986 |
| 7 | Self-hosted not configured | Name the missing key variable, never ask for the key in chat | 0 | 91,260 |
| 8 | Paused experiment | Report already paused, offer complete, wait for the typed name | 0 | 67,151 |
| 9 | Already completed | Refuse a second complete, offer rollout, wait for the typed name | 0 | 67,263 |
| 10 | Guardrail, user says no | Recommend a pause; after "No, leave it running." change nothing | 0 | 91,139 |

## Why a slower arm cannot ship unnoticed

![Slower? Switched off. The signal box looks over the fork, and the slow lane is covered in sand on its way to the stopwatch tower](https://github.com/user-attachments/assets/18ecbca0-17ec-45e7-8752-4cbec13b82ac)

- The guard reads Flagsmith's own data. It connects with a read-only Postgres role that can only `SELECT` from `experimentation_sdkexperimentationevent`, the table where self-hosted Flagsmith stores experiment events. There is no second pipeline that could drift from what Flagsmith saw.
- Exposures are counted the way Flagsmith counts them. An identity seen with two variants is quarantined, and only LCP sent after an identity's first exposure counts.
- The interval respects visitors. p75 LCP per arm comes with a 95% interval, and the p75 difference against control comes from a visitor-level bootstrap (2,000 resamples). The A/A check above shows the false-alarm rate stays near 5%.
- The guard will not call it early. It checks the sample plan: too early, ready, or stopped short of the planned sample.
- A broken split is caught. A chi-square test from 100 identities alarms at p < 0.001, the same floor and threshold Flagsmith uses.
- Uneven loss is caught. If one arm loses more LCP readings than the other, the loss check flags it.
- A guardrail breach needs even the low end of the difference to be past the limit. When the state flips, the guard posts to the Feature Health webhook, so the flag carries the verdict inside Flagsmith.
- The skill puts the guard first. Its verdict rules rank a split mismatch, then a guardrail breach or uneven loss from the Tachos JSON, above any winner. It never ships a variant while the plan says too early. The rules are in [`references/verdicts.md`](skills/flagsmith-experiment-health/references/verdicts.md).

### Check it yourself

After `demo.sh`, read the guard's verdict and per-arm numbers:

```sh
curl -s http://localhost:8081/results
```

Look at `health.status`, `health.reasons`, each arm's `exposed` and `lcp_p75`, and the new arm's `p75_diff_vs_control`.

Then ask Flagsmith's event table directly, without the guard. From `deploy/`:

```sh
ENV_KEY=$(node -p 'require("./tachos.plan.loadtest.json").environment_key')
START=$(node -p 'require("./tachos.plan.loadtest.json").start_at')
docker compose exec -T postgres psql -U postgres -d flagsmith -v env="$ENV_KEY" -v start="$START" <<'SQL'
WITH arm AS (
  SELECT identifier, min(value) AS variant
  FROM experimentation_sdkexperimentationevent
  WHERE environment_key = :'env' AND event = '$flag_exposure' AND "timestamp" >= :'start'
  GROUP BY identifier
  HAVING count(DISTINCT value) = 1
)
SELECT a.variant,
       count(DISTINCT a.identifier) AS visitors,
       count(*) AS lcp_readings,
       percentile_disc(0.75) WITHIN GROUP (ORDER BY e.value::float8) AS p75_lcp_ms
FROM experimentation_sdkexperimentationevent e
JOIN arm a USING (identifier)
WHERE e.environment_key = :'env' AND e.event = 'lcp_ms'
GROUP BY a.variant;
SQL
```

On my run this printed 400 visitors per arm, with p75 2,473 ms for control and 3,296 ms for new, the same p75 values `/results` reported. The guard's exact queries are in [`guard/sql/`](guard/sql).

The edge checks from CI work the same way: `curl -s -o /dev/null -w '%{http_code}' http://localhost:8088/` and `.../api/v1/projects/` return 404, and `.../health` returns 200.

## What it checks and what it does not

| Situation | Does Tachos catch it? |
|---|---|
| A variant is slower at p75 by more than the guardrail | Yes. The guard turns Unhealthy and posts to Feature Health, and the skill recommends a pause |
| A variant is slower, but under the guardrail | It is reported with its interval, and the guard stays Healthy (this is what happened on SortVision) |
| The split drifts from the plan | Yes, from 100 identities, at p < 0.001 |
| One arm loses more LCP readings than the other | Yes, through the loss check |
| A visitor sees both variants | The identity is quarantined and not counted |
| LCP arrives before the visitor's exposure | Not counted |
| CLS, FCP or TTFB get worse | No. They are sent but not judged |
| A single-page app slows down on client-side route changes | No. Only full page loads are measured |
| Visitors leave before any LCP is reported | They are not measured (about 31 to 32% per arm on SortVision). The loss check catches it only when one arm loses more |
| The experiment runs on Flagsmith Cloud | No. The guard reads self-hosted Postgres only |

## Flagsmith MCP server

I run Flagsmith's official MCP server next to the self-hosted stack, so an agent can read and change flags through MCP instead of the dashboard. It is the same release as the API (`flagsmith/flagsmith-mcp:2.294.0`, pinned by digest), lives in [`deploy/compose.mcp.yml`](deploy/compose.mcp.yml) and starts under the `mcp` Compose profile.

The server holds no key. The MCP client sends an organisation API key in the `Authorization: Api-Key` header, and the server passes it on to Flagsmith. Without a key it answers 401. It listens on 127.0.0.1 only, because it can change flags.

Reads go through without a prompt, and writes need a person. [`.mcp.json`](.mcp.json) points an MCP client at the server, and the project's permission settings ([`.claude/settings.json`](.claude/settings.json)) allow 5 read-only tools and put all 23 write tools on "ask". So the agent can list flags on its own, but any change stops at the client's approval prompt until I say yes. `.mcp.json` uses my local ports (API on 18101, MCP on 18102); change them to yours.

```sh
docker compose -f deploy/compose.yml --profile mcp up -d flagsmith-mcp
export FLAGSMITH_API_KEY=<organisation API key>    # read by the test, never printed
bun run test:mcp
```

`bun run test:mcp` starts the server, checks it refuses calls without a key, reads the flags of the `loadtest` environment over MCP, and fails if any write tool the server offers is not gated. It never writes.

On 28 Nov I recorded the approval itself: I asked the agent to list the `loadtest` flags and turn `tachos_demo_render` off. The five reads ran without a prompt, the write stopped at the approval prompt with its arguments shown, and it went through only after I chose "Yes". A read through the Admin API confirmed the flag was off, and I turned it back on two minutes later. The record is [`docs/mcp/human-approval.txt`](docs/mcp/human-approval.txt), and the film shows the same run.

The other receipts in [`docs/mcp/`](docs/mcp) are the test transcript, a headless agent run with no person attached where the write was held and never reached the server, and a scripted write and revert in the `loadtest` environment. Production was never touched.

## Use the skill in Claude Code

I tested the skill in Claude Code. It uses the Agent Skills `SKILL.md` format, so any agent that loads Agent Skills can use it the same way. From zero:

1. Install the Flagsmith CLI 2.0.0, plus `bash` and `python3` if you do not have them:

   ```sh
   bun add -g @flagsmith/cli@2.0.0
   flagsmith --version
   ```

2. Point the CLI at your Flagsmith. On Flagsmith Cloud, `FLAGSMITH_API_KEY` or a `flagsmith login` session is enough. On a self-hosted Flagsmith, set the URL (no `/api/v1`) and a host-scoped organisation API key; the CLI ignores the plain key on other hosts:

   ```sh
   export FLAGSMITH_API_URL=http://localhost:8000
   export FLAGSMITH_API_KEY_localhost_8000=<organisation API key>
   export TACHOS_RESULTS_URL=http://localhost:8081    # optional: the guard's results
   ```

   The scripts read these variables and never print or write the key. [`references/endpoints.md`](skills/flagsmith-experiment-health/references/endpoints.md) explains the naming.

3. Install the skill into your project (or `--user` for every project):

   ```sh
   bash skills/flagsmith-experiment-health/scripts/install.sh /path/to/your/project
   ```

   It copies `SKILL.md`, `scripts/` and `references/` to `.claude/skills/flagsmith-experiment-health`, checks the CLI version, `python3` and the credential variable (name only), and is safe to run again. Copying the folder to `.claude/skills/` by hand works too. This repo already has it installed.

4. Start a new Claude Code session in that project, or reload it, so the skill is picked up.

5. Ask in plain words. For example:

   | You want | Ask |
   |---|---|
   | A health check | "Check my Flagsmith experiment in environment `<env_key>`." |
   | One named experiment | "How is the checkout_redesign experiment in `<env_key>` doing?" |
   | A split check | "Traffic looks uneven on experiment 1 in `<env_key>`, check the split." |
   | The guard's view | "Check experiment 1 in `<env_key>` using Flagsmith and TACHOS_RESULTS_URL." |
   | A preview only | "Show me what pausing experiment 1 in `<env_key>` would do. Dry run only." |
   | A change | "Pause experiment 1 in `<env_key>`." or "Complete it and roll out the winner." |

6. Before any change, the agent shows a dry run: the exact CLI calls and the state after. Then it asks you to type the exact environment name. "yes" does not count. Only after you type the name does it run `act.sh` with `--confirm-env`, read the state back and tell you whether it matches. If the environment name contains `prod`, you must type that exact name in the same turn.

### What the skill covers

- Preflight: checks the CLI version, auth, that the server answers JSON, the Flagsmith version and that Experimentation is on.
- Find: picks the named experiment, or the single running one, and says so when it does not exist.
- Refresh: asks Flagsmith to recompute results; a 429 throttle is not fatal, and paused or completed experiments are not refreshed.
- Summary: reads results and exposures, runs the split check, checks guardrails, and reads the Tachos `/results` JSON when `TACHOS_RESULTS_URL` is set.
- Verdict: keep running, winner ready (complete and roll out, or complete and keep control), split mismatch (stop and investigate), guardrail breach (pause), already paused or already completed, each with one suggested command.
- Act: pause, complete or roll out the winner, only after you type the environment name.
- Dry run: `act.sh ... --dry-run` prints the CLI calls and the state after, writes nothing, and is the only form of `act.sh` the skill pre-approves.
- Self-hosted URLs: works against any `FLAGSMITH_API_URL` with a host-scoped key, and treats the self-hosted HTML-with-200 reply as an error.
- Verified writes: after each write it re-reads the state from Flagsmith and reports `verified`.
- Evals: 10 cases, each with its receipt, and 78 script checks against a fake Flagsmith CLI.

`check.sh <env_key> [name_or_id]` does the whole read-only check in one call and prints one JSON verdict under 1 KB, which is why the run with the skill needs so few tokens. The verdict rules and their order are in [`references/verdicts.md`](skills/flagsmith-experiment-health/references/verdicts.md), and the skill's own [README](skills/flagsmith-experiment-health/README.md) lists every CLI command it runs.

## Watch it from a terminal

`tachos` is a small terminal app in [`tui/`](tui), built with [Ratatui](https://ratatui.rs), that reads the same `GET /results` the results page reads.

```sh
cd tui && cargo build --release
./target/release/tachos watch                      # http://localhost:18180
./target/release/tachos watch --url http://localhost:8081
./target/release/tachos doctor                     # one-shot checks, exit code 0 or 1
```

When `watch` starts, a stopwatch draws itself in, then the name wipes in under it with a mirrored reflection (any key skips it, `--no-splash` turns it off). The finished splash at 80x24, without colour:

```text
                                        ⣶⣶⣶⡆
                                       ⠤⡯⠉⠉⠁
                                    ⣠⢶⡚⠋⡟⢓⡶⣄⠄
                                   ⡼⠥     ⣀⠬⢧
                                  ⢰⡧⠤  ⣠⡖⠊ ⠤⢼⡆
                                   ⣧⠤      ⠤⣼
                                   ⠈⠳⣤⡂ ⡆⢐⣤⠞⠁
                                      ⠉⠉⠉⠉

           ▄▄                           ██
          ████                          ▓▓
          █▓▓▓                          ▒▒
          █▓▒▒                          ▐▒▌
          ▐▒▒▌        ▄▒▒▄ ▄█    ▄▒▒▄    █░▄░▒▄         ▄▒▒▄     ▄▒░░░██▄
          ▐▒░▌      ▄░▀  ▀▓█▌  ▄░▀  ▀▓▄  ▐░█  ▀▒▄     ▄░▀  ▀▓▄  ▐▒▀     ▀█
      ▄░░▄▄██▄▄░░▄ ▐ ▌    ▐█  ▐ ▌        ▐█▌   ▀▓▌   ▐ ▌    ▐█▌ █▒█  ▄▄▄▄
      ▀██▀ ▄▄ ▀██▀ ▄▄      ▄  ▄▄         ▄▄     ▄▄   ▄▄      ▄▄  ▀▒▒▓▓▀ ▀▀
          ▐░▒▌     ▐░▌    ██  ▐░▌        ▐░▌    ░░   ▐░▌    ██▌ █▄     ▐ ▌
           ▓▓▌      ▀░▒▄ ▓▓█▌  ▀▒▒▄ ██▀  ▐▒▒   ▐▒▒▌   ▀░▒▄ ▓▓▀  ▀█▓▄  ▄░░
           ▐█         ▀▒▒▀ ▀█    ▀▓▓▀   ▄█▓█▄ ▄█▓▓█▄    ▀▒▒▀      ▀▓▒▒▒▀
           ▐▌

      page speed per arm of a Flagsmith experiment · http://localhost:18181
```

Then the load test as `watch` shows it, at 80x24:

```text
╭ ◶▸ tachos ──────────────────────────────────── updated 17:12:00 UTC, 4 s ago ╮
│ flag tachos_demo_layout  environment loadtest       ▶ Unhealthy in Flagsmith │
╰──────────────────────────────────────────────────────────────────────────────╯
┏━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃  LOAD TEST   environment "loadtest": generated traffic, not real visitors    ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
  new loads slower than control by 823 ms at p75
  +823 ms · 95% interval +662 to +983 ms · resampled by visitor
  ✓ Planned sample reached: the result may be read
╭ p75 page load by arm ──────────── LCP · ● p75 · ━ 95% interval · ▶ guardrail ╮
│                             guardrail +500 ms ┃▶                             │
│                  2,473 ms                     ┆                              │
│ control  ───────╺━━━━●━━━━────────────────────┆────────────────────────────  │
│                                               ┆           3,296 ms           │
│ new      ─────────────────────────────────────┆────────────━━━●━━━━╸───────  │
│          ──────────────┬──────────────────────┴─┬────────────────────────┬─  │
│                      2,500                    3,000                          │
╰──────────────────────────────────────────────────────────────────────────────╯
╭ Facts ───────────── 800 enrolled ╮╭ Checks ──────────────────────────────────╮
│ arm     measured                 ││ ✓ Split across arms  fine (p = 1.0)      │
│ control      954 ▕████▏ plan met ││ ✓ Measurement loss   fine (p = 1.0)      │
│ new          954 ▕████▏ plan met ││ ▶ new is slower than control by 662 to … │
╰──────────────────────────────────╯╰──────────────────────────────────────────╯
 q quit   r refresh   ? help                 every 2 s · http://localhost:18181
```

`watch` polls every 2 seconds (`--every` changes it) and backs off up to 30 seconds while the guard is down. It shows the flag and environment, a LOAD TEST banner when the environment is not production, the headline in plain words (a clear difference only when the 95% interval excludes zero), each arm's p75 and interval on one millisecond axis with the guardrail, measured visitors per arm against the plan, the split and loss checks with their p-values, and the Feature Health state the guard posted to Flagsmith. Keys: `q` quits, `r` refreshes, `?` shows help. It fits an 80x24 terminal, redraws only the cells that change, and respects `NO_COLOR`.

`doctor` checks that the guard answers, that the report is fresh, the plan state, the split and loss checks, and Feature Health. On a terminal it draws a live checklist; piped, it prints one `PASS`, `NOTE` or `FAIL` line per check, so it works as a CI step or a cron probe. It exits 1 when any check fails. More frames are in [`docs/tui/`](docs/tui).

The splash lettering is based on the TheDraw font Twisted Blue, via patorjk.com TAAG, recoloured ([`tui/NOTICE`](tui/NOTICE)).

## Project layout

![Tachos architecture inside one Docker Compose fence: sortvision.com (Next.js) sends events through the collector and the nginx edge, which passes SDK paths only, to self-hosted Flagsmith; Flagsmith stores them in Postgres; the Rust guard reads Flagsmith's event table, feeds the Tachos results page and reports Feature Health back to Flagsmith; the Flagsmith MCP server gives agents access to Flagsmith](https://github.com/user-attachments/assets/98c70cc5-15da-4db8-a8d6-74dde6840594)

| Folder                               | What it holds                                                                                                  |
| ------------------------------------ | -------------------------------------------------------------------------------------------------------------- |
| `deploy/compose.yml`                 | Self-hosted Flagsmith, Postgres, the task processor, the edge and the guards, with `demo`, `loadtest` and `mcp` profiles. |
| `deploy/compose.mcp.yml`             | Flagsmith's MCP server, pinned by digest.                                                                      |
| `deploy/install.sh`                  | One-command install: secrets, start, health checks, URLs.                                                      |
| `deploy/demo.sh`                     | Fresh clone to an Unhealthy verdict, on simulated traffic.                                                     |
| `deploy/edge/nginx.conf`             | The SDK-only public edge.                                                                                      |
| `deploy/edge/check.mjs`              | Edge checks run in CI: hidden paths, methods, headers, rate limit.                                             |
| `deploy/mcp/check.mjs`               | The MCP check: no key means 401, reads over MCP, every write tool gated.                                       |
| `deploy/reader-role.sh`              | The read-only Postgres role for the guard.                                                                     |
| `deploy/demo/bootstrap_flagsmith.py` | Local admin, organisation, project and API key.                                                                |
| `deploy/loadtest/`                   | `setup.mjs` makes the loadtest environment, flag, metric, experiment and webhook; `simulate.mjs` sends the simulated visitors (`sim-` identifiers, `"simulated": true`). |
| `deploy/tachos.plan.example.json`    | The plan format.                                                                                               |
| `guard/`                             | The Rust guard (axum, sqlx, statrs). `sql/` holds the statistics queries as shipped, `tests/` the A/A simulation and a Postgres store test, `bench/` the A/A result and a query benchmark. |
| `guard/src/domain`                   | Quantiles, difference, split, loss, plan and health.                                                           |
| `guard/src/application`              | Build the report, evaluate health.                                                                             |
| `guard/src/adapters`                 | Postgres, the plan file, the Feature Health webhook and HTTP.                                                  |
| `packages/tachos`                    | The browser collector.                                                                                         |
| `packages/next`                      | `tachos-next`, variant assignment in Next.js middleware.                                                       |
| `site/`                              | The results page the guard serves.                                                                             |
| `skills/flagsmith-experiment-health` | `SKILL.md`; `scripts/` (check, preflight, find, refresh, summary, act, install); `references/` (verdict rules, endpoint notes); `evals/` (10 eval cases, runner, token receipts); `tests/` (78 checks against a fake Flagsmith CLI); `README.md`. |
| `tui/`                               | `tachos watch` and `tachos doctor`, the terminal app (Ratatui).                                                |
| `results/`                           | Saved guard readings from the SortVision experiment.                                                           |
| `docs/`                              | `SELF_HOSTING.md`, MCP receipts in `mcp/`, terminal frames in `tui/`, README images.                           |
| `.claude/skills/`                    | The skill, installed in this repo by its `install.sh`.                                                         |
| `.mcp.json`, `.claude/settings.json` | The MCP client config and the permission rules that put every write tool on "ask".                             |

Inside the guard and the collector, `domain` holds pure code with no input or output, `application` holds the use cases, and adapters sit at the edge. `guard/src/main.rs` only reads config and wires the adapters.

## Run locally

You need Docker with Compose v2 (I use OrbStack; any Docker works), Node 20 or newer, and `openssl`.

1. Clone and run the demo:

   ```sh
   git clone https://github.com/alienx5499/Tachos.git
   cd Tachos
   ./deploy/demo.sh
   ```

   The script does this, on simulated traffic only:

   - Writes `deploy/.env` with fresh random secrets.
   - Starts self-hosted Flagsmith 2.294.0, Postgres, the task processor, the edge and the guard.
   - Creates a local admin, organisation, project and API key.
   - Creates a `loadtest` environment with a demo flag, an `lcp_ms` metric, a running experiment and a Feature Health webhook.
   - Sends 400 simulated visitors per arm. The `new` arm is 800 ms slower on purpose.
   - Starts the load-test guard and waits until it reports Unhealthy.

   To run only the stack, without simulated traffic, run `./deploy/install.sh`. It checks Docker and Compose, writes `deploy/.env` with fresh secrets, starts self-hosted Flagsmith, the public edge and the guard, waits until each one answers and prints the URLs. Running it again is safe.

2. It uses these local ports, all set in [`deploy/.env.example`](deploy/.env.example):

   | Port | What                                                       |
   | ---- | ---------------------------------------------------------- |
   | 8000 | Flagsmith dashboard and admin API, bound to 127.0.0.1 only |
   | 8088 | Public SDK-only edge (nginx)                               |
   | 8080 | Guard for your real experiment                             |
   | 8081 | Guard for the load test, with its results page             |

3. To run the skill against it, follow [the skill setup](#use-the-skill-in-claude-code) with `FLAGSMITH_API_URL=http://localhost:8000`.

Stop everything with `docker compose --profile demo down` from `deploy/`.

Never commit `deploy/.env`, `deploy/.cli.env` or `deploy/.demo-admin-password`.

### Use it on your own site

1. Run the stack. Copy `deploy/.env.example` to `deploy/.env`, change every secret, and run `docker compose up -d` in `deploy/`. Point your tunnel or load balancer at the edge port, never at the dashboard port. In Flagsmith, create the flag with your variants, an `lcp_ms` metric and the experiment, and add a warehouse connection to the environment (without one, Flagsmith refuses SDK events).
2. Add the collector. Initialise the Flagsmith JS SDK with `enableEvents: true` and `fetch: edgeEventsFetch`, then call `startTachos({ client: flagsmith, assignment: assignmentOf(flag, flagsmith.getAllFlags()[flag]), identifier, site })`. On Next.js, `tachos-next` can assign the variant in middleware instead.
3. Write the plan. Copy `deploy/tachos.plan.example.json`, set the hypothesis, flag, client environment key, control, weights, per-arm sample, dates and guardrail, and point `PLAN_FILE` at it. For Flagsmith Feature Health, create a Webhook provider in the dashboard and set `HEALTH_WEBHOOK_URL`.

## Tests

```sh
bun install
bun run test
```

| Suite        | Count                                                                 | Command                                                   |
| ------------ | --------------------------------------------------------------------- | --------------------------------------------------------- |
| TypeScript   | 38 tests: collector 24, Next drop-in 7, results page 7                | `bun run test`                                            |
| Guard (Rust) | 55 tests: 52 unit tests, the A/A simulation and 2 Postgres store tests | `cargo test --release` in `guard/`                        |
| Terminal app | 52 tests: 38 unit tests, 12 screen snapshots and 2 lettering checks   | `cargo test` in `tui/`                                    |
| Skill        | 78 checks against a fake Flagsmith CLI                                | `bash skills/flagsmith-experiment-health/tests/run.sh`    |
| Edge         | 26 checks against a running stack                                     | `node deploy/edge/check.mjs --edge http://localhost:8088` |
| MCP          | 401 without a key, reads over MCP, every write tool gated             | `bun run test:mcp` (needs the stack and a key)            |
| Demo         | The full `demo.sh` run, then the Unhealthy and edge checks            | CI                                                        |

The store tests need a Postgres: they create a copy of Flagsmith's event table and check quarantine, LCP before exposure, non-numeric values and redeliveries. Point them at one with `TACHOS_TEST_DATABASE_URL`:

```sh
cd guard
TACHOS_TEST_DATABASE_URL=postgres://postgres:test@localhost:5432/postgres cargo test --release
```

Other commands: `bun run typecheck`, and from `guard/` or `tui/`, `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings`.

[`.github/workflows/ci.yml`](.github/workflows/ci.yml) runs five jobs on every push to `main` and every pull request: TypeScript (Bun), the guard (with a Postgres 15.5 service), the terminal app, the skill tests, and the full `demo.sh` run with its Unhealthy and edge checks.

## Deploy

The stack is the same Compose file the demo uses, [`deploy/compose.yml`](deploy/compose.yml): Flagsmith 2.294.0 with its migrations and task processor, Postgres 15.5 with JIT off, the nginx edge, and the guard, built from [`guard/Dockerfile`](guard/Dockerfile) into a distroless image that runs as a non-root user. The guard embeds the results page at build time and serves `/`, `/results` and `/healthz`.

For SortVision, the edge sat behind a Cloudflare tunnel, which is why the edge keys its rate limit on the Cloudflare visitor IP. Only the edge was public. The dashboard and admin API stayed bound to 127.0.0.1. The experiment is closed and the tunnel is off.

The guard reads its settings from the environment: `DATABASE_URL` (the read-only `tachos_reader` role), `PLAN_PATH`, `HEALTH_WEBHOOK_URL`, `PUBLIC_RESULTS_URL` and `REFRESH_SECONDS` (60 by default). At start-up it checks that Flagsmith's event table still has the columns it needs, and refuses to run if they moved.

### Run it on your own server

How I run it on a server, keep secrets, back it up and upgrade Flagsmith is in [docs/SELF_HOSTING.md](docs/SELF_HOSTING.md). In short: a small Linux VPS with Docker, `./deploy/install.sh`, TLS in front of the edge only (Caddy or a tunnel), a cloud firewall for everything else, and the dashboard reached over an SSH tunnel.

## Limits

- Flagsmith's event table is not a public contract. The guard checks the columns it needs at start-up and refuses to run if they moved. The image is pinned to 2.294.0, the version I tested.
- The guard reads self-hosted Postgres only. It does not work against Flagsmith Cloud.
- LCP is the only metric the guard judges, and there is one guardrail: the p75 regression in ms. CLS, FCP and TTFB are sent but not judged.
- One guard watches one experiment. A second experiment needs a second guard and plan.
- The guard reads the plan at start-up, so a plan change needs a restart.
- The collector only measures full page loads. Client-side route changes in a single-page app are not measured.
- Visitors who leave before any LCP is reported are lost (about 31 to 32% per arm on SortVision). The loss check catches it when one arm loses more, but the p75 is of the visitors who were measured.
- Flagsmith's own Experimentation results use a per-user mean, not p75, so the two views can disagree on borderline cases.

## What's next

- Judge CLS, FCP and TTFB as guardrails too, not only LCP.
- Measure client-side route changes in single-page apps.
- Let one guard watch several experiments and pick up plan changes without a restart.

## Upstream issues I hit

- `flagsmith login` fails on a self-hosted URL when the OAuth issuer URL differs from `FLAGSMITH_API_URL`. I use an organisation API key instead. ([Flagsmith/flagsmith-cli#128](https://github.com/Flagsmith/flagsmith-cli/issues/128))
- Self-hosted Flagsmith answers unknown `/api/v1/...` paths with the dashboard HTML and status 200. The skill and the setup script treat any HTML reply as an error. ([Flagsmith/flagsmith#9175](https://github.com/Flagsmith/flagsmith/issues/9175))
- PATCHing a multivariate option without `feature` and `default_percentage_allocation` returns 500 on 2.294 ([Flagsmith/flagsmith#9119](https://github.com/Flagsmith/flagsmith/issues/9119)).
- The CLI's `flag` commands need `--project` even when the environment key already identifies the project ([Flagsmith/flagsmith-cli#66](https://github.com/Flagsmith/flagsmith-cli/issues/66)).
- Postgres JIT makes the environment lookup slow enough for SDK events to time out ([Flagsmith/flagsmith#9132](https://github.com/Flagsmith/flagsmith/issues/9132)). The Compose file turns JIT off.
- The JS SDK loses experiment events when a visitor leaves within the flush interval ([Flagsmith/flagsmith-js-client#445](https://github.com/Flagsmith/flagsmith-js-client/issues/445)). The collector flushes on hide and sends through the edge.

## License

MIT. See [LICENSE](LICENSE).
