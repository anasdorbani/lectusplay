"""Writes the list of team badges and colours that both apps carry (teams.json), once a season: python3 apps/pack/teams.py
From the public team lists of ESPN. It holds names, colours and the address of each badge, never a picture. A name that two teams of a sport share is left out."""
import json, pathlib, re, urllib.request
from concurrent.futures import ThreadPoolExecutor
P = pathlib.Path(__file__).resolve().parents[2]
FROM = {'Football': ['soccer/' + x for x in 'eng.1 eng.2 eng.3 eng.4 sco.1 esp.1 esp.2 ger.1 ger.2 ita.1 ita.2 fra.1 fra.2 ned.1 por.1 bel.1 tur.1 gre.1 ksa.1 usa.1 mex.1 bra.1 arg.1 uefa.champions uefa.europa uefa.europa.conf fifa.world caf.nations uefa.euro conmebol.libertadores'.split()],
    'American football': ['football/nfl', 'football/college-football'], 'Basketball': ['basketball/nba', 'basketball/wnba'], 'Ice hockey': ['hockey/nhl'], 'Baseball': ['baseball/mlb']}
SMALL = {'fc', 'afc', 'cf', 'sc', 'ac', 'bc', 'the', 'utd', 'united', 'club', 'de'}          # as in Games.java and live_data.dart
def key(n):
    w = [x for x in re.split(r'[\W_]+', n.lower()) if x]
    return ''.join([x for x in w if x not in SMALL] or w)
def teams(l):
    try:
        with urllib.request.urlopen(urllib.request.Request(f'https://site.api.espn.com/apis/site/v2/sports/{l}/teams?limit=400', headers={'User-Agent': 'LectusPlay'}), timeout=30) as r: return [t['team'] for t in json.load(r)['sports'][0]['leagues'][0]['teams']]
    except (OSError, LookupError, ValueError) as e: print('without', l, e); return []
out = {}
with ThreadPoolExecutor(6) as pool:
    for sport, l in FROM.items():
        known, sure, twice = {}, {}, set()
        for t in (t for x in pool.map(teams, l) for t in x):
            logo = next((x['href'] for x in t.get('logos') or []), '')
            if not logo.startswith('https://a.espncdn.com/i/'): continue
            v = logo[len('https://a.espncdn.com/i/'):] + '|' + (t.get('color') or '') + '|' + (t.get('alternateColor') or '')
            sure.setdefault(key(t['displayName']), v)
            for k in {key(t.get(n) or '') for n in ('shortDisplayName', 'name', 'location')} - {''}:
                if known.setdefault(k, v).split('|')[0] != v.split('|')[0]: twice.add(k)
        out[sport] = dict(sorted({**{k: v for k, v in known.items() if k not in twice}, **sure}.items()))
        print(sport, len(out[sport]))
for f in ('app/src/main/assets/teams.json', 'apps/lectusplay/assets/sport/teams.json'): (P / f).write_text(json.dumps(out, ensure_ascii=False, indent=0, separators=(',', ':')) + '\n')
