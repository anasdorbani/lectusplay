#!/usr/bin/env python3
"""Deals the tests out to several computers, so that they run at the same time: apps/pack/part.py tv 2/4   or   apps/pack/part.py app 1/5
Prints what the second of four has to run. Every test belongs to exactly one part, new ones too, without a list to keep."""
import glob, os, re, sys

repo = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..')
# Seconds on GitHub of the files that take long; any other counts as 4. Only for even parts: a wrong number makes nothing fail.
LONG = dict(devices=62, pages=56, begin=45, watch=40, admin=39, settings=35, add=25, setup=22, live_look=20, browse=13)


def tv():
    """Each test of the TV app by itself, dealt like cards: most are in a few big files."""
    names = []
    for f in sorted(glob.glob(os.path.join(repo, 'app/src/test/java/**/*Test.java'), recursive=True)):
        text = open(f, encoding='utf8').read()
        here = re.findall(r'@Test\b(?:\([^)]*\))?(?:\s+@\w+(?:\([^)]*\))?)*\s+public\s+void\s+(\w+)\(', text)
        if len(here) != len(re.findall(r'@Test\b', text)):
            sys.exit(f'::error::{f} has a test that part.py cannot read')
        names += [f'{os.path.basename(f)[:-5]}.{n}' for n in here]
    return [names[i::parts] for i in range(parts)]


def app():
    """Whole files of the phone and computer app: the longest first, each to the part with the least so far."""
    cost = {f: LONG.get(os.path.basename(f)[:-10], 4) for f in glob.glob(os.path.join(repo, 'apps/lectusplay/test/**/*_test.dart'), recursive=True)}
    dealt = [[] for _ in range(parts)]
    for f in sorted(cost, key=lambda f: (-cost[f], f)):
        min(dealt, key=lambda p: sum(cost[x] for x in p)).append(f)
    return [[os.path.relpath(f, os.path.join(repo, 'apps/lectusplay')) for f in p] for p in dealt]


what, part = sys.argv[1:]
number, parts = map(int, part.split('/'))
mine = {'tv': tv, 'app': app}[what]()[number - 1]
if not mine:
    sys.exit('::error::Nothing to do for this part')
print(' '.join(f'--tests *.{t}' for t in mine) if what == 'tv' else ' '.join(mine))
