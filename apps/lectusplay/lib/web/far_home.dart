part of 'far.dart';

class _Kept {
  int t = 0;
  String? v;
  String place = '', sign = '';
  bool fresh = false;
}

/// LectusPlay Home for the app in a browser: the records it may see are in memory only, and come over the line (docs/home.md has what they mean, apps/core/src/home.rs is the same for a device).
class FarLink implements HomeLink {
  FarLink(this._api);
  final FarApi _api;
  final _own = <String, _Kept>{};
  int _since = 0, _ahead = 0, _same = 0;

  /// The squares of QR codes that Home drew, by what they say.
  final squares = <String, List<bool>>{};

  @override
  void dispose() {}
  @override
  bool get isDisposed => false;

  static NoHome no(String code) => switch (code) {
    'away' => const NoHome(code: 'away', words: _away),
    'gone' => const NoHome(code: 'gone', words: 'This device was removed from LectusPlay Home.'),
    'code' => const NoHome(code: 'code', words: 'This code is wrong or too old.'),
    'new' => const NoHome(code: 'new', words: 'No device has joined yet.'),
    'refused' || 'old' => const NoHome(code: 'refused', words: 'Nobody let this device in.'),
    'login' => const NoHome(code: 'login', words: 'The name or the password is not right.'),
    'name' => const NoHome(code: 'name', words: 'Somebody else signs in with this name.'),
    'short' => const NoHome(code: 'short', words: 'At least 6 characters.'),
    'own' => const NoHome(code: 'own', words: 'Only the admin may change this login.'),
    'disk' => const NoHome(code: 'failed', words: 'The disk of LectusPlay Home is full or cannot be written.'),
    'asks' => const NoHome(code: 'failed', words: 'Too many devices ask at the moment. Try again later, or type a code.'),
    _ => const NoHome(code: 'failed', words: 'LectusPlay Home could not do that.'),
  };
  static NoHome _many(int s) => NoHome(code: 'many', words: 'Too many tries. Wait ${s < 60 ? '$s seconds' : '${(s / 60).ceil()} minutes'}.');

  /// As `ask` in apps/core/src/home.rs reads the answers.
  static Future<Map<String, dynamic>> _say(String method, String path, {String token = '', Object? body}) async {
    final (code, j) = await _call(method, path, token: token, body: body);
    final m = j is Map<String, dynamic> ? j : const <String, dynamic>{}, why = m['why'];
    if (code == 200) return m;
    if (code == 429 && m['wait'] is int) throw _many((m['wait'] as int).clamp(1, 3600));
    throw no(switch (code) { 401 => 'gone', 403 || 409 when const {'code', 'login', 'own', 'name'}.contains(why) => '$why', 404 when why == 'old' => 'refused', 409 => 'new', 429 => 'asks', >= 500 when why == 'disk' => 'disk', _ => 'failed' });
  }

  // ---- signing in. The token is given back at once for a cookie that no page can read; then the app begins anew as this person.

  static final _never = Completer<Never>().future;
  Future<Never> _in(String token, {bool fresh = false}) async {
    final (code, _) = await _call('POST', '/web/in', token: token);
    if (code != 200) throw no('failed');
    TextInput.finishAutofillContext(); // the browser may keep the password now
    Kept.clear();
    Kept.seen('entered');
    if (fresh) Kept.choose('start', 'add');
    await Future<void>.delayed(const Duration(milliseconds: 100));
    web.window.location.reload();
    return _never;
  }

  static Map<String, String> _device(String name, String kind) => {'id': Kept.device(), 'name': name, 'kind': kind};
  static List<int> _unhex(String s) => [for (var i = 0; i + 1 < s.length; i += 2) int.parse(s.substring(i, i + 2), radix: 16)];
  static String _hex(List<int> l) => [for (final b in l) b.toRadixString(16).padLeft(2, '0')].join();

  /// The key of a password (docs/home.md): it never leaves the browser.
  static Future<List<int>> _key(String password, String salt, int rounds) async {
    await Future<void>.delayed(const Duration(milliseconds: 40)); // the page says first that it works on it
    final long = hashPin(password.toJS.normalize('NFC').toDart, salt: salt, rounds: rounds)['hash']!;
    return Hmac(sha256, _unhex(long)).convert(utf8.encode('Client Key')).bytes;
  }

