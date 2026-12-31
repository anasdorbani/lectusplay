#!/usr/bin/env python3
"""The rules of docs/home.md, "Live TV", a second time and only from that text, to write tests/channels.json for all languages:
    python3 apps/core/tests/channels.py            writes it
    python3 apps/core/tests/channels.py --check    says whether it is as it should be
What must come out stands with each case in words that people can read; this checks both."""
import json, os, sys

LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
ALL = (1 << 64) - 1
DOTS = "." * 17


def hash64(b):
    h = 0xCBF29CE484222325
    for x in b:
        h = (h ^ x) * 0x100000001B3 & ALL
    h = (h ^ h >> 33) * 0xFF51AFD7ED558CCD & ALL
    h = (h ^ h >> 33) * 0xC4CEB9FE1A85EC53 & ALL
    return h ^ h >> 33


def letters(text, n):
    h = hash64(text.encode())
    return "".join(LETTERS[h >> 6 * (n - 1 - i) & 63] for i in range(n))


def tidy(s):
    return "".join(chr(ord(c) + 32) if "A" <= c <= "Z" else c for c in s if c > " ")


def entry(c, only_number=False):
    called = tidy(c["name"]) + "\n" + str(c["quality"])
    return letters(c["id"], 5) + letters(called, 2) + letters(c["guide"], 2) + ("." * 7 if only_number else letters(called + "\n" + c["guide"], 7))


def find(channels, wanted):
    """wanted: (sid, entry), each leads to a place or None."""
    es = [entry(c) for c in channels]
    out, had = {}, set()
    number = lambda e, w: e[:5] == w[:5]
    steps = (
        lambda i, w: number(es[i], w) and es[i][9:] == w[9:],
        lambda i, w: es[i][9:] == w[9:] and i not in had,
        lambda i, w: number(es[i], w) and (es[i][5:7] == w[5:7] or es[i][7:9] == w[7:9]),
    )
    for like in steps:
        for w in wanted:
            if w in out:
                continue
            i = next((i for i, c in enumerate(channels) if c["sid"] == w[0] and like(i, w[1])), None)
            if i is not None:
                out[w] = None if i in had else i
                had.add(i)
    return [out.get(w) for w in wanted]


def cut(s, n):
    return [s[i : i + n] for i in range(0, len(s) - n + 1, n)]


def pairs(v, s):
    return [None if x == DOTS else (v["of"][LETTERS.index(x[0])], x[1:]) for x in cut(s, 17)]


