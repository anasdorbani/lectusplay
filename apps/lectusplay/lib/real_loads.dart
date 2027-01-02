part of 'real.dart';

/// What is taken along, over the core's queue (rust/src/api/loads.rs). The core asks nobody here: it is told who lives here, how far everybody is, and which network there is.
class RealDowns extends Downs {
  RealDowns._(this._r, this._d, this._net, this._mark, String dir) { songs = RealKept(this, dir); }
  @override
  late final RealKept songs;
  final Real _r;
  final loads.Downloads _d;
  final Net _net;

  /// Is there once the size was chosen on this device.
  final File _mark;

  static Future<RealDowns> start(Real r, String dir, {Net? net}) async {
    final n = net ?? Net();
    final d = RealDowns._(r, await loads.Downloads.open(core: r._core, list: '$dir/downloads.jsonl', place: '$dir/downloads'), n, File('$dir/downloads.asked'), dir);
    d.asked = await d._mark.exists();
    try { d._store = await r._releases?.shop() ?? false; } catch (_) { /* a test has no phone */ }
    await n.begin('$dir/downloads', d._online);
    d._d.hear().listen((_) => d._soon());
    await d._d.net(kind: d._kind);
    await d._tell();
    await d._look();
    if (n.alone) {
      n.news = d._bring;
      await d.bring();
      d._life = AppLifecycleListener(onHide: d._leave, onShow: d._bring);
    }
    await d._d.begin();
    r.addListener(d._told);
    r._home.addListener(d._told);
    d._ask = Timer.periodic(const Duration(seconds: 10), (_) => d._tick());
    unawaited(d.reach());
    deck.addListener(d._plays);
    return d;
  }

  void _online(int kind) { unawaited(_d.net(kind: _kind)); unawaited(reach()); _told(); notifyListeners(); }

  /// Ends the thread that fetches; for tests.
  void close() { _over = true; _wait?.cancel(); _ask?.cancel(); _end?.cancel(); _r.removeListener(_told); _r._home.removeListener(_told); deck.removeListener(_plays); _net.end(); _life?.dispose(); _d.close(); }
  bool _over = false;

  // ---- who answers

  /// Whether anybody here answers: Home, a media server, a TV service. The system's word about a network says nothing of that: a house without internet still has its Home, and a network can lead nowhere.
  bool _answers = true;
  Timer? _ask;
  int _ticks = 0;
  bool _asking = false, _askAgain = false;
  String _asked = '';
  final _born = DateTime.now();

  /// What the core hears: something that answers is a connection, also where the system sees none.
  int get _kind => _net.kind == 0 && _answers ? 1 : _net.kind;

  /// Often while nobody answers, so that everything comes back by itself; else once a minute. Never out of sight.
  void _tick() {
    final seen = WidgetsBinding.instance.lifecycleState;
    if (seen == AppLifecycleState.hidden || seen == AppLifecycleState.paused) return;
    if (!_answers || ++_ticks % 6 == 0) unawaited(reach());
  }

  Future<void> reach() async {
    if (_over) return;
    if (_asking) { _askAgain = true; return; }
    _asking = true;
    try {
      do {
        _askAgain = false;
        var yes = await _anybody();
        // One look that fails may be bad luck.
        if (!yes && _answers && _net.kind != 0) { await Future<void>.delayed(const Duration(seconds: 2)); yes = await _anybody(); }
        if (_over || yes == _answers) continue;
        _answers = yes;
        unawaited(_d.net(kind: _kind));
        if (yes) { unawaited(_d.again()); unawaited(_r.begin().catchError((_) {})); }
        notifyListeners();
      } while (_askAgain && !_over);
    } finally { _asking = false; }
  }