  static Future<LoginKept> made(String name, String password) async {
    if (name.trim().isEmpty) throw no('name');
    if (password.runes.length < 6) throw no('short');
    final r = Random.secure(), salt = _hex([for (var i = 0; i < 16; i++) r.nextInt(256)]);
    return LoginKept(name: name.trim(), salt: salt, rounds: 100000, stored: _hex(sha256.convert(await _key(password, salt, 100000)).bytes));
  }
  static Map<String, Object> _login(LoginKept l) => {'name': l.name, 'salt': l.salt, 'rounds': l.rounds, 'stored': l.stored};

  @override
  Future<String> login({required String address, required String name, required String password, required String device, required String kind}) async {
    final q = await _say('POST', '/v1/login', body: {'name': name.trim()}), nonce = '${q['nonce']}', salt = '${q['salt']}', rounds = q['rounds'] as int? ?? 0;
    // Fewer rounds would only help somebody who wants to guess the password.
    if (nonce.length != 32 || salt.length < 32 || rounds < 100000 || rounds > 10000000) throw no('failed');
    final d = _device(device, kind), key = await _key(password, salt, rounds), stored = sha256.convert(key).bytes, m = Hmac(sha256, stored).convert([...utf8.encode(nonce), ...utf8.encode(d['id']!)]).bytes;
    final j = await _say('POST', '/v1/login/$nonce', body: {'proof': _hex([for (final (i, b) in key.indexed) b ^ m[i]]), 'device': d});
    await _in('${j['token']}');
  }

  @override
  Future<String> setUp({required String address, required LoginKept login, required String who, required String face, required String color, required String device, required String kind}) async {
    final j = await _say('POST', '/v1/setup', body: {..._login(login), 'who': who, 'face': face, 'color': color, 'device': _device(device, kind)});
    return _in('${j['token']}', fresh: true);
  }

  @override
  Future<void> join({required String address, required String code, required String key, required String name, required String kind}) async {
    final j = await _say('POST', '/v1/join', body: {'code': code, 'key': key, 'device': _device(name, kind)});
    await _in('${j['token']}');
  }

  bool _asks = false;
  @override
  Future<AskedOut> askIn({required String address, required String name, required String kind}) async {
    final j = await _say('POST', '/v1/ask', body: {'device': _device(name, kind)}), link = 'http://${j['at']}/a#${j['ask']}';
    await _draw(link);
    return AskedOut(address: address, ask: '${j['ask']}', secret: '${j['secret']}', digits: '${j['match']}', link: link);
  }
  Future<void> _draw(String link) async { try { final (code, s) = await _call('POST', '/web/qr', body: link); if (code == 200 && s is String) squares[link] = _of(s); } on NoHome { /* the words are enough */ } }
  static List<bool> _of(String s) => [for (final c in s.codeUnits) c == 0x31];

  @override
  Future<void> letIn({required AskedOut asked}) async {
    _asks = true;
    final end = DateTime.now().add(const Duration(seconds: 310));
    while (_asks && DateTime.now().isBefore(end)) {
      try {
        final j = await _say('GET', '/v1/ask/${asked.ask}?secret=${asked.secret}');
        if (j['state'] == 'yes') await _in('${j['token']}');
        if (j['state'] != 'wait') break;
      } on NoHome catch (e) { if (e.code != 'away') rethrow; await Future<void>.delayed(const Duration(seconds: 1)); }
    }
    throw no('refused');
  }
  @override
  void stopAsking() => _asks = false;

  /// Signs out: the browser is no longer among the devices.
  @override
  Future<void> leave() async { await _call('POST', '/web/out'); _api.gone(); await _never; }

  // ---- what the pages ask

