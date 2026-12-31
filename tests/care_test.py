"""Looking after LectusPlay Home: copies there and back, killed while it puts one back, several admins, many people. The real program, no internet.

    python3 tests/care_test.py apps/home/target/debug/lectusplay-home [the program of an older version]

With an older one its data is taken over, copied and put back, too. All names are invented."""
import hashlib, json, os, pathlib, shutil, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import library_api_test


class Home(library_api_test.Home):
    """One that is ended whatever happens."""
    all = []
    def __init__(self, *a, **k): self.all.append(self); super().__init__(*a, **k)

NOWHERE = 'http://127.0.0.1:9'


def join(h, n=0, name='TV', kind='tv', code=''):
    return h.json('/v1/join', body=dict(code=code, device=dict(id=f'{0xa000000000000000 + n:016x}', name=name, kind=kind)))['token']
def call(h, method, path, token, body=None):
    code, b, _ = h.ask(path, token, {} if body is None and method != 'GET' else body, method=method)
    return code, json.loads(b)
def records(h, token): return {r['k']: r['v'] for r in h.json('/v1/sync', token, dict(since=0, set=[]))['set'] if r['v'] is not None}
def person(name, admin=False): return dict(name=name, admin=admin, kids=False)
def copies(h, t): return call(h, 'GET', '/v1/care/copies', t)[1]
def put_back(h, t, id):
    before = copies(h, t)['put_back']
    assert call(h, 'POST', f'/v1/care/copies/{id}/back', t) == (200, dict(again=True))
    for _ in range(200):
        try: now = copies(h, t)['put_back']
        except OSError: now = before
        if now != before: break
        time.sleep(.05)
    assert now['ok'] and now != before, now


def there_and_back(program, at):
    h = Home(program, at, NOWHERE, films=[])
    t = join(h)
    h.put(t, {'person|0': person('Ada', True), 'list|0|x:1:lamp|': dict(on=True), 'service|01': dict(user='someone', password='invented')})
    id = call(h, 'POST', '/v1/care/copies', t)[1]['copies'][0]['id']
    h.put(t, {'list|0|x:1:lamp|': None, 'person|1': person('Bo')})
    put_back(h, t, id)
    r = records(h, t)
    assert 'list|0|x:1:lamp|' in r and 'person|1' not in r, r
    # Fetched with a password, by a browser that only knows the address; then on to an empty Home.
    c = copies(h, t)['copies']
    assert [x['why'] for x in c] == ['back', 'hand'], c
    code, a = call(h, 'POST', f'/v1/care/copies/{id}/file', t, dict(password='a long night'))
    code, file, head = h.ask(a['at'])
    assert code == 200 and len(file) == a['bytes'] and 'attachment' in head['Content-Disposition'] and b'invented' not in file
    h.stop()
    new = at.parent / 'new'; new.mkdir()
    n = Home(program, new, NOWHERE, films=[])
    u = join(n, 7, 'Mac', 'computer')
    way = call(n, 'POST', '/v1/care/bring', u, dict(bytes=len(file)))[1]['at']
    import urllib.request
    urllib.request.urlopen(urllib.request.Request(f'{n.url}{way}?from=0', file, method='PUT')).read()
    assert call(n, 'POST', way, u, dict(password='a long day'))[1]['why'] == 'password'
    code, b = call(n, 'POST', way, u, dict(password='a long night'))
    assert (code, b['why']) == (200, 'brought'), b
    put_back(n, u, b['id'])
    assert records(n, t) == records(n, u) and records(n, t)['service|01']['password'] == 'invented'
    n.stop()


def killed(program, at):
    """Ended hard at all kinds of moments while a copy is put back: it is the old state or the new one, never a bit of both."""
    h = Home(program, at, NOWHERE, films=[])
    t = join(h)
    many = {f'list|0|x:1:lamp {i}|': dict(on=True) for i in range(800)}
    seen = set()
    for i in range(24):
        h.put(t, {'person|0': person('Ada', True), 'person|1': None, **many})
        id = call(h, 'POST', '/v1/care/copies', t)[1]['copies'][0]['id']
        h.put(t, {**{k: None for k in many}, 'person|1': person('Bo')})
        assert len(records(h, t)) == 2
        with ThreadPoolExecutor(1) as pool:
            f = pool.submit(lambda: h.ask(f'/v1/care/copies/{id}/back', t, {}, method='POST')[0])
            time.sleep(.03 * i)
            h.stop()
            try: f.result()
            except OSError: pass
        h.start()
        r = records(h, t)
        new = 'person|1' not in r
        assert len(r) == (801 if new else 2), len(r)
        seen.add(new)
        assert any(c['id'] == id for c in copies(h, t)['copies'])
        left = [f.name for f in (at / 'data/care').iterdir()]
        assert not [n for n in left if n.startswith('back') or n.endswith('part')], left
    assert seen == {True, False}, seen
    h.stop()


