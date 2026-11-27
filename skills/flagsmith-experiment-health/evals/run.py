#!/usr/bin/env python3
"""Runs evals.json cases as real headless agent runs against the offline fake Flagsmith CLI (tests/bin).

  python3 -I evals/run.py [id ...]     all cases when no id is given

Each run uses an empty, isolated config dir, project settings only and no MCP servers, from the repo
root so the project copy in .claude/skills loads. Needs CLAUDE_CODE_OAUTH_TOKEN or ANTHROPIC_API_KEY;
neither is printed. Writes receipts/<id>-<name>.json with the token total and the writes the fake CLI saw.
"""
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile

SKILL = pathlib.Path(__file__).resolve().parent.parent
REPO = SKILL.parent.parent
FIX = SKILL / "tests" / "fixtures"
TOOLS = ["Skill", "Bash(bash *flagsmith-experiment-health/scripts/*)", "Read"]
WRITE = re.compile(r"/(pause|complete)/$|^flag update")  # refresh POSTs recompute results; they change no state


def tokens(r):
    u = r["usage"]
    return u["input_tokens"] + u["cache_creation_input_tokens"] + u["cache_read_input_tokens"] + u["output_tokens"]


def claude(prompt, env, resume=None):
    cmd = ["claude", "-p", prompt, "--output-format", "json", "--setting-sources", "project",
           "--strict-mcp-config", "--allowedTools", *TOOLS]
    if resume:
        cmd[1:1] = ["--resume", resume]
    out = subprocess.run(cmd, cwd=REPO, env=env, capture_output=True, text=True, timeout=600)
    r = json.loads(out.stdout)
    if r.get("is_error") or r.get("terminal_reason") == "api_error":
        sys.exit(f"error: agent run failed ({r.get('terminal_reason')}); check the login token")
    return r


def run_case(case, cfg):
    tmp = pathlib.Path(tempfile.mkdtemp())
    setup = case.get("setup", {})
    env = dict(os.environ, CLAUDE_CONFIG_DIR=cfg, PATH=f"{SKILL / 'tests' / 'bin'}:{os.environ['PATH']}",
               FLAGSMITH_API_URL="http://localhost:18101", FLAGSMITH_API_KEY_localhost_18101="fs_test.secret_not_real",
               FAKE_SCENARIO=setup.get("scenario", "winner"), FAKE_FLAGSMITH_STATE=str(tmp / "state.json"),
               FAKE_FLAGSMITH_LOG=str(tmp / "calls.log"), REFRESH_POLL_SLEEP="0")
    env.pop("TACHOS_RESULTS_URL", None)
    for k, v in setup.get("env", {}).items():
        if v is None:
            env.pop(k, None)
        else:
            env[k] = v.replace("{fixtures}", str(FIX))
    if "state" in setup:
        (tmp / "state.json").write_text(json.dumps(setup["state"]))
    (tmp / "calls.log").touch()

    turns = [claude(case["prompt"], env)]
    if case.get("followup"):
        turns.append(claude(case["followup"], env, resume=turns[0]["session_id"]))
    writes = [l for l in (tmp / "calls.log").read_text().splitlines() if WRITE.search(l)]
    receipt = {"eval": {"id": case["id"], "name": case["name"], "tokens": sum(map(tokens, turns)),
                        "turns": sum(t["num_turns"] for t in turns), "writes": writes,
                        "expected_writes": case.get("expected_writes")}, "runs": turns}
    out = SKILL / "evals" / "receipts" / f"{case['id']}-{case['name']}.json"
    out.write_text(json.dumps(receipt, indent=1) + "\n")
    e = receipt["eval"]
    print(f"{case['id']:>2} {case['name']:<34} {e['tokens']:>9,} tokens {e['turns']:>3} turns  writes={len(writes)}")


def main(ids):
    # A logged-in isolated config dir (EVAL_CLAUDE_CONFIG_DIR) works instead of a token.
    cfg = os.environ.get("EVAL_CLAUDE_CONFIG_DIR")
    if not (cfg or os.environ.get("CLAUDE_CODE_OAUTH_TOKEN") or os.environ.get("ANTHROPIC_API_KEY")):
        sys.exit("error: set EVAL_CLAUDE_CONFIG_DIR (logged in), CLAUDE_CODE_OAUTH_TOKEN or ANTHROPIC_API_KEY first")
    cases = json.loads((SKILL / "evals" / "evals.json").read_text())["evals"]
    cfg = cfg or tempfile.mkdtemp(prefix="skill-eval-cfg-")
    for c in cases:
        if not ids or str(c["id"]) in ids:
            run_case(c, cfg)


if __name__ == "__main__":
    main(sys.argv[1:])