  Future<bool> _anybody() async {
    final h = _r._home, same = h.same, at = <String>{if (h.joined) h.address};
    if (h.joined && !h.away && same != null && same.isAfter(_born)) return true;
    for (final s in _r._services) {
      if (s['on'] != true) continue;
      final kind = _Sources._kindOf(s), playlist = s['playlist'] as String;
      if (kind == 'folder') return true;
      if (kind != 'home') at.addAll([if (playlist.isNotEmpty) playlist, ...(s['addresses'] as List).cast<String>()]);
    }
    // A playlist that is a file says nothing about who sends its channels: then the system's word has to do.
    final places = {for (final a in at) ?_door(a)};
    if (places.isEmpty) return _net.kind != 0;
    final any = Completer<bool>();
    var left = places.length;
    for (final (host, port) in places) {
      Socket.connect(host, port, timeout: const Duration(seconds: 4)).then((s) { s.destroy(); if (!any.isCompleted) any.complete(true); }, onError: (_) { if (--left == 0 && !any.isCompleted) any.complete(false); });
    }
    return any.future;
  }
  static (String, int)? _door(String address) {
    final u = Uri.tryParse(address.contains('://') ? address : 'http://$address');
    return u == null || u.host.isEmpty || !u.isScheme('http') && !u.isScheme('https') ? null : (u.host, u.port);
  }

  // ---- while an iPhone sleeps

  AppLifecycleListener? _life;
  Future<void> _turn = Future.value();
  Future<void> _after(Future<void> Function() f) => _turn = _turn.then((_) => f()).catchError((_) {});
  void _leave() => unawaited(leave());
  void _bring() => unawaited(bring());

  /// The app goes out of sight: the system gets what lies ready.
  Future<void> leave() => _after(() async {
    final l = await _d.handOver();
    if (l.isEmpty) return;
    try {
      await _net.hand([for (final h in l) {'id': h.id, 'url': h.url, 'headers': {for (final (k, v) in h.headers) k: v}, 'have': h.have.toInt(), 'tag': h.tag}], wifiOnly: _rules.wifiOnly);
    } catch (_) { await _d.handed(all: const []); }
  });

  /// Takes what the system brought, and what it does not have any more is the queue's again.
  Future<void> bring() => _after(() async {
    final b = await _net.brought();
    for (final f in b['files'] as List? ?? const []) {
      final at = File(f['file'] as String);
      await _d.taken(id: f['id'] as String, file: at.path, code: f['code'] as int, range: f['range'] as String, tag: f['tag'] as String);
      for (final x in [File('${at.path.substring(0, at.path.lastIndexOf('.'))}.json'), at]) { try { await x.delete(); } on FileSystemException { /* it was moved */ } }
    }
    await _d.handed(all: [for (final r in b['running'] as List? ?? const []) (r['id'] as String, PlatformInt64Util.from(r['have'] as int))]);
    _soon();
  });

  // ---- what the core is told

  String _said = '';
  Timer? _wait;
  final _tells = _Turn(), _looks = _Turn();

  /// The library changed: only what is another now goes to the core.
  void _told() {
    if (_over) return;
    unawaited(songs.meet());
    // Another service, or Home came or went.
    final now = '${_r._home.joined} ${_r._home.away} ${_r._home.address} ${[for (final s in _r._services) if (s['on'] == true) s['addresses']]}';
    if (now != _asked) { _asked = now; unawaited(reach()); unawaited(songs.meet(now: true)); }
    _wait ??= Timer(const Duration(milliseconds: 400), () { _wait = null; unawaited(_tell().then((_) => _look()).catchError((_) {})); });
  }

  /// A service was removed, and its films go, also when it was the last one.
  void gone(int service) => unawaited(_d.without(service: service).then((_) => _look()).catchError((_) {}));

  Future<void> _tell() => _tells.run(() async {
    if (_over) return;
    final keys = await _d.titles(), sung = await _d.songServices(), services = {for (final s in _r._services) s['id'] as int};
    // A file of the app that was damaged has nobody and nothing in it: that is no reason to throw films away.
    if (services.isNotEmpty) {
      for (final s in {...sung, for (final k in keys) int.parse(k.split(':').first)}.difference(services)) { await _d.without(service: s); }
      final who = [for (final p in _r.people) loads.LoadPersonIn(who: p.id, limits: _r._limits(p.id))];
      final now = jsonEncode([keys..sort(), for (final p in _r.people) [p.id, _r.limitOf(p.id).raw], for (final s in _r.services) [s.id, s.on, '${s.updated}', s.movies, s.shows]]);
      if (now != _said) { _said = now; _items.clear(); await _d.people(all: who); }
    }
    await _d.places(all: [for (final k in keys) ...await _placesOf(k)]);
  });