  Future<List<dynamic>> _list(String what, [List<Object?> args = const []]) async => await _api.ask(what, args) as List<dynamic>;
  static GuestOut guest(Map<dynamic, dynamic> m) => GuestOut(ask: '${m['ask']}', name: '${m['name']}', kind: '${m['kind']}', digits: '${m['match']}');
  @override
  Future<HomeCodeOut> code() async { final l = await _list('home_code'); squares[l[1] as String] = _of(l[2] as String); return HomeCodeOut(digits: l[0] as String, link: l[1] as String); }
  @override
  Future<List<HomeDeviceOut>> devices() async => [
    for (final d in await _list('home_devices')) if (d case [final String id, final String name, final String kind, final num seen, final bool here]) HomeDeviceOut(id: id, name: name, kind: kind, seen: _n(seen.toInt() - _ahead), this_: here)];
  @override
  Future<void> letGo({required String id}) => _api.ask('home_let_go', [id]);
  @override
  Future<GuestOut> asked({required String ask}) async => guest(await _api.ask('home_asked', [ask]) as Map);
  @override
  Future<void> answer({required String ask, required bool ok}) => _api.ask('home_answer', [ask, ok]);
  @override
  Future<List<LoginOut>> logins() async => [for (final l in await _list('home_logins')) LoginOut(who: (l as List)[0] as String, name: l[1] as String)];
  @override
  Future<void> setLogin({required String who, required String name, required String password}) async => putLogin(who: who, login: await made(name, password));
  @override
  Future<void> putLogin({required String who, required LoginKept login}) => _api.ask('home_set_login', [who, jsonEncode(_login(login))]);
  @override
  Future<void> removeLogin({required String who}) => _api.ask('home_remove_login', [who]);

  /// The same calls as a device makes, over the line. What Home refuses comes as its short word, or as a sentence.
  @override
  Future<PlainOut> plain({required String method, required String path, required String body}) async {
    if (path == '/v1/hello') { final (code, j) = await _call(method, path); return PlainOut(code: code, body: jsonEncode(j)); }
    final sent = body.isEmpty ? null : jsonDecode(body), who = path.startsWith('/v1/admins/') ? path.substring(11) : '';
    try {
      final x = path == '/v1/admins' ? await _api.ask('home_admins', const []) : who.isNotEmpty ? await _api.ask('home_set_admin', [who, (sent as Map)['admin'] == true]) : await _api.ask('home_ask', [method, path, sent]);
      // The page draws no QR codes itself.
      if (method == 'POST' && path == '/v1/guests' && x is Map) await _draw('${x['link']}');
      return PlainOut(code: 200, body: jsonEncode(x));
    } on NoHome catch (e) { return PlainOut(code: 400, body: jsonEncode(e.words.isEmpty ? {'why': e.code} : {'why': 'failed', 'words': e.words})); }
  }
  @override
  Future<String> base() async => web.window.location.origin;

  // Its home is the one it came from, and all of it is there.
  @override
  Future<void> also({required String address}) async {}
  @override
  Stream<Looking> find({required List<String> own, required int port}) => const Stream.empty();
  @override
  void stopFinding() {}
  @override
  Future<void> takesPart({required String what, required bool on_}) async {}

  @override
  HomeState state() => HomeState(joined: _api.me.inside, removed: false, name: _api.me.name, address: web.window.location.host, device: _api.me.device, same: _n(_same), waiting: _own.values.where((o) => o.fresh).length, off: const ['set']);

  // ---- what Home says by itself

  final _live = StreamController<LiveOut>.broadcast();
  List<GuestOut> _guests = const [];
  bool _isAway = false;
  void heard({bool news = false, int shelf = 0, bool? away, List<GuestOut>? asks, List<CameOut> came = const []}) {
    _isAway = away ?? _isAway; _guests = asks ?? _guests;
    if (_live.hasListener) _live.add(LiveOut(news: news, asks: _guests, came: came, shelf: _n(shelf), taped: _n(0), away: _isAway, gone: false));
  }
  @override
  Stream<LiveOut> live() => _live.stream;
  @override
  void quiet() {}

  // ---- the records

