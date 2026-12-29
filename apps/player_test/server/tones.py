"""Listens to what the player sent to the loudspeaker and writes the tone heard during each test (440 Hz; 880 Hz after the language switch)."""
import array, json, math, sys
raw = array.array('h'); raw.frombytes(open(sys.argv[1], 'rb').read()); start = float(sys.argv[2]) - len(raw) / 48000;       # counted back from the end: the recorder starts late
d = json.load(open(sys.argv[3]))
def level(x, f):
    c = 2 * math.cos(2 * math.pi * f / 48000); a = b = 0.0
    for v in x: a, b = v + c * a - b, a
    return math.sqrt(max(0, a * a + b * b - c * a * b)) * 2 / max(1, len(x))
for r in d['results']:
    if 'from' not in r or 'to' not in r: continue
    end = r['to'] - (2.2 if '2 audio' in r['name'] else .6) - (1.5 if r.get('seek_ms') else 0); a = int((end - 1 - start) * 48000); x = raw[a:a + 24000]
    if len(x) < 24000: r['tone'] = None; r['fail'].append('sound was not recorded'); continue
    v = {f: level(x, f) for f in (220, 440, 660, 880, 1320)}; best = max(v, key=v.get); r['tone'] = best if v[best] > 200 else 0; r['tone_level'] = round(v[best])
    # Holes in the sound, in pieces of 20 ms, from half a second after the first picture (a seek makes a short one by itself).
    b = raw[int((r['from'] + (r['first_frame_ms'] or 0) / 1000 + .8 - start) * 48000):int((r['to'] - .3 - start) * 48000)]
    r['silent_ms'] = 20 * sum(max(map(abs, b[i:i + 960])) < 200 for i in range(0, len(b) - 960, 960))
    want = 880 if '2 audio' in r['name'] else 440
    if r['tone'] != want: r['fail'].append(f"heard {r['tone']} Hz, not {want}")
json.dump(d, open(sys.argv[3], 'w'), indent=1)