def see(who, channels, groups, records):
    names, guides, shifts, whole = {}, {}, {}, {}
    records = sorted(records, key=lambda r: r["k"].encode())
    chan = [(r["k"].split("|"), r["v"]) for r in records if r["k"].startswith("chan|")]
    found = find(channels, [(k[1], k[2]) for k, _ in chan if len(k) == 3])
    ok = lambda v: isinstance(v.get("shift"), int) and abs(v["shift"]) <= 1440
    for i, (k, v) in zip(found, [x for x in chan if len(x[0]) == 3]):
        if i is None:
            continue
        if v.get("name", "").strip():
            names[i] = v["name"].strip()
        if "guide" in v:
            guides[i] = v["guide"]
        if ok(v):
            shifts[i] = v["shift"]
    for k, v in chan:
        if len(k) == 2 and ok(v):
            for i, c in enumerate(channels):
                if c["sid"] == k[1]:
                    shifts.setdefault(i, v["shift"])
    shifts = {i: n for i, n in shifts.items() if n}

    gone = set()
    mine = [(r["k"].split("|"), r["v"]) for r in records if r["k"].split("|")[0] in ("hide", "group", "order") and r["k"].split("|")[1] == who]
    for k, v in mine:
        if k[0] == "hide" and k[3] == "groups":
            for id, name in v["groups"]:
                here = [(i, g) for i, g in enumerate(groups) if g["sid"] == k[2]]
                same = [(i, g) for i, g in here if tidy(g["name"]) == tidy(name)]
                l = [i for i, g in same if g["id"] == id] or [i for i, g in same] or [i for i, g in here if g["id"] == id]
                gone.update(l[:1])
    out = {i for i, c in enumerate(channels) if any(groups[g]["sid"] == c["sid"] and groups[g]["id"] == c["group"] for g in gone)}
    for which, do in (("show", out.discard), ("hide", out.add)):
        for sid in {k[2] for k, _ in mine if k[0] == "hide"}:
            es = [(sid, e) for k, v in mine if k[0] == "hide" and k[2] == sid and k[3] != "groups" for e in cut(v.get(which, ""), 16)]
            for i in find(channels, es):
                if i is not None:
                    do(i)

    line = list(range(len(channels)))
    runs = [pairs(v, r) for k, v in mine if k[0] == "order" for r in v["runs"]]
    runs = [r for r in runs if len(r) > 1]
    found = iter(find(channels, [x for r in runs for x in r if x]))
    for r in runs:
        at = [next(found) if x else None for x in r]
        after, before, items = at[0], at[1], [i for i in at[2:] if i is not None]
        if after is None and before is None and r[0] is not None:
            continue
        if after is None:
            p = line.index(before) if before is not None else 0
            after = line[p - 1] if p else None
        for i in items:
            if i != after:
                line.remove(i)
                line.insert(line.index(after) + 1 if after is not None else 0, i)
            after = i
    limited = {i for i, c in enumerate(channels) if c.get("limited")}
    own = []
    for k, v in sorted((x for x in mine if x[0][0] == "group"), key=lambda x: (x[1]["at"], x[0][2])):
        l = find(channels, [x for x in pairs(v, v["items"]) if x])
        own.append({"id": k[2], "name": v["name"], "channels": [i for i in l if i is not None and i not in out and i not in limited]})
    s = lambda d: {str(i): d[i] for i in sorted(d)}
    return {
        "order": [i for i in line if i not in out and i not in limited],
        "hidden": [i for i in line if i in out and i not in limited],
        "groups": sorted(gone),
        "own": own,
        "names": s(names),
        "guides": s(guides),
        "shifts": s(shifts),
    }


# ---- the cases

A, B = "00aabbccddeeff00", "11aabbccddeeff11"


def ch(sid, id, name, group="1", guide="", quality=0, **more):
    return {"sid": sid, "id": str(id), "name": name, "quality": quality, "guide": guide, "group": group, **more}


SPORTS = [ch(A, 1, "Pitch One", guide="pitch1.uk"), ch(A, 2, "Court Two", guide="court2.uk", quality=2), ch(A, 3, "Regatta", guide="regatta.uk", quality=2), ch(A, 4, "Velo", "1"), ch(A, 5, "Harbour News", "2", "harbour.uk"), ch(A, 6, "Été en ville", "2"), ch(B, 1, "Pitch One", "7")]
GROUPS = [{"sid": A, "id": "1", "name": "Sports"}, {"sid": A, "id": "2", "name": "News"}, {"sid": B, "id": "7", "name": "Sports"}]
# The same after the service gave out new numbers: also numbers that were those of others.
MOVED = [ch(A, 3, "Pitch One", "9", "pitch1.uk"), ch(A, 1, "Court Two", "9", "court2.uk", 2), ch(A, 77, "Regatta", "9", "regatta.uk", 2), ch(A, 78, "VELO ", "9"), ch(A, 2, "Harbour News", "1", "harbour.uk"), ch(A, 80, "Été en ville", "1"), ch(B, 1, "Pitch One", "7")]
MOVED_GROUPS = [{"sid": A, "id": "1", "name": "NEWS"}, {"sid": A, "id": "9", "name": "Sports"}, {"sid": B, "id": "7", "name": "Sports"}]


def hide(who, sid, l, show=(), dots=False):
    parts = {}
    for name, cs in (("hide", l), ("show", show)):
        for c in cs:
            e = entry(c, dots)
            parts.setdefault(e[0], {}).setdefault(name, []).append(e)
    return [{"k": f"hide|{who}|{sid}|{p}", "v": {n: "".join(sorted(x)) for n, x in v.items()}} for p, v in sorted(parts.items())]


def seventeen(of, l):
    o = ""
    for c in l:
        if c is None:
            o += DOTS
            continue
        if c["sid"] not in of:
            of.append(c["sid"])
        o += LETTERS[of.index(c["sid"])] + entry(c)
    return o


