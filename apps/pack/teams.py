"""Writes the list of team colours that both apps carry (teams.json), once a season: python3 apps/pack/teams.py
Football from Wikidata (CC0), the large American leagues by hand below. It holds names and colours, no badge: those belong to the clubs. Of two teams with one name the much better known one counts, otherwise none."""
import json, pathlib, re, urllib.parse, urllib.request
P = pathlib.Path(__file__).resolve().parents[2]
SMALL = {'fc', 'afc', 'cf', 'sc', 'ac', 'bc', 'the', 'utd', 'united', 'club', 'de'}          # as in Games.java and live_data.dart
def key(n):
    w = [x for x in re.split(r'[\W_]+', n.lower()) if x]
    return ''.join([x for x in w if x not in SMALL] or w)
ASK = """SELECT ?t ?name ?hex ?links WHERE { ?t wdt:P641 wd:Q2736; wdt:P6364 ?c; wikibase:sitelinks ?links. ?c wdt:P465 ?hex. ?t rdfs:label ?name. FILTER(LANG(?name)='en' && ?links > 7) }"""
HAND = {
    'Football': 'Real Madrid 00529f|febe10, Paris Saint-Germain 004170|da291c, PSG 004170|da291c, Bayern Munich dc052d|0066b2, Bayern dc052d|0066b2, Inter 010e80|000000, Milan fb090b|000000, Tottenham 132257|ffffff, Newcastle 241f20|ffffff, CF Montreal 003da6|c1c5c8',
    'Basketball': 'Atlanta Hawks e03a3e|c1d32f, Boston Celtics 007a33|ba9653, Brooklyn Nets 000000|777d84, Charlotte Hornets 1d1160|00788c, Chicago Bulls ce1141|000000, Cleveland Cavaliers 860038|041e42, Dallas Mavericks 00538c|002b5e, Denver Nuggets 0e2240|fec524, Detroit Pistons c8102e|1d42ba, Golden State Warriors 1d428a|ffc72c, Houston Rockets ce1141|000000, Indiana Pacers 002d62|fdbb30, Los Angeles Clippers c8102e|1d428a, LA Clippers c8102e|1d428a, Los Angeles Lakers 552583|fdb927, LA Lakers 552583|fdb927, Memphis Grizzlies 5d76a9|12173f, Miami Heat 98002e|f9a01b, Milwaukee Bucks 00471b|eee1c6, Minnesota Timberwolves 0c2340|236192, New Orleans Pelicans 0c2340|c8102e, New York Knicks 006bb6|f58426, Oklahoma City Thunder 007ac1|ef3b24, Orlando Magic 0077c0|c4ced4, Philadelphia 76ers 006bb6|ed174c, Phoenix Suns 1d1160|e56020, Portland Trail Blazers e03a3e|000000, Sacramento Kings 5a2d81|63727a, San Antonio Spurs 5c6468|000000, Toronto Raptors ce1141|000000, Utah Jazz 002b5c|f9a01b, Washington Wizards 002b5c|e31837',
    'American football': 'Arizona Cardinals 97233f|000000, Atlanta Falcons a71930|000000, Baltimore Ravens 241773|9e7c0c, Buffalo Bills 00338d|c60c30, Carolina Panthers 0085ca|101820, Chicago Bears 0b162a|c83803, Cincinnati Bengals fb4f14|000000, Cleveland Browns 311d00|ff3c00, Dallas Cowboys 003594|869397, Denver Broncos fb4f14|002244, Detroit Lions 0076b6|b0b7bc, Green Bay Packers 203731|ffb612, Houston Texans 03202f|a71930, Indianapolis Colts 002c5f|a2aaad, Jacksonville Jaguars 006778|d7a22a, Kansas City Chiefs e31837|ffb81c, Las Vegas Raiders 2b2b2b|a5acaf, Los Angeles Chargers 0080c6|ffc20e, Los Angeles Rams 003594|ffa300, Miami Dolphins 008e97|fc4c02, Minnesota Vikings 4f2683|ffc62f, New England Patriots 002244|c60c30, New Orleans Saints 8f7d52|101820, New York Giants 0b2265|a71930, New York Jets 125740|000000, Philadelphia Eagles 004c54|a5acaf, Pittsburgh Steelers 2b2b2b|ffb612, San Francisco 49ers aa0000|b3995d, Seattle Seahawks 002244|69be28, Tampa Bay Buccaneers d50a0a|34302b, Tennessee Titans 0c2340|4b92db, Washington Commanders 5a1414|ffb612',
    'Ice hockey': 'Anaheim Ducks f47a38|b9975b, Boston Bruins 2b2b2b|fcb514, Buffalo Sabres 003087|ffb81c, Calgary Flames d2001c|faaf19, Carolina Hurricanes ce1126|000000, Chicago Blackhawks cf0a2c|000000, Colorado Avalanche 6f263d|236192, Columbus Blue Jackets 002654|ce1126, Dallas Stars 006847|8f8f8c, Detroit Red Wings ce1126|ffffff, Edmonton Oilers 041e42|ff4c00, Florida Panthers c8102e|041e42, Los Angeles Kings 2b2b2b|a2aaad, Minnesota Wild 154734|a6192e, Montreal Canadiens af1e2d|192168, Nashville Predators 041e42|ffb81c, New Jersey Devils ce1126|000000, New York Islanders 00539b|f47d30, New York Rangers 0038a8|ce1126, Ottawa Senators c52032|c2912c, Philadelphia Flyers f74902|000000, Pittsburgh Penguins 2b2b2b|fcb514, San Jose Sharks 006d75|ea7200, Seattle Kraken 001628|99d9d9, St. Louis Blues 002f87|fcb514, Tampa Bay Lightning 002868|ffffff, Toronto Maple Leafs 00205b|ffffff, Utah Mammoth 2b2b2b|71afe5, Vancouver Canucks 00205b|00843d, Vegas Golden Knights 333f42|b4975a, Washington Capitals 041e42|c8102e, Winnipeg Jets 041e42|004c97',
    'Baseball': 'Arizona Diamondbacks a71930|e3d4ad, Atlanta Braves ce1141|13274f, Baltimore Orioles df4601|000000, Boston Red Sox bd3039|0c2340, Chicago Cubs 0e3386|cc3433, Chicago White Sox 27251f|c4ced4, Cincinnati Reds c6011f|000000, Cleveland Guardians 00385d|e50022, Colorado Rockies 333366|c4ced4, Detroit Tigers 0c2340|fa4616, Houston Astros 002d62|eb6e1f, Kansas City Royals 004687|bd9b60, Los Angeles Angels ba0021|003263, Los Angeles Dodgers 005a9c|ef3e42, Miami Marlins 00a3e0|ef3340, Milwaukee Brewers 12284b|ffc52f, Minnesota Twins 002b5c|d31145, New York Mets 002d72|ff5910, New York Yankees 0c2340|c4ced3, Athletics 003831|efb21e, Philadelphia Phillies e81828|002d72, Pittsburgh Pirates 27251f|fdb827, San Diego Padres 2f241d|ffc425, San Francisco Giants fd5a1e|27251f, Seattle Mariners 0c2c56|005c5c, St. Louis Cardinals c41e3a|0c2340, Tampa Bay Rays 092c5c|8fbce6, Texas Rangers 003278|c0111f, Toronto Blue Jays 134a8e|1d2d5c, Washington Nationals ab0003|14225a'}