  /// The title that stands in the lists for this version of it.
  Future<String> _head(String key) async => (await _r._core.head(key: key))?.key ?? key;

  Future<List<loads.LoadPlaceIn>> _placesOf(String key) async {
    final head = await _head(key), l = <loads.LoadPlaceIn>[];
    for (final p in _r.people) {
      final own = p.id == People.first ? _r.kept : (_r.kept['own'] as Map?)?[p.id] as Map?, all = own?['history'] as Map?;
      final h = (all?[head] ?? all?[key] ?? all?.values.where((v) => (v as Map)['version'] == key).firstOrNull) as Map?;
      if (h == null) continue;
      final when = h['when'] as int, ep = h['episode'] as Map?;
      void add(int season, int number, int at, int length, bool done, int when) =>
        l.add(loads.LoadPlaceIn(key: key, season: season, number: number, who: p.id, at: PlatformInt64Util.from(at), length: PlatformInt64Util.from(length), done: done, when: PlatformInt64Util.from(when)));
      if (ep == null) { add(0, 0, h['at'] as int, h['length'] as int, h['done'] == true, when); continue; }
      for (final e in ((h['parts'] as Map?) ?? const {}).entries) {
        final [s, n] = '${e.key}'.split('x').map(int.parse).toList();
        final part = (e.value as num).toDouble();
        if (s != ep['season'] || n != ep['number']) add(s, n, (part * 1000).round(), 1000, part >= 1, when - 1);
      }
      add(ep['season'] as int, ep['number'] as int, h['at'] as int, h['length'] as int, h['done'] == true, when);
    }
    return l;
  }

  /// A TV service that lets one person watch gets no second one from here.
  void _plays() {
    final p = deck.playing;
    if (p != null && p.url == _playing) { _begun = true; } else if (_begun) { _begun = false; _playing = null; _sendPlace(); unawaited(_d.letGo()); }
    final key = p == null || p.url.startsWith('file:') ? null : p.version?.id ?? p.item?.id ?? p.channel?.id, s = key == null ? null : _r._serviceOf(key);
    unawaited(_d.busy(services: [if (s != null && _Sources._isTv(s) && _r.screens(key!) < 2) s['id'] as int]));
  }

  // ---- what is here

  List<Down> _list = const [];
  List<DownNext> _nexts = const [];
  DownRules _rules = const DownRules();
  DownRoom _room = const DownRoom();
  final _items = <String, Item>{}, _pages = <String, loads.LoadPageOut>{};
  String _who = '';
  Timer? _next;
  void _soon() { if (!_over) _next ??= Timer(const Duration(milliseconds: 300), () { _next = null; unawaited(_look().catchError((_) {})); }); }

  Future<void> _look() => _looks.run(() async {
    final who = _r.me.id, l = <Down>[], had = {for (final d in _list) d.id: d.state};
    for (final x in await _d.list(who: who)) { l.add(await _down(x, who)); }
    final n = [for (final f in await _d.follows(who: who)) DownNext(await _item(f.of, ''), f.next, seenGo: f.seenGo)], u = await _d.rules(), m = await _d.room();
    _pages.removeWhere((id, _) => !l.any((d) => d.id == id));
    _who = who; _list = l; _nexts = n;
    _rules = DownRules(wifiOnly: u.wifiOnly, most: u.most, size: u.size, seenGo: u.seenGo, days: u.days);
    _room = DownRoom(used: m.used.toInt(), free: m.free.toInt(), place: m.place, there: m.there, moving: m.moving);
    await songs._look(who, '${m.place} ${m.there} ${m.moving}');
    _stay(l);
    // The next of a show came into the list by itself: how far it is has to be known, too.
    if (l.any((d) => !had.containsKey(d.id))) _told();
    notifyListeners();
  });

