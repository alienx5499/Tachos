# Self-hosting Tachos and Flagsmith

This is how I run self-hosted Flagsmith and the Tachos guard on one machine, and how I would move it to a server of my own. Everything lives in [`deploy/`](../deploy).

## Install

```sh
./deploy/install.sh
```

It checks for Docker, Compose v2 and openssl, checks that the ports are free, writes `deploy/.env` with fresh random secrets (an existing `.env` is never overwritten), starts the stack, waits until Flagsmith, the edge and the guard answer, and prints the URLs. Running it again is safe: it keeps `.env` and only starts what is not running.

To pick other ports on the first run, set them in front of the command, for example `EDGE_PORT=9000 ./deploy/install.sh`. They are written into the new `.env`.

For the demo with simulated traffic, run `./deploy/demo.sh` instead. It calls `install.sh` first, then adds a local admin, a separate `loadtest` environment, 400 simulated visitors per arm and a second guard that watches them.

## Profiles

| Command (from `deploy/`)                   | What runs                                                           |
| ------------------------------------------ | ------------------------------------------------------------------- |
| `docker compose up -d`                     | Postgres, Flagsmith, the task processor, the public edge, the guard |
| `docker compose --profile production up -d` | The same set. Nothing simulated ever runs without a profile.        |
| `docker compose --profile demo up -d`      | Adds the simulator (one shot) and the loadtest guard                |
| `docker compose --profile loadtest up -d`  | Adds only the loadtest guard                                        |
| `docker compose --profile mcp up -d`       | Adds Flagsmith's MCP server, bound to this machine                  |

## Ports

| Service             | `.env` name           | Default | Bound to       | Who should reach it                         |
| ------------------- | --------------------- | ------- | -------------- | ------------------------------------------- |
| Flagsmith dashboard and admin API | `FLAGSMITH_PORT` | 8000 | 127.0.0.1 | Me, through SSH or a private network |
| Public edge         | `EDGE_PORT`           | 8088    | all interfaces | Browsers and SDKs (the only public door)    |
| Guard results page  | `GUARD_PORT`          | 8080    | all interfaces | Whoever should read the verdict             |
| Loadtest guard      | `LOADTEST_GUARD_PORT` | 8081    | all interfaces | Demo only                                   |
| Flagsmith MCP server | `MCP_PORT`           | 8001    | 127.0.0.1      | Agents on this machine                      |

Postgres has no published port. On a server I firewall everything except the edge (and the results page if I want it public).

## What the edge allows

The edge is nginx with [`deploy/edge/nginx.conf`](../deploy/edge/nginx.conf). It passes only:

- `GET` and `POST` on `/api/v1/flags/`, `/api/v1/identities/` and `/api/v1/analytics/flags/`
- `POST` on `/api/v1/events/`, including the text/plain form the Tachos collector sends with the client key in `?k=`
- `GET /health`

Every other path returns 404, other methods are refused, each visitor gets 300 requests per second with a burst of 600 before 429, and every reply carries `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer` and `X-Frame-Options: DENY` with no nginx version in `Server`. `node deploy/edge/check.mjs` checks all of this against a running stack, and CI runs it after `demo.sh`. Run it only against a stack you own, because the last check trips the rate limit on purpose.

## Secrets

All secrets are in `deploy/.env`, which `install.sh` creates with mode 600:

| Name                           | Used for                                                  |
| ------------------------------ | --------------------------------------------------------- |
| `POSTGRES_PASSWORD`            | The Postgres superuser. Flagsmith connects with it.       |
| `TACHOS_READER_PASSWORD`       | The guard's read-only role, `tachos_reader`               |
| `DJANGO_SECRET_KEY`            | Flagsmith sessions and signing                            |
| `WAREHOUSE_CREDENTIALS_SECRET` | Flagsmith's encryption key for warehouse connections      |
| `HEALTH_WEBHOOK_URL`           | The Feature Health webhook. Treat it like a password.     |