  static PlatformInt64 _n(int n) => PlatformInt64Util.from(n);
  static int _now() => DateTime.now().millisecondsSinceEpoch;
  static bool _is(String? a, String? b) => a == b || a != null && b != null && jsonEncode(sorted(jsonDecode(a))) == jsonEncode(sorted(jsonDecode(b)));
  RecordOut _out(String key, _Kept o) => RecordOut(key: key, time: _n(o.t - _ahead), value: o.v, place: o.place, sign: o.sign);

  /// The service with this number: its name on every device, and its record.
  (String, Map<String, dynamic>)? serviceOf(int n) {
    for (final MapEntry(:key, value: o) in _own.entries) {
      if (!key.startsWith('service|') || o.v == null) continue;
      final v = jsonDecode(o.v!) as Map<String, dynamic>;
      if (v['n'] == n) return (key.substring(8), v);
    }
    return null;
  }

  @override
  Future<List<RecordOut>> records() async => [for (final e in _own.entries) _out(e.key, e.value)];

  @override
  Future<List<RecordOut>> put({required List<ChangeIn> all}) async {
    final out = <RecordOut>[], now = _now();
    for (final c in all) {
      final time = c.time.toInt(), o = _own[c.key] ??= _Kept(), had = o.t > 0;
      var t = (time > 0 ? time : now) + _ahead;
      o..place = c.place..sign = c.sign;
      if (c.before && had && o.t >= t) {
        // What Home has is newer.
      } else if (!(had && _is(o.v, c.value) && !o.fresh && !c.before && t <= o.t)) {
        if (had && !c.before) t = max(t, o.t + 1);
        // The number of a service is Home's to say; until it does it stays known here.
        o..t = t..v = c.value..fresh = true;
      }
      out.add(_out(c.key, o));
    }
    _keepWaiting();
    return out;
  }

  bool _hadWaiting = false;

  /// What was watched or liked and is not with Home yet, for when the page is closed at that moment. Nothing with a login in it.
  void _keepWaiting() {
    final l = {for (final MapEntry(:key, value: o) in _own.entries) if (o.fresh && const {'seen', 'list', 'last', 'used', 'bell'}.contains(key.split('|').first)) key: [o.t, o.v]};
    if (l.isEmpty && !_hadWaiting) return;
    _hadWaiting = l.isNotEmpty;
    Kept.keepWaiting(_api.me.device, l);
  }

  @override
  Future<void> placed({required List<PlacedIn> all}) async { for (final p in all) { _own[p.key]?..place = p.place..sign = p.sign; } }

  @override
  Future<List<RecordOut>> sync_() async {
    final changed = <String>{};
    if (_since == 0) {
      for (final MapEntry(:key, :value) in Kept.waiting(_api.me.device).entries) {
        _hadWaiting = true;
        final [num t, String? v] = value as List;
        if (!_own.containsKey(key)) { _own[key] = _Kept()..t = t.toInt()..v = v..fresh = true; changed.add(key); }
      }
    }
    while (true) {
      final sent = <String, int>{}, set = <Object>[];
      var long = 0;
      for (final MapEntry(:key, value: o) in _own.entries) {
        if (!o.fresh || sent.length >= 500 || long > 1 << 20) continue;
        sent[key] = o.t; set.add([key, o.t, o.v]); long += o.v?.length ?? 0;
      }
      final began = _now(), l = await _list('home_sync', [_since, set]), now = (l[1] as num).toInt();
      _ahead = now - (began + _now()) ~/ 2;
      for (final MapEntry(:key, value: t) in sent.entries) { final o = _own[key]!; if (o.t == t) o.fresh = false; }
      for (final x in l[2] as List) {
        final [String key, num time, String? v] = x as List;
        final o = _own[key] ??= _Kept(), mine = sent[key] != null && !o.fresh, t = time.toInt();
        if (!mine && o.t > 0 && o.t >= t) continue;
        if (!mine || !_is(o.v, v)) changed.add(key);
        o..t = t..v = v..fresh = false;
      }
      _since = (l[0] as num).toInt();
      if (!_own.values.any((o) => o.fresh)) break;
    }
    _same = _now();
    _keepWaiting();
    return [for (final k in changed) _out(k, _own[k]!)];
  }
}

extension on JSString { external JSString normalize(String form); }