  DateTime? _still;
  /// Android lets nobody begin its work from behind another app. So what was begun stays for a while when Home or the network is gone, and says what it waits for.
  void _stay(List<Down> l) {
    final all = [for (final d in l) (d.state, d.item.name, d.part, d.waits, d.words), for (final k in songs.all) (k.state, k.song.name, k.part, k.waits, k.words)];
    if (all.where((x) => x.$1 == DownState.coming || x.$1 == DownState.made).firstOrNull case final x?) { _still = null; unawaited(_net.working(x.$2, x.$3)); return; }
    final waits = _net.works ? all.where((x) => x.$1 == DownState.waits && const {'server', 'net', 'wifi', 'away', 'row', 'home busy'}.contains(x.$4)).firstOrNull : null, since = _still ??= DateTime.now();
    final on = waits != null && DateTime.now().difference(since) < stays;
    unawaited(_net.working(on ? waits.$2 : null, waits?.$3 ?? 0, on ? waitsFor(waits.$4, waits.$5, 'phone') : ''));
    if (on) { _end ??= Timer(stays, () { _end = null; _soon(); }); }
  }
  static const stays = Duration(minutes: 10);
  Timer? _end;

  Future<Item> _item(loads.LoadTitle t, String picture) async {
    final i = _items[t.key] ??= await () async {
      final h = await _r._core.head(key: t.key);
      return h != null ? _r._item(h) : _r._kept(t.key) ?? Item(id: t.key, kind: t.key.split(':')[1] == '2' ? Kind.show : Kind.movie, name: t.name, poster: '', year: t.year > 0 ? t.year : null, versions: [Version(t.key, '')]);
    }();
    if (picture.isEmpty) return i;
    if (!_ours.hasMatch(i.poster)) _plain[i.id] = i;
    return _items[t.key] = _pictured(i, picture);
  }
  /// A picture that only this device has, and only as long as the film is here. Records get those that everybody finds.
  static final _ours = RegExp(r'^file:.*[/\\]LectusPlay-[0-9a-f]{6}[/\\]');
  final _plain = <String, Item>{};
  Item plain(Item i) {
    String of(String own, String? all) => _ours.hasMatch(own) ? all ?? '' : own;
    return Item(id: i.id, kind: i.kind, name: i.name, poster: of(i.poster, _plain[i.id]?.poster), wide: of(i.wide, _plain[i.id]?.wide), year: i.year, genre: i.genre);
  }
  static Item _pictured(Item i, String poster) => Item(id: i.id, kind: i.kind, name: i.name, poster: poster, wide: i.wide, year: i.year, genre: i.genre, rating: i.rating, minutes: i.minutes, plot: i.plot, cast: i.cast, seasons: i.seasons, versions: i.versions, quality: i.quality, languages: i.languages, times: i.times);

  Future<Down> _down(loads.LoadOut x, String who) async {
    final t = x.of, state = DownState.values[x.state], p = state == DownState.here ? _pages[x.id] ??= await _d.page(id: x.id, who: who) ?? _none : null, e = p?.episode;
    return Down(id: x.id, item: await _item(t, x.picture), key: t.key, state: state, size: x.size, part: x.far, bytes: x.bytes.toInt(), left: x.left, waits: x.waits, words: x.words, byItself: x.byItself, picture: x.picture,
      episode: t.episode.isEmpty ? null : e != null ? _r._episode(await _head(t.key), e) : Episode(id: t.episode, season: t.season, number: t.number, name: t.episodeName.isEmpty ? 'Episode ${t.number}' : t.episodeName, picture: ''));
  }
  static const _none = loads.LoadPageOut(details: DetailsOut(plot: '', people: '', genre: '', wide: '', released: '', seconds: 0, rating: 0, times: '', director: '', tagline: '', original: '', studios: [], age: '', countries: [], roles: [], logo: '', wides: [], marks: [], awards: [], from: [], extras: []), picture: '', showPicture: '', subtitles: [], times: '', chapters: []);

  @override
  bool get there => true;
  bool _store = false;
  @override
  bool may(Item item) => !_store || Downs.ownServer(switch (_r._serviceOf(item.id)) { null => '', final s => _Sources._kindOf(s) });
  @override
  bool asked = false;
  @override
  bool get alone => !_answers && _r._services.any((s) => s['on'] == true);

