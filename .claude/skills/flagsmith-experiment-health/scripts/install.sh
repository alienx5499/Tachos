#!/usr/bin/env bash
# Installs this skill into <project>/.claude/skills (default: current directory) or, with --user, ~/.claude/skills.
# Safe to run again: it replaces only its own folder. Checks prerequisites locally; never prints credential values.
set -euo pipefail

SRC="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
NAME="$(basename "$SRC")"

if [ "${1:-}" = "--help" ] || [ "${1:-}" = "-h" ]; then
  cat <<'EOF'
Usage: install.sh [project_dir]     installs into <project_dir>/.claude/skills (default: current directory)
       install.sh --user            installs into ~/.claude/skills
Copies SKILL.md, scripts/ and references/ (not tests/ or evals/), then checks the Flagsmith CLI,
python3 and the credential variable the CLI will read. Warnings do not fail the install.
Exit codes: 0 installed, 2 usage.
EOF
  exit 0
fi

if [ "${1:-}" = "--user" ]; then
  [ $# -eq 1 ] || { echo "error: --user takes no project_dir" >&2; exit 2; }
  base="$HOME/.claude/skills"
else
  [ $# -le 1 ] || { echo "error: usage: install.sh [project_dir] | --user" >&2; exit 2; }
  project="${1:-$PWD}"
  [ -d "$project" ] || { echo "error: project_dir not found: $project" >&2; exit 2; }
  base="$(cd "$project" && pwd)/.claude/skills"
fi
dest="$base/$NAME"

mkdir -p "$base"
if [ -d "$dest" ] && [ "$(cd "$dest" && pwd -P)" = "$(cd "$SRC" && pwd -P)" ]; then
  echo "already installed: $dest"
else
  # Stage next to the target, then swap, so a failed copy never leaves a half-installed skill.
  stage="$(mktemp -d "$base/.$NAME.XXXXXX")"
  cp -R "$SRC/SKILL.md" "$SRC/scripts" "$SRC/references" "$stage/"
  rm -rf "$dest"
  mv "$stage" "$dest"
  echo "installed: $dest"
fi

# Prerequisites: report, never fail the install.
if command -v flagsmith >/dev/null 2>&1; then
  ver="$(flagsmith --version 2>&1 | grep -oE '[0-9]+\.[0-9]+\.[0-9]+' | head -n 1 || true)"
  if [ "${ver%%.*}" -ge 2 ] 2>/dev/null; then
    echo "ok: flagsmith CLI $ver"
  else
    echo "warning: flagsmith CLI v2+ required (found ${ver:-unknown}); npm i -g @flagsmith/cli@2.0.0"
  fi
else
  echo "warning: flagsmith CLI not found; npm i -g @flagsmith/cli@2.0.0"
fi
command -v python3 >/dev/null 2>&1 && echo "ok: python3" || echo "warning: python3 not found"

# Same credential rules as the scripts; prints the variable name only.
cred="$( (source "$SRC/scripts/_lib.sh"; resolve_api_context; printf '%s' "$CRED_VAR") 2>&1 || true)"
case "$cred" in
  error:*) echo "warning: ${cred#error: }" ;;
  keyring) echo "ok: no key variable set; the CLI will use its keyring login for ${FLAGSMITH_API_URL:-https://api.flagsmith.com}" ;;
  *) echo "ok: credential variable $cred is set" ;;
esac
