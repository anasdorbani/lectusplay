part of 'real.dart';

/// The viewer's own lists at Trakt, MDBList and Simkl, and telling those places what is watched and how it was.
mixin _Own on Library, People, _Setup implements OwnLists {
  static const _signs = {'trakt': 'trakt.token', 'mdblist': 'mdblist.key', 'simkl': 'simkl.token'};
  @override
  bool signedIn(String from) => choice(_signs[from] ?? '', '').isNotEmpty;

  /// Each renewal uses up the pass for the next one, so they never run side by side.
  final _renewals = <String, Future<void>>{};
  Future<void> _renew(String from) => _renewals[from] ??= () async {
    try {
      if ((int.tryParse(choice('$from.until', '')) ?? 0) > now.add(const Duration(days: 1)).millisecondsSinceEpoch) return;
      final o = _outside!, id = choice('$from.id', ''), refresh = choice('$from.refresh', '');
      _keepPass(from, from == 'trakt' ? await o.traktRenew(id: id, secret: choice('trakt.secret', ''), refresh: refresh) : await o.simklRenew(id: id, refresh: refresh));
    } catch (_) { /* the old one may still do */ } finally { unawaited(Future(() => _renewals.remove(from))); }
  }();
  void _keepPass(String from, out.PassOut p) {
    _keys..['$from.token'] = p.token..['$from.refresh'] = p.refresh..['$from.until'] = '${now.add(Duration(seconds: p.lasts)).millisecondsSinceEpoch}';
    keep(); notifyListeners();
  }

  Future<out.LoginIn?> _login(String from) async {
    if (_outside == null || !signedIn(from)) return null;
    if (from != 'mdblist') await _renew(from);
    return out.LoginIn(from: from, id: choice('$from.id', ''), token: choice(_signs[from]!, ''));
  }
  Future<List<out.LoginIn>> _logins() async => [for (final f in _signs.keys) ?await _login(f)];

  // ---- rows of Home

  @override
  List<OwnList> get onHome => [for (final j in own('rows') as List) ?OwnList.of(j)];
  @override
  void putOnHome(List<OwnList> all) { (own('rows') as List)..clear()..addAll([for (final l in all) l.toJson()]); keep(); notifyListeners(); unawaited(_bringLists(true)); }

  /// By person and list: another one never sees them for a moment.
  final _lists = <String, List<Item>>{};
  @override
  Map<String, List<Item>> get ownRows => {for (final l in onHome) if (_lists['${me.id} ${l.key}'] case final x? when x.isNotEmpty) l.key: [for (final i in x) if (_me._on(i.id)) i]};

  Future<void> _bringLists(bool ask) async {
    final o = _outside, who = me.id, all = onHome;
    if (o == null || all.isEmpty) return;
    final core = await _me._ready, logins = ask ? await _logins() : const <out.LoginIn>[];
    for (final l in all) {
      try {
        final s = await o.ownRow(core: core, who: who, logins: logins, list: out.OwnListOut(from: l.from, id: l.id, name: l.name, count: 0), fetch: ask && _asks);
        _lists['$who ${l.key}'] = [for (final t in s.titles) _me._item(t)];
        if (who == me.id) notifyListeners();
      } catch (_) { /* the row stays as it was */ }
    }
  }
  @override
  Future<List<OwnList>> listsAt(String from) async {
    final l = await _login(from);
    return l == null ? const [] : [for (final x in await _outside!.ownLists(login: l)) OwnList(x.from, x.id, x.name, count: x.count)];
  }
  @override
  Future<OwnList> listBehind(String link) async {
    final x = await _outside!.ownLink(logins: await _logins(), link: link);
    return OwnList(x.from, x.id, x.name, count: x.count);
  }

  // ---- seen there

  @override
  Future<int> bringSeen(String from, {void Function(int done, int all)? tell}) async {
    final l = await _login(from);
    if (l == null) return 0;
    final all = await _outside!.ownSeen(core: await _me._ready, login: l), who = me.id;
    var n = 0;
    for (final (i, s) in all.indexed) {
      tell?.call(i, all.length);
      if (who != me.id) break;
      final item = _me._item(s.title);
      if (item.kind == Kind.movie) { if (!_me.watchedAll(item.id)) { _me.mark(item, true); _then(item, s.when); n++; } continue; }
      // One show after the other: each asks the service for its episodes.
      final had = (_me._history[item.id] as Map?)?['parts'] as Map? ?? const {}, want = {for (final (a, b) in s.episodes) if (had['${a}x$b'] != 1) '${a}x$b'};
      if (want.isEmpty) continue;
      final found = <Episode>[];
      try { for (final a in {for (final (a, _) in s.episodes) a}) { found.addAll([for (final e in await _me.episodes(item, a)) if (want.contains('${e.season}x${e.number}')) e]); } } catch (_) { continue; }
      if (found.isNotEmpty && who == me.id) { _me.mark(item, true, episodes: found); _then(item, s.when); n++; }
    }
    return n;
  }

  /// It was seen then, not now: what they watch here stays in front.
  void _then(Item item, String at) {
    if ((DateTime.tryParse(at), _me._history[item.id]) case (final t?, final Map m)) { m['when'] = t.millisecondsSinceEpoch; keep(); }
  }

  // ---- what they thought of it

  Map<String, dynamic> get _rated => own('rated') as Map<String, dynamic>;
  @override
  int rated(Item item) => _rated[item.id] as int? ?? 0;
  @override
  void rate(Item item, int mark) {
    mark == 0 ? _rated.remove(item.id) : _rated[item.id] = mark;
    keep(); notifyListeners();
    if (!me.kids) unawaited(_logins().then((l) => Future.wait([for (final x in l) _outside!.ownRate(login: x, kindOf: _Setup._kind(item), name: item.name, year: item.year ?? 0, mark: mark)])).catchError((_) => const <bool>[]));
  }

  // ---- what plays

  String _at4 = '';
  bool _ended = false;

  /// Tells those places what plays: once when it begins, and once when it was seen to the end.
  void _tellPlaces(Playing s, double part) {
    final i = s.item, e = s.episode;
    if (i == null || _outside == null || me.kids || !_signs.keys.any(signedIn)) return;
    final key = '${i.id} ${e?.id}', done = part > .92;
    if (key == _at4 && (_ended || !done)) return;
    if (key != _at4 && done) return; // it was over before
    _at4 = key; _ended = done;
    unawaited(_logins().then((l) => Future.wait([
      for (final x in l) _outside!.ownWatch(login: x, what: done ? 'stop' : 'start', name: i.name, year: i.year ?? 0, season: e?.season ?? 0, number: e?.number ?? 0, percent: part * 100),
    ])).catchError((_) => const <bool>[]));
  }

  // ---- signing in to Simkl

  @override
  Future<TraktSign> simklSign() async => _Setup._sign(await _outside!.simklCode(id: choice('simkl.id', '')));
  @override
  Future<bool> simklTry(TraktSign sign) async {
    final p = await _outside!.simklTry(id: choice('simkl.id', ''), device: sign.device);
    if (p != null) _keepPass('simkl', p);
    return p != null;
  }
  @override
  void simklLeave() => _leave('simkl');
  void _leave(String from) { for (final k in const ['token', 'refresh', 'until']) { _keys.remove('$from.$k'); } keep(); notifyListeners(); }
}