The reader role is created once, on a fresh database volume, so changing `TACHOS_READER_PASSWORD` later also needs `ALTER ROLE tachos_reader PASSWORD '...'` in Postgres. After I create my admin account I set `PREVENT_SIGNUP=true` and run `install.sh` again.

## Upgrading Flagsmith

The Flagsmith image is pinned (`x-flagsmith-image` in `compose.yml`, currently 2.294.0), and the MCP server is pinned to the same release. To upgrade:

1. Read the Flagsmith release notes for every version between the pinned one and the target, looking for changes to experiments, the event table and required environment variables.
2. Take a backup (below).
3. Change the tag in `compose.yml` (and in `compose.mcp.yml` if I use it).
4. Run `./deploy/install.sh`. The `migrate-db` service runs Flagsmith's migrations before the API and the task processor start.
5. Check the guard logs with `docker compose logs guard`. At start the guard checks that `experimentation_sdkexperimentationevent` still has every column it reads. If a column is missing, it stops with a message that names the columns, and I roll back to the old tag and restore the backup.

## Backups

The state worth keeping is the Flagsmith database. The guard keeps nothing of its own: it recomputes its verdict from that database every refresh.

Back up, with the stack running:

```sh
cd deploy
docker compose exec -T postgres pg_dump -U postgres -d flagsmith -Fc > flagsmith-$(date +%F).dump
```

Restore onto a fresh volume:

```sh
cd deploy
docker compose down -v                # deletes the current database volume
docker compose up -d --wait postgres  # a fresh volume also recreates the tachos_reader role
docker compose exec -T postgres pg_restore -U postgres -d flagsmith --clean --if-exists --no-owner < flagsmith-2026-11-27.dump
./install.sh                          # migrations (a no-op on the same version), the read grant, everything else
```

I tested this once locally on a demo stack: a dump of 4,809 experiment events, `down -v`, restore, and the loadtest guard came back with the same Unhealthy verdict and the reader role could read all 4,809 rows. I also keep a copy of `deploy/.env`, since `DJANGO_SECRET_KEY` and `WAREHOUSE_CREDENTIALS_SECRET` must match the restored data.

## Sizing

On my machine the demo stack uses about 1.1 GB of memory at rest: Flagsmith about 620 MB, the task processor about 270 MB, Postgres about 120 MB, nginx about 15 MB and each guard under 10 MB. A VPS with 2 vCPUs and 2 GB of RAM is enough for a small site, and 4 GB leaves room for traffic spikes and Postgres caching. Experiment events are rows in Postgres, so disk grows with traffic. I watch the size of `experimentation_sdkexperimentationevent` and plan to archive old experiments once they are finished.

Flagsmith caches the environment document for 60 seconds (`CACHE_ENVIRONMENT_DOCUMENT_SECONDS`), so flag requests do not hit the database each time, and Postgres runs with `jit=off` because JIT makes Flagsmith's short SDK queries slower.

## Running it on my own server

1. Get a small Linux VPS, install Docker Engine with the Compose plugin, and clone the repo.
2. Run `./deploy/install.sh`.
3. Put TLS in front of the edge only. Either:
   - a reverse proxy such as Caddy on the same host, with `sdk.example.com { reverse_proxy localhost:8088 }`, which gets and renews a certificate by itself; or
   - a tunnel such as `cloudflared tunnel --url http://localhost:8088`, which needs no open inbound port. The edge already reads `CF-Connecting-IP`, so the rate limit counts each visitor and not the tunnel.
4. Firewall the rest. Allow 80 and 443 for the proxy (nothing for a tunnel) and SSH. Docker publishes ports past `ufw` and `iptables` rules on the host, so I use the provider's cloud firewall for this. The dashboard stays on 127.0.0.1, and I reach it with `ssh -L 8000:localhost:8000 me@server`.
5. Point the website's Flagsmith SDK and the Tachos collector at `https://sdk.example.com/api/v1/`.
6. If the results page should be public, proxy it on its own hostname to `GUARD_PORT` and set `PUBLIC_RESULTS_URL` to that address, so the Feature Health link points to it.
