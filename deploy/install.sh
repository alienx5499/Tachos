#!/usr/bin/env bash
# One command to a running self-hosted Flagsmith + Tachos stack (no simulated traffic):
#   ./deploy/install.sh
# Safe to run again: it keeps an existing .env and only starts what is not running yet.
# Ports can be set on first run, e.g. EDGE_PORT=9000 ./deploy/install.sh (written into the new .env).
set -euo pipefail
cd "$(dirname "$0")"

say() { printf '\n== %s\n' "$*"; }
die() { printf 'install: %s\n' "$*" >&2; exit 1; }

command -v docker >/dev/null || die "Docker is not installed (https://docs.docker.com/engine/install/)"
docker info >/dev/null 2>&1 || die "Docker is installed but the daemon is not reachable"
docker compose version >/dev/null 2>&1 || die "Docker Compose v2 is missing ('docker compose', not 'docker-compose')"
command -v openssl >/dev/null || die "openssl is needed to generate secrets"

set_env() { sed -i.bak "s|^$1=.*|$1=$2|" .env && rm -f .env.bak; }

if [ ! -f .env ]; then
  say "Creating .env with fresh secrets"
  (umask 077; cp .env.example .env)
  for k in POSTGRES_PASSWORD TACHOS_READER_PASSWORD DJANGO_SECRET_KEY WAREHOUSE_CREDENTIALS_SECRET; do
    set_env "$k" "$(openssl rand -hex 24)"
  done
  for k in FLAGSMITH_PORT EDGE_PORT GUARD_PORT LOADTEST_GUARD_PORT; do
    if [ -n "${!k:-}" ]; then set_env "$k" "${!k}"; fi
  done
  if [ -n "${FLAGSMITH_PORT:-}" ]; then set_env FLAGSMITH_DOMAIN "localhost:${FLAGSMITH_PORT}"; fi
  if [ -n "${GUARD_PORT:-}" ]; then set_env PUBLIC_RESULTS_URL "http://localhost:${GUARD_PORT}/"; fi
else
  say "Keeping the existing .env"
fi
set -a; . ./.env; set +a
DASH_PORT="${FLAGSMITH_PORT:-8000}"
EDGE="${EDGE_PORT:-8088}"
GUARD="${GUARD_PORT:-8080}"

# shortcut: ports are checked only when nothing of this project runs yet; a partly running stack skips it.
if [ -z "$(docker compose ps -q 2>/dev/null)" ]; then
  for p in "$DASH_PORT" "$EDGE" "$GUARD"; do
    if (exec 3<>"/dev/tcp/127.0.0.1/$p") 2>/dev/null; then
      die "port $p is already in use; set another one in deploy/.env"
    fi
  done
fi

say "Starting self-hosted Flagsmith, Postgres, the public edge and the guard"
docker compose up -d --build --wait

# The guard image has no shell for a Compose healthcheck, so every door is checked from here.
wait_for() {
  for _ in $(seq 1 60); do
    curl -fsS -o /dev/null "$2" 2>/dev/null && { printf '  %-22s ok\n' "$1"; return 0; }
    sleep 2
  done
  die "$1 did not answer at $2; see 'docker compose logs'"
}
say "Waiting for every service"
wait_for "Flagsmith" "http://localhost:${DASH_PORT}/health/"
wait_for "edge" "http://localhost:${EDGE}/health"
wait_for "guard" "http://localhost:${GUARD}/healthz"

cat <<EOF

Running.
  Flagsmith dashboard: http://localhost:${DASH_PORT}/   (this machine only; create your admin account here)
  Public edge:         http://localhost:${EDGE}/      (SDK paths only; point your tunnel or proxy here)
  Results page:        http://localhost:${GUARD}/
  Next: set PREVENT_SIGNUP=true in deploy/.env once your admin exists, then run this again.
  Stop:                docker compose -f deploy/compose.yml down
EOF