def people(program, at):
    h = Home(program, at, NOWHERE, films=[])
    t = join(h)
    h.put(t, {'person|0': person('Ada', True), **{f'person|{i}': person(f'P{i}') for i in range(1, 60)}})
    assert len([k for k in records(h, t) if k.startswith('person|')]) == 60
    assert h.json('/v1/admins', t) == ['0']
    assert call(h, 'PUT', '/v1/admins/0', t, dict(admin=False)) == (409, dict(why='last'))
    for w in ('4', '9'): assert call(h, 'PUT', f'/v1/admins/{w}', t, dict(admin=True))[0] == 200
    # An app of 0.3.0 sees one admin as ever, and what it says about others is not believed.
    r = records(h, t)
    assert [k for k, v in r.items() if k.startswith('person|') and v['admin']] == ['person|0'] and r['rule|4'] == dict(admin=True)
    h.put(t, {'rule|5': dict(admin=True), 'rule|4': None})
    assert h.json('/v1/admins', t) == ['0', '4', '9']
    h.put(t, {'person|0': None})
    assert h.json('/v1/admins', t) == ['4', '9'] and records(h, t)['person|4']['admin']
    h.again()
    assert h.json('/v1/admins', t) == ['4', '9']
    # In a browser: somebody who is no admin may not, an admin may, and sees what an admin sees.
    from library_change_test import Line, login, signed_in
    for w, name in (('4', 'Mia'), ('7', 'Kim')): call(h, 'PUT', f'/v1/logins/{w}', t, login(name, 'secret-1'))
    mia, kim = (Line(h, signed_in(h, n, 'secret-1', f'{i}' * 16)) for i, n in ((1, 'Mia'), (2, 'Kim')))
    assert kim.ask('home_set_admin', '7', True)[0] is False and not kim.ask('home_ask', 'GET', '/v1/care/copies', None)[0]
    a = mia.ask('home_set_admin', '7', True); assert a[0], a
    a = mia.ask('home_admins'); assert a == (True, ['4', '7', '9']), a
    # Kim's line ends, and the next one is that of an admin; and the same the other way round.
    def next_line(old):
        try:
            while True: old.get(1)
        except (OSError, EOFError, AssertionError): return Line(h, signed_in(h, 'Kim', 'secret-1', '3' * 16))
    kim = next_line(kim)
    assert kim.ask('home_ask', 'GET', '/v1/care/copies', None)[0]
    assert mia.ask('home_set_admin', '7', False)[0]
    assert next_line(kim).ask('home_ask', 'GET', '/v1/care/copies', None) == (False, 'own')
    h.stop()


def older(program, old, at):
    h = Home(old, at, NOWHERE, films=[])
    t = join(h)
    h.put(t, {'person|0': person('Ada', True), 'list|0|x:1:lamp|': dict(on=True)})
    was = records(h, t)
    h.stop()
    h.program = program; h.start()
    c = copies(h, t)['copies']
    assert [(x['why'], x['version']) for x in c] == [('update', '')] and was.items() <= records(h, t).items()
    h.put(t, {'list|0|x:1:lamp|': None})
    put_back(h, t, c[0]['id'])
    assert was.items() <= records(h, t).items()
    # And the older one still reads what is there afterwards.
    h.stop(); h.program = old; h.start()
    assert was.items() <= records(h, t).items()
    h.stop()


if __name__ == '__main__':
    program = str(pathlib.Path(sys.argv[1]).resolve())
    top = pathlib.Path(tempfile.mkdtemp(prefix='lp-care-'))
    try:
        todo = [('there_and_back', there_and_back), ('killed', killed), ('people', people)]
        if len(sys.argv) > 2: todo.append(('older', lambda p, at: older(p, str(pathlib.Path(sys.argv[2]).resolve()), at)))
        for name, f in todo:
            at = top / name / 'home'; at.mkdir(parents=True)
            f(program, at)
            print('ok', name, flush=True)
    finally:
        for h in Home.all: h.stop()
        shutil.rmtree(top, ignore_errors=True)