  // Somebody else has taken the seat: theirs is on its way.
  @override
  List<Down> get list => _who != _r.me.id ? const [] : [for (final d in _list) if (_r._fit(d.item.id)) d];
  @override
  List<DownNext> get nexts => _who != _r.me.id ? const [] : [for (final n in _nexts) if (_r._fit(n.item.id)) n];
  @override
  DownRules get rules => _rules;
  @override
  DownRoom get room => _room;

  // ---- what somebody wants

  loads.LoadTitle _of(Item i, Version? v, Episode? e) => loads.LoadTitle(key: (v?.id ?? '').isNotEmpty ? v!.id.split('~').first : i.id, name: i.name, year: i.year ?? 0, episode: e?.id ?? '', season: e?.season ?? 0, number: e?.number ?? 0, episodeName: e?.name ?? '');

  @override
  Future<List<DownOffer>> sizes(Item item, {Episode? episode, Version? version}) async => [for (final s in await _d.sizes(of: _of(item, version, episode))) DownOffer(s.size, s.bytes.toInt(), same: s.same)];
  @override
  Future<void> take(Item item, {List<Episode> episodes = const [], Version? version, int? size}) async {
    if (_r.looking) return;
    if (size != null) await _chosen(size);
    // Another version can have another number for the same episode.
    final key = _of(item, version, null).key, all = episodes.isEmpty || key == item.id ? const <EpisodeOut>[] : await _r._all(key).catchError((_) => const <EpisodeOut>[]);
    for (final Episode? e in episodes.isEmpty ? [null] : episodes) {
      final o = e == null ? null : all.where((x) => x.season == e.season && x.number == e.number).firstOrNull;
      await _d.ask(who: _r.me.id, of: _of(item, version, o == null ? e : _r._episode(item.id, o)), size: size ?? -1);
    }
    await _tell();
    await _look();
  }
  Future<void> _chosen(int size) async {
    asked = true;
    try { await _mark.writeAsString(''); } on FileSystemException { /* then it asks once more */ }
    set(rules.but(size: size));
  }

  @override
  Future<bool> away(Down d) async { unawaited(_net.drop(d.id).catchError((_) {})); final ok = await _d.takeAway(id: d.id, who: _r.me.id); await _look(); return ok; }
  @override
  Future<void> first(Down d) => _d.first(id: d.id);
  @override
  Future<void> again() => _d.again();
  @override
  Future<void> keep(Item show, int next, {bool seenGo = true, Episode? from, Version? version}) async {
    if (_r.looking) return;
    final had = [for (final f in await _d.follows(who: _r.me.id)) if (await _head(f.of.key) == show.id) f.of].firstOrNull;
    await _d.follow(who: _r.me.id, of: had ?? _of(show, version, from), next: next, seenGo: seenGo);
    await _tell();
    await _look();
  }
  @override
  void set(DownRules r) { _rules = r; notifyListeners(); unawaited(_d.setRules(r: loads.LoadRulesOut(wifiOnly: r.wifiOnly, most: r.most, size: r.size, seenGo: r.seenGo, days: r.days))); }
  @override
  bool get folders => Platform.isLinux || Platform.isWindows;
  @override
  Future<List<(String, String)>> places() => _net.places();
  @override
  Future<String?> move(String place) async { try { await _d.choose(place: place); return null; } on String catch (e) { return e; } finally { unawaited(_look()); } }

  // ---- without a connection

  loads.LoadPageOut? _pageOf(String key, [String episode = '']) {
    for (final d in _list) { if (d.here && (d.key == key || d.item.id == key) && (episode.isEmpty || d.episode?.id == episode)) return _pages[d.id]; }
    return null;
  }

  /// What was known of a title when it came here.
  DetailsOut? said(String key, String episode) { final p = _pageOf(key, episode); return episode.isNotEmpty ? p?.details : p?.show_ ?? p?.details; }
  Item? title(String key) {
    final d = _list.where((d) => d.key == key || d.item.id == key).firstOrNull, m = said(key, '');
    if (d == null) return null;
    final i = d.item, show = i.kind == Kind.show;
    return m == null ? i : _pictured(_r._with(i, plot: m.plot, cast: Real._people(m.people), wide: m.wide, minutes: show ? 0 : m.seconds ~/ 60, times: m.times, versions: [Version(d.key, '')], seasons: show ? ofShow(i).map((d) => d.episode!.season).fold<int>(1, max) : 0), i.poster);
  }

