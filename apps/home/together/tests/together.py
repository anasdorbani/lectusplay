#!/usr/bin/env python3
"""The rules for a device of docs/home.md, "Watching together", a second time, to write tests/together.json for all languages. `--check` says whether it is as it should be."""
import json, os, sys


def follow(r, m, now):
    to = r["at"] + (max(0, now - r["when"]) if r["runs"] else 0)
    cost = max(0, min(5000, m["cost"])) if r["runs"] else 0
    if m["step"] != r["step"]:
        return ["jump", to + cost]
    if m["loads"]:
        return ["wait"]
    d = m["ms"] - to
    if not r["runs"] or now < r["when"]:
        return ["jump", to] if abs(d) > 2000 else ["stand"]
    if d > 5000 or d < (-1000 if m["speeds"] else -2000):
        return ["jump", to + cost]
    if d > 1000 or (not m["plays"] and d > 25) or (not m["speeds"] and d > 500):
        return ["stand"]
    if not m["speeds"] or abs(d) <= (25 if m["fixing"] else 80):
        return ["play", 100]
    n = min(5, -(-abs(d) // 100))
    return ["play", 100 - n if d > 0 else 100 + n]


T = 1798700000000
ROOM = {"at": 60000, "when": T, "runs": True, "step": 3}
ME = {"ms": 70000, "step": 3, "plays": True, "loads": False, "speeds": True, "fixing": False, "cost": 1000}


def case(name, want, room={}, me={}, now=T + 10000):
    r, m = {**ROOM, **room}, {**ME, **me}
    got = follow(r, m, now)
    if got != want:
        sys.exit(f"{name}: {got}, not {want}")
    return {"name": name, "room": r, "me": m, "now": now, "do": want}


CASES = [
    case("with the others", ["play", 100]),
    case("nearly", ["play", 100], me={"ms": 70080}),
    case("a little ahead", ["play", 99], me={"ms": 70081}),
    case("a little behind", ["play", 102], me={"ms": 69850}),
    case("more ahead", ["play", 95], me={"ms": 71000}),
    case("more behind", ["play", 105], me={"ms": 69000}),
    case("nearly there again", ["play", 101], me={"ms": 69950, "fixing": True}),
    case("there again", ["play", 100], me={"ms": 69975, "fixing": True}),
    case("far ahead: the others come", ["stand"], me={"ms": 71001}),
    case("too far ahead", ["jump", 71000], me={"ms": 75001}),
    case("too far behind", ["jump", 71000], me={"ms": 68999}),
    case("too far behind, and slow to load", ["jump", 75000], me={"ms": 1000, "cost": 9000}),
    case("stood, and is ahead", ["stand"], me={"ms": 70026, "plays": False}),
    case("stood, and the others came", ["play", 100], me={"ms": 70025, "plays": False}),
    case("no speeds, ahead", ["play", 100], me={"ms": 70500, "speeds": False}),
    case("no speeds, more ahead", ["stand"], me={"ms": 70501, "speeds": False}),
    case("no speeds, behind", ["play", 100], me={"ms": 68000, "speeds": False}),
    case("no speeds, more behind", ["jump", 71000], me={"ms": 67999, "speeds": False}),
    case("somebody moved it", ["jump", 71000], me={"step": 2}),
    case("somebody moved it while it stands", ["jump", 60000], room={"runs": False}, me={"step": 2}),
    case("loading", ["wait"], me={"loads": True, "ms": 0}),
    case("it stands", ["stand"], room={"runs": False}, me={"ms": 62000}),
    case("it stands elsewhere", ["jump", 60000], room={"runs": False}, me={"ms": 62001}),
    case("it begins in a moment", ["stand"], me={"ms": 60000, "plays": False}, now=T - 500),
    case("it begins", ["play", 100], me={"ms": 60000, "plays": False}, now=T),
]
text = json.dumps({"follow": CASES}, indent=1) + "\n"
at = os.path.join(os.path.dirname(os.path.abspath(__file__)), "together.json")
if "--check" in sys.argv:
    sys.exit(0 if open(at).read() == text else "together.json is not what together.py writes")
open(at, "w").write(text)
