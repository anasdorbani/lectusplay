#!/usr/bin/env python3
"""Makes app/src/main/assets/known.txt: well-known movies and shows from Wikidata (CC0), best known first.
Each line: m or s, name, year, kinds. Run now and then; the app fetches newer titles itself."""
import json, re, sys, time, urllib.parse as q, urllib.request as u

def ask(s, tries=4):
    for i in range(tries):
        try:
            r = u.Request('https://query.wikidata.org/sparql?format=json&query=' + q.quote(s), headers={'User-Agent': 'LectusPlay/2.0 (Android TV app)'})
            return [{k: v['value'] for k, v in x.items()} for x in json.loads(u.urlopen(r, timeout=90).read())['results']['bindings']]
        except Exception as e:
            print('  again:', e, file=sys.stderr); time.sleep(20 * (i + 1))
    raise SystemExit('Wikidata did not answer')

out = []
for letter, cls, least in (('m', 'Q11424', 32), ('s', 'Q5398426', 20)):
    ids = sorted(ask('SELECT ?f ?n WHERE{?f wdt:P31 wd:%s;wikibase:sitelinks ?n. FILTER(?n>%d)}' % (cls, least)), key=lambda x: -int(x['n']))
    order = {x['f']: i for i, x in enumerate(ids)}
    print(letter, len(order), file=sys.stderr)
    keys, rows = list(order), {}
    for i in range(0, len(keys), 200):
        time.sleep(3)
        for x in ask('SELECT ?f ?l (MIN(?d) AS ?y) (GROUP_CONCAT(DISTINCT ?gl;separator=", ") AS ?g) WHERE{VALUES ?f{%s} ?f rdfs:label ?l FILTER(lang(?l)="en") OPTIONAL{?f wdt:P577|wdt:P580 ?d} OPTIONAL{?f wdt:P136/rdfs:label ?gl FILTER(lang(?gl)="en")}} GROUP BY ?f ?l' % ' '.join('wd:' + k.split('/')[-1] for k in keys[i:i + 200])):
            rows[x['f']] = x
    for k in keys:
        x = rows.get(k)
        if x and re.match(r'\d{4}', x.get('y', '')): out.append('\t'.join((letter, x['l'].replace('\t', ' '), x['y'][:4], x.get('g', '').replace('\t', ' '))))
open('app/src/main/assets/known.txt', 'w').write('\n'.join(out) + '\n')
print(len(out), 'titles', file=sys.stderr)