def group(who, id, name, at, l):
    of = []
    items = seventeen(of, l)
    return {"k": f"group|{who}|{id * 16}", "v": {"name": name, "at": at, "of": of, "items": items}}


def order(who, *runs):
    of = []
    runs = [seventeen(of, r) for r in runs]
    return {"k": f"order|{who}", "v": {"of": of, "runs": runs}}


def chan(c, **v):
    return {"k": f"chan|{c['sid']}|{entry(c)}", "v": v}


def cases():
    P, C, R, V, H, E, Q = SPORTS
    out = []

    def case(name, records, channels=SPORTS, all_groups=GROUPS, who="5", **want):
        base = {"order": [i for i, c in enumerate(channels) if not c.get("limited")], "hidden": [], "groups": [], "own": [], "names": {}, "guides": {}, "shifts": {}}
        want = {**base, **want}
        got = see(who, channels, all_groups, records)
        if got != want:
            sys.exit(f"{name}\n got {got}\nwant {want}")
        out.append({"name": name, "who": who, "channels": channels, "groups": all_groups, "records": records, "gives": want})

    home = [chan(R, name="Rowing with Grandpa", guide="river.uk", shift=60), chan(V, guide=""), {"k": f"chan|{A}", "v": {"shift": -30}}, chan(H, shift=0)]
    case("nothing", [])
    case("names, guides and hours for everybody", home, names={"2": "Rowing with Grandpa"}, guides={"2": "river.uk", "3": ""}, shifts={"0": -30, "1": -30, "2": 60, "3": -30, "5": -30})
    case("the same with new numbers", home, MOVED, MOVED_GROUPS, names={"2": "Rowing with Grandpa"}, guides={"2": "river.uk", "3": ""}, shifts={"0": -30, "1": -30, "2": 60, "3": -30, "5": -30})
    case("strange values are as the service says", [chan(R, name="  ", shift=1441), chan(V, shift="x"), {"k": f"chan|{B}", "v": {}}])
    mine = hide("5", A, [C, E]) + [group("5", "b", "Mornings", 1, [H, E, P]), group("5", "a", "Sport with dad", 0, [Q, C, R]), order("5", [None, P, V], [R, V, H])]
    case("one person", mine + hide("6", A, [P]) + [group("6", "c", "Not mine", 0, [P])], order=[3, 0, 2, 4, 6], hidden=[1, 5], own=[{"id": "a" * 16, "name": "Sport with dad", "channels": [6, 2]}, {"id": "b" * 16, "name": "Mornings", "channels": [4, 0]}])
    case("one person, with new numbers", mine, MOVED, MOVED_GROUPS, order=[3, 0, 2, 4, 6], hidden=[1, 5], own=[{"id": "a" * 16, "name": "Sport with dad", "channels": [6, 2]}, {"id": "b" * 16, "name": "Mornings", "channels": [4, 0]}])
    case("nobody", mine, who="")
    cats = [{"k": f"hide|5|{A}|groups", "v": {"groups": [["1", "Sports"]]}}]
    case("a whole category, without one of it", cats + hide("5", A, [H], [R, H]) + [group("5", "a", "All", 0, [P, R, H])], order=[2, 5, 6], hidden=[0, 1, 3, 4], groups=[0], own=[{"id": "a" * 16, "name": "All", "channels": [2]}])
    case("the category has another number, and its old one is another category", cats, MOVED, MOVED_GROUPS, order=[4, 5, 6], hidden=[0, 1, 2, 3], groups=[1])
    case("the category has another name", cats, all_groups=[{"sid": A, "id": "1", "name": "Sports 2027"}] + GROUPS[1:], order=[4, 5, 6], hidden=[0, 1, 2, 3], groups=[0])
    young = [{**c, "limited": i in (1, 4)} for i, c in enumerate(SPORTS)]
    case("limits go before all of it", hide("5", A, [H, R]) + [group("5", "a", "Mine", 0, [C, H, R, P]), order("5", [None, None, C, P])], young, order=[0, 3, 5, 6], hidden=[2], own=[{"id": "a" * 16, "name": "Mine", "channels": [0]}])
    twice = [ch(A, 1, "Regatta", "1", "regatta.uk"), ch(A, 2, "Regatta", "2", "regatta.uk"), ch(A, 3, "Regatta", "3", "regatta.uk", 3), ch(A, 4, "Regatta", "3")]
    case("a channel that is there more than once", hide("5", A, [twice[1]]) + [group("5", "a", "G", 0, [twice[1], twice[0], twice[3]])], twice, [], order=[0, 2, 3], hidden=[1], own=[{"id": "a" * 16, "name": "G", "channels": [0, 3]}])
    case("one of two is gone, and the other had been left", hide("5", A, [twice[1]], dots=True), [twice[0], twice[2]], [])
    case("one of two is gone, and any of them was meant", hide("5", A, [twice[1]]), [twice[0], twice[2]], [], order=[1], hidden=[0])
    case("another name with the same number and guide, or the same number without a guide", hide("5", A, [R, V]), [{**R, "name": "Regatta Plus", "quality": 3}, {**V, "name": "Velo Live"}, P], order=[2], hidden=[0, 1])
    case("the number belongs to another channel now", hide("5", A, [R]) + [chan(P, name="First")], [{**R, "name": "Tides", "guide": "tides.uk"}, {**V, "id": "1", "guide": "velo.uk"}])
    late = {**R, "guide": "old.uk"}
    older = {**R, "guide": "older.uk"}
    case("two records for one channel: the one that is still right counts", [chan(late, name="Old", shift=30), chan(R, name="New")], names={"2": "New"})
    first, second = sorted([entry(late), entry(older)])
    case("two old records for one channel: the first key counts", [{"k": f"chan|{A}|{second}", "v": {"name": "Second", "shift": 30}}, {"k": f"chan|{A}|{first}", "v": {"name": "First"}}], names={"2": "First"})
    case("two channels changed numbers", hide("5", A, [P]) + [chan(C, name="Tennis")], [{**P, "id": "2"}, {**C, "id": "1"}], order=[1], hidden=[0], names={"1": "Tennis"})
    gone = ch(A, 99, "Gone")
    case("moved beside channels that are gone", [order("5", [gone, P, H], [gone, gone, V], [None, gone, E], [gone, None, R])], order=[5, 4, 0, 1, 2, 3, 6])
    case("a run in a run", [order("5", [None, None, Q, gone, H], [H, P, Q, H, H], [Q, None, P])], order=[6, 0, 4, 1, 2, 3, 5])
    case("texts that are too short or no entries", [{"k": f"hide|5|{A}|A", "v": {"hide": "short"}}, {"k": "order|5", "v": {"of": [], "runs": ["", "x", DOTS]}}])
    return out


