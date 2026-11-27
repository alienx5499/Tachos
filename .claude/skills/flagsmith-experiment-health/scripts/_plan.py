#!/usr/bin/env python3
"""Pure decision logic for act.sh: builds rollout arguments, the state a write should produce,
and checks a re-read against it. No CLI calls, no network, no files.

Usage:
  _plan.py flag-state <flag_get_json>
  _plan.py rollout-args <flag_get_json> <winner>
  _plan.py expect <pause|complete|rollout> <flag_get_json_or_empty> [winner]
  _plan.py verify <expected_json> <after_json>
"""
import json
import sys


def flag_state(flag):
    # `flagsmith flag get --json` shape: {feature, enabled, value, variants: [{key, weight}]}
    weights = [{"key": v.get("key") or str(v.get("id")), "weight": v.get("weight")} for v in flag.get("variants") or []]
    return {"flag": flag.get("feature"), "enabled": flag.get("enabled"), "value": flag.get("value"), "weights": weights}


def _keys(flag):
    return [v.get("key") for v in flag.get("variants") or [] if v.get("key")]


def _is_control(flag, winner):
    return winner == "control" or (winner == flag.get("value") and winner not in _keys(flag))


def rollout_args(flag, winner):
    keys = _keys(flag)
    if _is_control(flag, winner):
        args = ["--enable"]
        for k in keys:
            args += ["--weight", f"{k}=0"]
        if not keys and flag.get("value") is not None:
            args += ["--value", str(flag.get("value"))]
        return args
    if keys and winner not in keys:
        raise ValueError(f"winner '{winner}' not in variant keys {keys}")
    args = ["--enable", "--weight", f"{winner}=100"]
    for k in keys:
        if k != winner:
            args += ["--weight", f"{k}=0"]
    return args


def expected(action, flag, winner):
    if action == "pause":
        return {"status": "paused"}
    if action == "complete":
        return {"status": "completed"}
    keys = _keys(flag)
    if _is_control(flag, winner):
        if keys:
            return {"enabled": True, "weights": {k: 0 for k in keys}}
        return {"enabled": True, "value": flag.get("value")}
    if keys:
        return {"enabled": True, "weights": {k: (100 if k == winner else 0) for k in keys}}
    return {"enabled": True, "value": winner}


def matches(want, after):
    if "status" in want and after.get("status") != want["status"]:
        return False
    if "enabled" in want and bool(after.get("enabled")) != want["enabled"]:
        return False
    if "weights" in want:
        got = {w["key"]: w["weight"] for w in after.get("weights") or []}
        if any(got.get(k) != v for k, v in want["weights"].items()):
            return False
    if "value" in want and str(after.get("value")) != str(want["value"]):
        return False
    return True


def main(argv):
    cmd = argv[1] if len(argv) > 1 else ""
    if cmd == "flag-state":
        print(json.dumps(flag_state(json.loads(argv[2])), separators=(",", ":")))
    elif cmd == "rollout-args":
        try:
            print(" ".join(rollout_args(json.loads(argv[2]), argv[3])))
        except ValueError as e:
            sys.stderr.write(f"error: {e}\n")
            return 2
    elif cmd == "expect":
        flag = json.loads(argv[3]) if argv[3] else {}
        print(json.dumps(expected(argv[2], flag, argv[4] if len(argv) > 4 else ""), separators=(",", ":")))
    elif cmd == "verify":
        return 0 if matches(json.loads(argv[2]), json.loads(argv[3])) else 1
    else:
        sys.stderr.write(__doc__)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
