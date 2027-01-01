"""The Stalker portal of fake_tv.py, at http://127.0.0.1:8099/c/: the same channels, films and shows, asked for as a portal's own boxes do it.
MAC addresses: 00:1A:79:00:00:01 is known, 00:1A:79:00:00:02 also wants "ann" and "lamp", 00:1A:79:00:00:03 has ended, and no other one is known.
/test/portal?forget=1 makes every key worthless, as portals do after a while; ?lose=3 cuts the line on every third question."""
import json, random, time
from urllib.parse import unquote

KEYS, state = {}, {'lose': 0, 'asked': 0, 'in': set()}
PAGE = 14

def answer(h, q, f):
    """`h` is the request, `q` its question, `f` the module fake_tv."""
    of, act = q.get('type'), q.get('action')
    cookies = dict(c.strip().split('=', 1) for c in (h.headers.get('Cookie') or '').split(';') if '=' in c)
    mac = unquote(cookies.get('mac', ''))
    if 'MAG200' not in (h.headers.get('User-Agent') or '') or not mac: return h.reply('<html>A portal</html>', 'text/html')
    say = lambda js: h.reply({'js': js})
    if act == 'handshake':
        KEYS[mac] = '%032X' % random.getrandbits(128); return say({'token': KEYS[mac], 'random': 'x'})
    if h.headers.get('Authorization') != 'Bearer ' + KEYS.get(mac, '-'): return h.reply('Authorization failed.', 'text/html')
    state['asked'] += 1
    if state['lose'] and state['asked'] % state['lose'] == 0: h.close_connection = True; return h.connection.close()
    known = mac in ('00:1A:79:00:00:01', '00:1A:79:00:00:02', '00:1A:79:00:00:03')
    if act == 'do_auth': state['in'] |= {mac} if (q.get('login'), q.get('password')) == ('ann', 'lamp') else set(); return say(mac in state['in'])
    if act == 'get_profile':
        if mac.endswith('02') and mac not in state['in']: return say({'id': '', 'status': 2})
        return say({'id': '7' if known else None, 'status': 0, 'blocked': '0', 'name': 'x'})
    if act == 'get_main_info': return say({'mac': mac, 'phone': 'March 4, 2019, 12:00 am' if mac.endswith('03') else 'March 4, 2031, 12:00 am'})
    if not known: return h.reply('Authorization failed.', 'text/html')
    def page(l):
        p = max(1, int(q.get('p') or 1)); return say({'total_items': len(l), 'max_page_items': PAGE, 'cur_page': p, 'selected_item': 0, 'data': l[(p - 1) * PAGE:p * PAGE]})
    def day(t): return time.strftime('%Y-%m-%d', time.localtime(t))
    def told(c, i, a, b, n, d): return dict(id=str(c * 100000 + i), ch_id=str(c), start_timestamp=str(a), stop_timestamp=str(b), name=n, descr=d, time=time.strftime('%Y-%m-%d %H:%M:%S', time.localtime(a)))
    lives = {c['stream_id']: c for c in f.live()}
    if of == 'itv':
        if act == 'get_genres': return say([{'id': '*', 'title': 'All'}] + [{'id': str(i + 1), 'title': c} for i, (c, _) in enumerate(f.LCATS)])
        if act == 'get_all_channels':
            # Every second one plays as it is; the others need a link.
            return say({'total_items': len(lives), 'data': [dict(id=str(i), name=c['name'], number=str(c['num']), cmd=f'ffmpeg http://HOST/live/portal/x/{i}.ts' if i % 2 else f'ffrt http://localhost/ch/{i}_', logo=c['stream_icon'] or '', tv_genre_id=c['category_id'],
                censored=int(c['is_adult']), use_http_tmp_link='0' if i % 2 else '1', enable_tv_archive=c['tv_archive'], tv_archive_duration=168 if c['tv_archive'] else 0, xmltv_id=c['epg_channel_id'] or '') for i, c in lives.items()]})
        if act == 'get_epg_info':
            end = time.time() + int(q['period']) * 3600
            return say({'data': {str(i): [told(i, k, *p) for k, p in enumerate(f.programmes(c['epg_channel_id'])) if p[1] > time.time() and p[0] < end] for i, c in lives.items() if c['epg_channel_id']}})
        if act == 'get_short_epg':
            i = int(q['ch_id']); return say([told(i, k, *p) for k, p in enumerate(f.programmes(lives[i]['epg_channel_id'])) if p[1] > time.time()][:int(q['size'])])
    if of == 'epg' and act == 'get_simple_data_table':
        i = int(q['ch_id']); return page([told(i, k, *p) for k, p in enumerate(f.programmes(lives[i]['epg_channel_id'])) if day(p[0]) == q['date']])
    if of == 'vod' and act == 'get_categories': return say([{'id': '*', 'title': 'All'}] + [{'id': c['category_id'], 'title': c['category_name']} for c in f.vcats()])
    if of == 'series' and act == 'get_categories': return say([{'id': '*', 'title': 'All'}, {'id': '200', 'title': 'EN | DRAMA'}, {'id': '201', 'title': 'EN | SPORT'}, {'id': '202', 'title': 'FR | SERIES'}])
    if of == 'vod' and act == 'get_ordered_list':
        l = [dict(id=str(m['stream_id']), name=m['name'], cmd=json.dumps({'type': 'movie', 'stream_id': m['stream_id']}), screenshot_uri=m['stream_icon'], description=x[3], actors=x[4], director='', year=f'{x[1]}-01-01', rating_imdb=m['rating'],
            category_id=m['category_id'], genres_str=x[2].title(), added='2026-11-02 10:00:00', censored=int(m['is_adult']), series=[]) for m in f.movies(False) for x in [f.FILMS[m['stream_id'] % 100 % len(f.FILMS)]]]
        # A show that the portal keeps among its films.
        l.insert(3, dict(id='7000', name='EN - The Tidemark (2020)', cmd='/media/7000.mpg', screenshot_uri='http://HOST/poster/70.jpg', description='A harbour town, one tide at a time.', actors='Lena Holt', year='2020', category_id='22', genres_str='Drama', added='2026-11-02 10:00:00', series=[1, 2, 3]))
        return page([x for x in l if q.get('category') in ('*', x['category_id'])])
    if of == 'series' and act == 'get_ordered_list':
        if (q.get('movie_id') or '0') != '0':
            i = int(q['movie_id']); e = f.series_info(i)['episodes']
            return page([dict(id=f'{i}:{s}', name=f'Season {s}', cmd=json.dumps({'type': 'series', 'series_id': i, 'season': int(s)}), series=[x['episode_num'] for x in e[s]], screenshot_uri=f'http://HOST/poster/{i}.jpg') for s in sorted(e, reverse=True)])
        return page([dict(id=str(s['series_id']), name=s['name'], cmd='', screenshot_uri=s['cover'], description=s['plot'], actors=s['cast'], year=s['releaseDate'], rating_imdb=s['rating'], category_id=s['category_id'], genres_str=s['genre'], added='2026-11-02 10:00:00', series=[]) for s in f.series() if q.get('category') in ('*', s['category_id'])])
    if act == 'create_link':
        c = q.get('cmd', ''); to = lambda u: say({'id': '1', 'cmd': 'ffmpeg ' + u, 'error': ''})
        if of == 'itv' and 'localhost/ch/' in c: return to(f'http://HOST/live/portal/x/{c.split("/ch/")[1].rstrip("_")}.ts')
        if of == 'tv_archive': i = int(c.split('/media/')[1].split('.')[0]); return to(f'http://HOST/timeshift/portal/x/30/{i % 100000}/{i // 100000}.ts')
        if of == 'vod' and c == '/media/7000.mpg': return to(f'http://HOST/movie/portal/x/{7000 + int(q["series"])}.mp4')
        if of == 'vod' and c.startswith('{'):
            j = json.loads(c); return to(f'http://HOST/movie/portal/x/{j["stream_id"]}.mkv' if j['type'] == 'movie' else f'http://HOST/series/portal/x/{j["series_id"] * 1000 + j["season"] * 100 + int(q["series"])}.mp4')
        return say({'cmd': '', 'error': 'nothing_to_play'})
    return say([])

def test(h, q):
    if 'forget' in q: KEYS.clear(); state['in'].clear()
    if 'lose' in q: state['lose'] = int(q['lose'])
    return h.reply({'asked': state['asked']})