def main():
    P, C, R, V, H, E, Q = SPORTS
    entries = [{"channel": c, "entry": entry(c), "part": entry(c)[0]} for c in SPORTS + MOVED[3:4]]
    assert entries[3]["entry"][5:] == entries[7]["entry"][5:], "capitals and spaces do not count"
    suggest = [
        {"name": "Regatta", "guide": [["river.uk", ["River One"]], ["regattaplus.uk", ["Regatta Plus"]], ["regatta.uk", ["Regatta HD"]], ["regatta2.uk", ["Regatta 2"]], ["news.uk", ["Harbour News"]]], "gives": [2, 1, 3]},
        {"name": "Harbour TV 2", "guide": [["h1", ["Harbour TV 1"]], ["harbourtv2.fr", []], ["h2", ["HARBOUR TV2 FHD"]], ["x", ["Tides"]]], "gives": [1, 2, 0]},
        {"name": "Été+", "guide": [["ete", ["Ete"]], ["eteplus", ["ÉTÉ Plus"]], ["4k", ["4K"]]], "gives": [1, 0]},
        {"name": "HD", "guide": [["hd", ["HD"]], ["", [""]]], "gives": [0]},
    ]
    text = json.dumps({"entries": entries, "cases": cases(), "suggest": suggest}, ensure_ascii=False, indent=1) + "\n"
    at = os.path.join(os.path.dirname(os.path.abspath(__file__)), "channels.json")
    if "--check" in sys.argv:
        sys.exit(0 if open(at, encoding="utf-8").read() == text else "channels.json is not what channels.py writes")
    open(at, "w", encoding="utf-8").write(text)


if __name__ == "__main__":
    main()
