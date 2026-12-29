import json, sys
d = json.load(open(sys.argv[1])); print(d['platform'], d['mode'], d['player']['mpv'], 'FFmpeg', d['player']['ffmpeg'], 'set', d['player'].get('set'), 'control', d['player'].get('without_media_kit_after_5s'))
for r in d['results']:
    skip = ('name', 'fail', 'errors', 'from', 'to', 'over_seconds', 'tone_level', 'warnings')
    print('PASS' if not r['fail'] else 'FAIL', '|', r['name'], '|', ', '.join(f'{k}={v}' for k, v in r.items() if k not in skip), '|', '; '.join(r['fail'] + r['errors'] + r.get('warnings', [])))
sys.exit(any(r['fail'] for r in d['results']))