  /// The file in place of the stream, unless another version was chosen, with all that belongs to it. Null when it is not here.
  Future<Playing?> play(Item item, {Episode? episode, Version? version, bool fromStart = false}) async {
    if (_who != _r.me.id) await _look();
    final h = _r._history[item.id] as Map?, last = h?['done'] == true ? null : h?['episode'] as Map?;
    bool begun(Episode? e) => last?['season'] == e?.season && last?['number'] == e?.number;
    var d = of(item, episode);
    if (item.kind == Kind.show && episode == null) {
      final l = [for (final d in ofShow(item)) if (d.here) d];
      d = l.where((d) => begun(d.episode)).firstOrNull ?? (alone ? l.where((d) => d.episode!.part < 1).firstOrNull ?? l.firstOrNull : null);
    }
    if (d == null || !d.here) return null;
    if (!alone && version != null && version.id != d.key && version.id != item.id && version.id != item.versions.firstOrNull?.id) return null;
    final file = await _d.play(id: d.id, who: _who), p = _pages[d.id];
    if (file == null) return null;
    final e = d.episode, url = _playing = Uri.file(file).toString(), t = p?.timeline, i = title(item.id) ?? item;
    return Playing(url, title: e == null ? i.name : '${e.number}. ${e.name}', note: e == null ? '' : i.name, item: _r._with(item, times: p?.times ?? '', seasons: item.seasons, versions: item.versions.isEmpty ? i.versions : item.versions),
      episode: e == null ? null : Episode(id: e.id, season: e.season, number: e.number, name: e.name, picture: e.picture, date: e.date, minutes: e.minutes, part: e.part, plot: e.plot, rating: e.rating, marks: e.marks, times: p?.times ?? ''),
      version: Version(d.key, ''), from: fromStart || h == null || h['done'] == true || e != null && !begun(e) ? Duration.zero : Duration(seconds: h['at'] as int),
      more: p == null ? null : Extras(tell: false, subtitles: [for (final s in p.subtitles) BesideOf(s.url, language: s.language, name: s.name)], chapters: [for (final c in p.chapters) (c.ms.toInt(), c.name)], stills: [for (final c in p.chapters) if (c.picture.isNotEmpty) (c.ms.toInt(), c.picture)],
        timeline: t == null ? null : Timeline(sheets: t.sheets, width: t.width, height: t.height, across: t.across, down: t.down, every: t.every.toInt(), count: t.count)));
  }

  /// The address of the file that plays from here.
  String? _playing;
  bool _begun = false;
  Future<void> Function()? _place;
  DateTime _sent = DateTime(0);

  /// A media server hears later how far it went. Home learns it with everything else of this person.
  void watched(Playing s, int at, int length, bool done) {
    final key = s.version?.id, w = key == null ? null : _r._serviceOf(key);
    if (s.url != _playing || !_Sources._isMedia(w) || !_r._isMine(w)) return;
    final who = _r.me.id, of = _of(s.item!, s.version, s.episode), when = _r.now.millisecondsSinceEpoch;
    _place = () => _d.watched(who: who, of: of, at: PlatformInt64Util.from(at), length: PlatformInt64Util.from(length), done: done, when: PlatformInt64Util.from(when));
    if (_r.now.difference(_sent).inSeconds >= 30) _sendPlace();
  }
  void _sendPlace() { final p = _place; _place = null; if (p == null) return; _sent = _r.now; unawaited(p()); }
}

/// One at a time, and whoever asks meanwhile waits for one more that began after they asked.
class _Turn {
  Future<void>? _now;
  bool _again = false;
  Future<void> run(Future<void> Function() f) {
    if (_now case final n?) { _again = true; return n; }
    return _now = () async { try { do { _again = false; await f(); } while (_again); } finally { _now = null; } }();
  }
}
