part of 'real.dart';

/// What Settings needs, and what is known from outside. Everything slow happens after an update or while nobody waits; the screens read what is in memory.
mixin _Setup on Library, People implements Setup {
  Real get _me => this as Real;

  // ---- the core learns what this person wants to see

  Set<String>? _hidden;
  @override
  Set<String> get leftOut => _hidden ??= ((kept['hidden'] as List?) ?? const []).cast<String>().toSet();
  bool _is(String key, bool standard) => choice(key, '$standard') == 'true';
  Wants _wants() => Wants(merge: _is('merge', true), bestFirst: _is('best', true), adult: adult, hidden: leftOut.toList(), guideDays: int.tryParse(choice('guideback', '3')) ?? 3, languages: [choice('language', 'Any'), for (final l in PlatformDispatcher.instance.locales) l.toLanguageTag()],
    guides: [for (final s in _me._services) if (s['guide'] case final String g when g.isNotEmpty) GuideIn(service: s['id'] as int, link: g)]);

  /// The lists are put together anew with these.
  static const _shaping = {'merge', 'best', 'adult', 'language'};

  /// Titles of anybody's lists that are for adults. They are not named while those are closed.
  Set<String> _adult = const {};
  bool _fit(String id) => !_adult.contains(id) || adult;
  Future<void> _lookAdult() async {
    final keys = {for (final n in const ['saved', 'history']) for (final m in everybodys(n)) ...m.keys};
    _adult = {...await _me._core.adultAmong(keys: keys.toList())};
  }

  /// Something new in a list or in the history: the row "For you" follows, and an adult title is remembered as one.
  void _newTitle(String id) {
    if (adult) unawaited(_me._core.adultAmong(keys: [id]).then((l) { if (l.isNotEmpty) _adult = {..._adult, ...l}; }).catchError((_) {}));
    if (_outside == null) return;
    _later?.cancel();
    _later = Timer(const Duration(seconds: 5), () => unawaited(_forMe().catchError((_) {})));
  }

  Timer? _later;

  // ---- services

  Map<String, dynamic>? _row(int service) => _me._services.where((s) => s['id'] == service).firstOrNull;
  @override
  Future<List<Sort>> sorts(int service) async => [
    for (final c in await (await _me._ready).categories(service: service)) Sort(c.key, c.kind, c.name, language: c.language, groups: c.groups, count: c.count, adult: c.adult),
  ];
  @override
  void leaveOut(Map<String, bool> out) {
    final l = {...leftOut};
    out.forEach((k, v) => v ? l.add(k) : l.remove(k));
    kept['hidden'] = l.toList();
    _hidden = null;
    keep(); changed(); notifyListeners();
  }

  @override
  void rename(int service, String name) {
    final s = _row(service);
    if (s == null || name.trim().isEmpty) return;
    s['name'] = name.trim();
    keep(); changed(); notifyListeners();
  }

  @override
  String guideLink(int service) => _row(service)?['guide'] as String? ?? '';
  @override
  Future<String?> useGuide(int service, String link) async {
    final s = _row(service), to = link.trim();
    if (s == null) return null;
    final old = s['guide'];
    s['guide'] = to;
    keep(); notifyListeners();
    try {
      await _me._set();
      await _me._core.refreshGuide(service: service);
      notifyListeners();
      return null;
    } catch (e) {
      if (to.isNotEmpty) { s['guide'] = old; keep(); await _me._set(); notifyListeners(); }
      return to.isEmpty ? null : e is String ? e : 'No guide could be read from this link.';
    }
  }

  @override
  bool fastest(int service) => _is('fastest:$service', true);
  @override
  void useFastest(int service, bool on) {
    choose('fastest:$service', '$on');
    if (on) unawaited(addresses(service).catchError((_) => const <Address>[]));
  }
  @override
  String addressNow(int service) { final s = _row(service); return s == null ? '' : switch (s['address'] as String? ?? '') { '' => (s['addresses'] as List).firstOrNull as String? ?? '', final a => a }; }
  @override
  void useAddress(int service, String url) {
    final s = _row(service);
    if (s == null) return;
    (kept['choices'] as Map)['fastest:$service'] = 'false';
    s['address'] = url;
    keep(); unawaited(_me._set()); notifyListeners();
  }

  /// Takes another address when it is clearly faster, so that two of a kind do not change all the time.
  void _quickest(int service, List<Address> l) {
    final s = _row(service), works = l.where((a) => a.health == Health.good && a.ms != null).toList()..sort((a, b) => a.ms!.compareTo(b.ms!));
    if (s == null || works.isEmpty || !fastest(service)) return;
    final now = works.where((a) => a.url == addressNow(service)).firstOrNull;
    if (now != null && now.ms! < works.first.ms! * 1.3 + 20) return;
    s['address'] = works.first.url;
    keep(); unawaited(_me._set()); notifyListeners();
  }

  // ---- keys

  Map<String, dynamic> get _keys => (kept['keys'] ??= <String, dynamic>{}) as Map<String, dynamic>;
  void _tellKeys() => _outside?.setKeys(tmdb: choice('tmdb.key', ''), omdb: choice('omdb.key', ''), trakt: choice('trakt.id', ''));
  @override
  Future<String?> useKey(String name, String key) async {
    final to = key.trim();
    if (name == 'tmdb.key' && to.isNotEmpty) { if (await _outside?.checkTmdb(key: to) case final why?) return why; }
    choose(name, to);
    _tellKeys();
    if (const {'tmdb.key', 'omdb.key', 'trakt.id'}.contains(name)) { _told.clear(); _deep.clear(); _marks.clear(); unawaited(_prepare(again: true)); }
    return null;
  }

  // ---- outside: suggestions, marks, Home

  out.Outside? _outside;
  bool get _asks => _outside != null && _is('discover', true);
  Future<void> _openOutside(String dir) async {
    _outside = await out.Outside.open(dir: dir, standIn: _me._standIn);
    _outside!.setRegion(to: ui.PlatformDispatcher.instance.locale.countryCode ?? 'US');
    _tellKeys();
  }

  var _rows = const <String, List<Suggested>>{};
  var _first = const out.FirstOut(latest: [], top: [], soon: [], awards: [], short: []);
  var _tonight = const <Tonight>[];
  var _news = const <String, String>{};
  bool _preparing = false, _once = false;

  /// After an update, and once a day: asks outside, works out all rows, and keeps them. Nobody waits for it.
  Future<void> _prepare({bool again = false}) async {
    final o = _outside;
    if (o == null) return;
    if (_preparing) { _once = _once || again; return; }
    _preparing = true;
    try {
      final core = await _me._ready;
      if (!_me.services.any((s) => s.on && s.channels + s.movies + s.shows > 0)) return;
      await o.make(core: core, outside: _asks);
      await _forMe();
      if (_asks) { await _me._knowAges(true); await o.fetch(core: core); }
      await o.make(core: core, outside: _asks);
      if (again || !o.firstMade(hours: 20)) await o.makeFirst(core: core, outside: _asks);
      await _forMe();
      final shows = {for (final r in _rows['home'] ?? const <Suggested>[]) if (r.title == 'New episodes') for (final i in r.items.take(12)) i.id, for (final i in list) if (i.kind == Kind.show) i.id};
      await o.news(core: core, keys: shows.take(24).toList(), ask: true);
      await _read();
    } catch (_) { /* the rows stay as they were */ } finally {
      _preparing = false;
      if (_once) { _once = false; unawaited(_prepare(again: true)); }
    }
  }

  /// The row of who watches, from what they watched and saved last.
  Future<void> _forMe() async {
    final o = _outside, h = own('history') as Map<String, dynamic>, s = own('saved') as Map<String, dynamic>;
    if (o == null) return;
    final l = h.entries.toList()..sort((a, b) => ((b.value as Map)['when'] as int).compareTo((a.value as Map)['when'] as int));
    await o.makeFor(core: await _me._ready, who: me.id, seen: [for (final e in l.take(30)) e.key, for (final k in s.keys.toList().reversed) if (k.split(':').elementAtOrNull(1) != '0') k], outside: _asks);
    await _read();
  }

  /// From the files into memory.
  Future<void> _read() async {
    final o = _outside;
    if (o == null) return;
    final core = _me._core, who = me.id, l = await o.shelves(core: core, who: who), f = _asks ? await o.first(core: core) : null;
    final shows = {for (final s in l) for (final t in s.titles) if (t.kind == 2) t.key};
    final news = {for (final n in await o.news(core: core, keys: shows.toList(), ask: false)) n.key: _when(n)};
    await _bells();
    await _evening();
    if (who != me.id) return;
    _news = news;
    _rows = {
      for (final (i, n) in const ['home', 'movies', 'shows'].indexed) n: [for (final s in l) if (s.page == i) _suggested(s)],
    };
    _first = f ?? const out.FirstOut(latest: [], top: [], soon: [], awards: [], short: []);
    notifyListeners();
  }

  String _when(out.NewsOut n) {
    final d = n.added.toInt() == 0 ? -1 : DateTime(now.year, now.month, now.day).difference(_midnight(DateTime.fromMillisecondsSinceEpoch(n.added.toInt()))).inDays;
    return switch (d) { 0 => '${n.words}  today', 1 => '${n.words}  yesterday', > 1 && < 7 => '${n.words}  $d days ago', _ => n.words };
  }
  static DateTime _midnight(DateTime t) => DateTime(t.year, t.month, t.day);

  Suggested _suggested(out.ShelfOut s) => Suggested(s.name, [for (final t in s.titles) _me._item(t)], note: s.note, group: s.group, notes: {
    for (final (i, t) in s.titles.indexed) if (_news[t.key] ?? s.notes[i] case final n when n.isNotEmpty) t.key: n,
  });

  @override
  List<Suggested> suggestions(String section) {
    final l = _rows[section] ?? const <Suggested>[], came = section == 'home' ? _came(const Duration(days: 14)) : const <Item>[];
    if (came.isEmpty) return l;
    final had = {for (final i in came) i.id}, at = l.indexWhere((r) => r.title == 'New movies');
    final r = Suggested('New movies', [...came, if (at >= 0) for (final i in l[at].items) if (!had.contains(i.id)) i], notes: at < 0 ? const {} : l[at].notes);
    return at < 0 ? [...l, r] : ([...l]..[at] = r);
  }

  @override
  List<Latest> get latest => [for (final h in _first.latest) if (_me._on(h.title.key)) Latest(_me._with(_me._item(h.title), wide: h.wide, plot: h.plot), h.word, trailer: h.trailer)];
  List<Item> _titles(List<TitleOut> l) => [for (final t in l) if (_me._on(t.key)) _me._item(t)];
  @override
  List<Item> get top => _titles(_first.top);
  @override
  List<Item> get awards => _titles(_first.awards);
  @override
  List<Item> get short => _titles(_first.short);
  @override
  List<Coming> get soon {
    final bells = own('bells') as Map, today = _midnight(now);
    return [
      for (final s in _first.soon) if (DateTime.tryParse(s.date) case final d? when !d.isBefore(today))
        Coming(id: s.id, name: s.name, date: d, genre: s.genre, about: s.about, wide: s.wide, poster: s.poster, trailer: s.trailer, bell: bells.containsKey('${s.id}')),
    ];
  }

  // ---- bells: by TMDB's number {name, date}, and once the film is there its key, since when, and whether that was seen

  @override
  void tellMe(Coming film, bool on) {
    final m = own('bells') as Map<String, dynamic>;
    on ? m['${film.id}'] = <String, dynamic>{'name': film.name, 'date': film.date.toIso8601String().substring(0, 10)} : m.remove('${film.id}');
    keep(); notifyListeners();
  }

  Future<void> _bells() async {
    var any = false;
    for (final m in everybodys('bells')) {
      final wait = [for (final b in m.values) if ((b as Map)['key'] == null) b];
      if (wait.isEmpty) continue;
      final l = await _me._core.arrived(wanted: [for (final b in wait) out.WantedOut(name: b['name'] as String, year: int.tryParse('${b['date']}'.split('-').first) ?? 0)]);
      for (final (i, t) in l.indexed) { if (t != null) { wait[i]..['key'] = t.key..['came'] = now.millisecondsSinceEpoch..['card'] = Real._card(_me._item(t)); any = true; } }
    }
    if (any) { keep(); notifyListeners(); }
  }

  List<Item> _came(Duration within, {bool unseen = false}) => [
    for (final b in (own('bells') as Map<String, dynamic>).values.cast<Map>())
      if (b['key'] case final String k when _me._on(k) && !(unseen && b['seen'] == true) && now.millisecondsSinceEpoch - (b['came'] as int) < within.inMilliseconds) Real._ofCard(k, b['card'] as Map),
  ];
  @override
  List<Item> get arrivals => _came(const Duration(days: 60), unseen: true);
  @override
  void arrivalSeen(Item item) {
    for (final b in (own('bells') as Map<String, dynamic>).values.cast<Map>()) { if (b['key'] == item.id) b['seen'] = true; }
    keep(); notifyListeners();
  }

  /// Between midnight and two the evening is still that of the day before.
  Future<void> _evening() async {
    final d = now.hour < 2 ? now.subtract(const Duration(days: 1)) : now, from = DateTime(d.year, d.month, d.day, 18), to = DateTime(d.year, d.month, d.day + 1, 2);
    _tonight = [
      for (final t in await _me._core.filmsOn(from: PlatformInt64Util.from(from.millisecondsSinceEpoch), to: PlatformInt64Util.from(to.millisecondsSinceEpoch), most: 40))
        Tonight(_me._channel(t.channel), Programme(t.name, Real._at(t.start.toInt()), Real._at(t.stop.toInt()), t.plot), _me._item(t.film)),
    ];
  }
  @override
  List<Tonight> get tonight => [for (final t in _tonight) if (t.programme.end.isAfter(now) && _me._on(t.channel.id)) t];

  // ---- one title

  /// Those who are asked outside at once: a few, so that Home and the services always find a free line. The last question comes first, it is about what somebody looks at now.
  final _lines = <Completer<void>>[];
  int _busy = 0;
  Future<T> _few<T>(Future<T> Function() ask) async {
    if (_busy >= 4) { final mine = Completer<void>(); _lines.add(mine); await mine.future; } else { _busy++; }
    try { return await ask(); } finally { if (_lines.isEmpty) { _busy--; } else { _lines.removeLast().complete(); } }
  }

  final _marks = <String, List<Mark>>{};

  /// Those that Home knows, by title.
  final _homes = <String, List<Mark>>{};
  final _told = <String, Future<Told>>{};
  final _deep = <String, Future<DetailsOut?>>{}; // for real_depth.dart
  static List<Mark> _marked(List<out.MarkOut> l) => [for (final m in l) Mark(m.from, m.value, m.ten)];
  static int _kind(Item i) => i.kind == Kind.movie ? 1 : 2;
  @override
  List<Mark> marks(Item item) {
    final own = _homes[item.id] ?? const <Mark>[];
    if (!_asks) return own;
    if (_marks[item.id] case final l?) return own.isEmpty ? l : sorted([...l, ...own]);
    _marks[item.id] = const [];
    unawaited(_outside!.marks(kindOf: _kind(item), name: item.name, year: item.year ?? 0).then((l) { if (l.isNotEmpty) { _marks[item.id] = _marked(l); notifyListeners(); } }).catchError((_) {}));
    return own;
  }

  @override
  Future<Told> reviews(Item item) => !_asks ? Future.value(const Told()) : _told[item.id] ??= () async {
    if (_told.length > 60) _told.remove(_told.keys.first);
    try {
      final t = await _few(() => _outside!.told(kindOf: _kind(item), name: item.name, year: item.year ?? 0)), m = _marked(t.marks), news = m.isNotEmpty && (_marks[item.id] ?? const []).length != m.length;
      if (m.isNotEmpty) _marks[item.id] = m;
      if (news) notifyListeners();
      if (t.from.isEmpty) unawaited(Future(() => _told.remove(item.id))); // maybe there was no internet
      return Told(marks: m, reviews: [for (final r in t.reviews) Review(r.who, r.from, r.text, day: r.day, mark: r.mark)], critics: t.critics, plot: t.plot, wide: t.wide, trailer: t.trailer, cast: t.cast, director: t.director, from: t.from);
    } catch (_) {
      unawaited(Future(() => _told.remove(item.id)));
      return const Told();
    }
  }();

  // ---- Trakt

  @override
  Future<TraktSign> traktSign() async {
    final c = await _outside!.traktCode(id: choice('trakt.id', ''));
    return TraktSign(c.device, c.code, c.address, Duration(seconds: max(1, c.every)), Duration(seconds: c.lasts));
  }
  void _pass(out.PassOut p) {
    _keys..['trakt.token'] = p.token..['trakt.refresh'] = p.refresh..['trakt.until'] = '${now.add(Duration(seconds: p.lasts)).millisecondsSinceEpoch}';
    keep(); notifyListeners();
  }
  @override
  Future<bool> traktTry(TraktSign sign) async {
    final p = await _outside!.traktTry(id: choice('trakt.id', ''), secret: choice('trakt.secret', ''), device: sign.device);
    if (p != null) _pass(p);
    return p != null;
  }
  @override
  void traktLeave() { for (final k in const ['trakt.token', 'trakt.refresh', 'trakt.until']) { _keys.remove(k); } keep(); notifyListeners(); }

  String _at4 = '';
  bool _ended = false;

  /// Tells Trakt what plays: once when it begins, and once when it was seen to the end.
  void _tellTrakt(Playing s, double part) {
    final i = s.item, e = s.episode;
    if (i == null || _outside == null || choice('trakt.token', '').isEmpty || me.kids) return;
    final key = '${i.id} ${e?.id}', done = part > .92;
    if (key == _at4 && (_ended || !done)) return;
    if (key != _at4 && done) return; // it was over before
    _at4 = key; _ended = done;
    unawaited(() async {
      if ((int.tryParse(choice('trakt.until', '')) ?? 0) < now.add(const Duration(days: 1)).millisecondsSinceEpoch) {
        _pass(await _outside!.traktRenew(id: choice('trakt.id', ''), secret: choice('trakt.secret', ''), refresh: choice('trakt.refresh', '')));
      }
      await _outside!.traktWatch(id: choice('trakt.id', ''), token: choice('trakt.token', ''), what: done ? 'stop' : 'start', name: i.name, year: i.year ?? 0, season: e?.season ?? 0, number: e?.number ?? 0, percent: part * 100);
    }().catchError((_) {}));
  }

  // ---- backup

  @override
  String backup() => makeBackup(kept);
  @override
  Future<void> restore(String text) async {
    final was = _me._mine;
    _me._mine = {..._me._mine, ...Real._nothing(), for (final k in backed) if (!Real._nothing().containsKey(k)) k: null, ...readBackup(text)}..removeWhere((_, v) => v == null);
    try { _me._proof(); } catch (_) { _me._mine = was; throw const FormatException('This backup is damaged.'); }
    lock(); _hidden = null; _marks.clear(); _told.clear(); _deep.clear();
    _tellKeys();
    keep();
    await _me._tell();
    notifyListeners();
    // A backup of the TV knows no more than the last episode; what comes after it is asked for.
    for (final MapEntry(:key, :value) in _me._history.entries.take(12).toList()) {
      if (value case {'done': true, 'episode': {'id': final String id, 'season': final int s, 'number': final int n}}) {
        unawaited(_me._next(key, Episode(id: id, season: s, number: n, name: '', picture: '')).catchError((_) {}));
      }
    }
  }
}
