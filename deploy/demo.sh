#!/usr/bin/env bash
# One command from a fresh clone to a populated results page, on SIMULATED traffic:
#   ./deploy/demo.sh
# Needs Docker (Compose v2) and Node 20+. Real experiments are never touched.
# install.sh starts the base stack; this script adds the demo data and the loadtest guard on top.
set -euo pipefail
cd "$(dirname "$0")"

say() { printf '\n== %s\n' "$*"; }

command -v node >/dev/null || { echo "demo.sh needs Node 20+ (https://nodejs.org)" >&2; exit 1; }
./install.sh
set -a; . ./.env; set +a
DASH_PORT="${FLAGSMITH_PORT:-8000}"
LOAD_PORT="${LOADTEST_GUARD_PORT:-8081}"

say "Creating a local admin, organisation, project and API key"
pw_file=.demo-admin-password
[ -f "$pw_file" ] || (umask 077; openssl rand -base64 18 | tr -d '/+=' > "$pw_file")
line="$(docker compose exec -T -e DEMO_ADMIN_PASSWORD="$(cat "$pw_file")" flagsmith flagsmith shell < demo/bootstrap_flagsmith.py 2>/dev/null | grep '^TACHOS_BOOTSTRAP ' | tail -n 1)"
[ -n "$line" ] || { echo "bootstrap failed: run 'docker compose logs flagsmith'" >&2; exit 1; }
json="${line#TACHOS_BOOTSTRAP }"
key="$(node -e 'console.log(JSON.parse(process.argv[1]).key)' "$json")"
email="$(node -e 'console.log(JSON.parse(process.argv[1]).email)' "$json")"

export FLAGSMITH_API_URL="http://localhost:${DASH_PORT}" FLAGSMITH_API_KEY="$key"
say "Creating the loadtest environment, demo flag, metric, experiment and Feature Health webhook"
node loadtest/setup.mjs

say "Sending simulated visits through the edge (the 'new' arm is 800 ms slower on purpose)"
docker compose --profile demo run --rm simulator

say "Starting the guard for the loadtest environment"
docker compose --profile loadtest up -d --build --wait guard-loadtest

for _ in $(seq 1 30); do
  # The guard may still be starting, so a failed poll is not fatal.
  status="$( (curl -fsS "http://localhost:${LOAD_PORT}/results" 2>/dev/null || true) | node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{try{console.log(JSON.parse(s).health?.status??"")}catch{console.log("")}})')"
  [ "$status" = "unhealthy" ] && break
  sleep 2
done

cat <<EOF

Done (simulated traffic only).
  Results page:        http://localhost:${LOAD_PORT}/   (health: ${status:-pending})
  Flagsmith dashboard: http://localhost:${DASH_PORT}/   login ${email} / password in deploy/${pw_file}
  In the dashboard, open project "tachos" > environment "loadtest" > flag tachos_demo_layout: it carries the Unhealthy tag.
  Stop everything:     docker compose --profile demo down
EOF