with urllib.request.urlopen(urllib.request.Request('https://query.wikidata.org/sparql?query=' + urllib.parse.quote(ASK), headers={'User-Agent': 'LectusPlay build script', 'Accept': 'application/sparql-results+json'}), timeout=55) as r: rows = json.load(r)['results']['bindings']
clubs = {}
for x in rows:
    c = clubs.setdefault(x['t']['value'], [x['name']['value'], int(x['links']['value']), set()])
    c[2].add(x['hex']['value'].lower())
found = {}
for name, links, tones in clubs.values():
    if re.search(r"women|youth|under-\d|reserve|academy| II$| B$", name, re.I): continue
    n = re.sub(r"( men's)? national (association )?football team$", '', name).replace('.', '')
    light = lambda h: abs(sum(int(h[i:i + 2], 16) * k for i, k in ((0, 3), (2, 6), (4, 1))) / 10 - 90)      # the one that is neither white nor black first
    found.setdefault(key(n), []).append((links, '|'.join(sorted(tones, key=lambda h: (light(h), h))[:2])))
out = {'Football': {}}
for k, l in found.items():
    l.sort(reverse=True)
    if len(l) == 1 or l[0][0] > 3 * l[1][0]: out['Football'][k] = l[0][1]
for sport, all_ in HAND.items():
    mine, short = out.setdefault(sport, {}), {}
    for x in all_.split(', '):
        name, tones = x.rsplit(' ', 1)
        mine[key(name)] = tones
        if sport != 'Football': short.setdefault(key(name.split()[-1]), []).append(tones)
    for k, l in short.items():
        if len(l) == 1: mine.setdefault(k, l[0])                                # "Lakers", but neither "Sox" nor "Rangers" of two sports: each sport is a list of its own
    out[sport] = dict(sorted(mine.items()))
    print(sport, len(mine))
for f in ('app/src/main/assets/teams.json', 'apps/lectusplay/assets/sport/teams.json'): (P / f).write_text(json.dumps(out, ensure_ascii=False, indent=0, separators=(',', ':')) + '\n')
