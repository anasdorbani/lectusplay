import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math';
import 'dart:typed_data' show Uint16List;
import 'dart:ui' as ui show PlatformDispatcher;
import 'dart:ui' show PlatformDispatcher;

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/widgets.dart' show AppLifecycleListener, AppLifecycleState, WidgetsBinding;
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show PlatformInt64Util;

import 'backup.dart';
import 'portal.dart';
import 'browse.dart';
import 'channels.dart';
import 'data.dart';
import 'engine.dart' show Engine, deck;
import 'home_sync.dart';
import 'kept_music.dart';
import 'limits.dart';
import 'loading.dart';
import 'loads_net.dart';
import 'music.dart';
import 'sound.dart' show sound;
import 'pick.dart' show Folders;
import 'own_lists.dart';
import 'people.dart';
import 'plug_rows.dart';
import 'releases.dart';
import 'rust/api/browse.dart' as pages;
import 'rust/api/channels.dart' as tv;
import 'rust/api/depth.dart' as deep;
import 'rust/api/discover.dart' as out;
import 'rust/api/library.dart';
import 'rust/api/limits.dart';
import 'rust/api/loads.dart' as loads;
import 'rust/api/wants.dart';
import 'rust/api/sources.dart' as src;
import 'live_data.dart';
import 'record.dart';
import 'rust/api/live.dart' as cat;
import 'screens/live_guide.dart' show Replays;
import 'setup.dart';
import 'shares.dart';
import 'timeline.dart';
import 'served.dart';
import 'version.dart' show version;

part 'real_channels.dart';
part 'real_depth.dart';
part 'real_home.dart';
part 'real_limits.dart';
part 'real_live.dart';
part 'real_loads.dart';
part 'real_own.dart';
part 'real_setup.dart';
part 'real_songs.dart';
part 'real_sources.dart';
part 'real_told.dart';

/// The library over the Rust core. The core knows the service's lists; what belongs to the person (logins, places, list, choices) is in one file here.
class Real extends Library with People, Limits, _Setup, _Own, _Depth, _Live, _Channels, _Home, _Sources, _Limits implements Replays, Browse {
  Real._(this._core, this._file, this._releases, this._standIn);

  /// Only for tests: a server in place of all places outside.
  final String _standIn;
  final Core _core;
  final File _file;
  final Releases? _releases;
  Map<String, dynamic> _mine = _nothing();

  /// What time it is; a test can say otherwise.
  DateTime Function() clock = DateTime.now;
  @override
  DateTime get now => clock();
  static Map<String, dynamic> _nothing() => {'services': <dynamic>[], 'saved': <String, dynamic>{}, 'history': <String, dynamic>{}, 'choices': <String, dynamic>{}};

  /// [outside] is '' to ask Wikipedia and the others for suggestions and marks, null for nobody. [mine] is what a browser kept: it has no files.
  static Future<Real> start(Directory dir, {Releases? releases, String? outside, Map<String, dynamic>? mine}) async {
    if (mine == null) await dir.create(recursive: true);
    final l = Real._(await Core.open(dir: '${dir.path}/lists'), File('${dir.path}/lectusplay.json'), releases, outside ?? '');
    if (mine != null) { l._mine = {...l._mine, ...mine}; } else if (await l._file.exists()) {
      try {
        l._mine = {...l._mine, ...jsonDecode(utf8.decode(await l._file.readAsBytes())) as Map<String, dynamic>};
        l._proof();
      } catch (_) {
        l._mine = _nothing();
        try { await l._file.rename('${l._file.path}.damaged'); } on FileSystemException { /* then it is written over */ }
      }
    }
    await l._openHome('${dir.path}/home.jsonl');
    _tellHome(l); // stays for as long as the app
    await l._openFolders();
    if (outside != null) await l._openOutside('${dir.path}/outside');
    await l._knowAges(false);
    await l._tell();
    return l;
  }

  /// What is taken along, once [takeAlong] was asked: a browser keeps nothing.
  RealDowns? _downs;
  @override
  Downs get downs => _downs ?? Downs.none;
  Future<void> takeAlong(Directory dir, {Net? net}) async {
    try { _downs = await RealDowns.start(this, dir.path, net: net); } catch (_) { /* its file cannot be written: then there are no buttons for it */ }
  }

  /// All of it can be read; else it throws.
  void _proof() {
    _in();
    services;
    _cards();
    _places();
    people;
    searches;
    leftOut;
    (_mine['choices'] as Map<String, dynamic>).values.cast<String>().toList();
  }

  DateTime? _looked;
  bool _beginning = false;
  final _tried = <int, DateTime>{};
  bool _due(DateTime? last, int hours) => last == null || now.difference(last).inHours >= hours;

  /// After the first picture, and again and again while the app is open: looks for a new version, and updates what is older than a day.
  /// What did not work is tried again after an hour.
  Future<void> begin() async {
    if (_is('updates', true) && _due(_looked, 12)) { _looked = now; _look(); }
    if (_beginning) return;
    _beginning = true;
    try {
      await _refreshSources();
      // Once a day the fastest of several addresses is looked for, before anything is fetched from it.
      for (final s in services.where((s) => s.on && s.addresses.length > 1 && fastest(s.id) && _due(_measured[s.id], 24)).toList()) { _measured[s.id] = now; await addresses(s.id).catchError((_) => const <Address>[]); }
      final hours = switch (choice('often', 'Every day')) { 'Every 6 hours' => 6, 'Every 12 hours' => 12, 'Every week' => 7 * 24, 'Off' => 9999 * 24, _ => 24 };
      for (final s in services.where((s) => s.on && (kIsWeb ? s.channels + s.movies + s.shows == 0 : _short(s) || _due(s.updated, hours))).toList()) { // a browser has the lists of Home, which keeps them fresh
        if (_running.contains(s.id) || !_due(_tried[s.id], 1)) continue;
        _tried[s.id] = now;
        await update(s.id).drain<void>().catchError((_) {});
      }
      if (_outside case final o? when !o.made(hours: 24) || !o.firstMade(hours: 24)) unawaited(_prepare());
    } finally { _beginning = false; }
  }

  final _measured = <int, DateTime>{};
  void _look() {
    unawaited(_releases?.look().then((f) {
      final until = int.tryParse(choice('laterUntil', '')) ?? 0;
      if (f != null && !(choice('later', '') == f.version && now.millisecondsSinceEpoch < until)) { _fresh = f; notifyListeners(); }
    }, onError: (_) {}));
  }

  @override
  Future<bool> lookForNew() async {
    final f = await _releases?.look();
    if (f != null) { _fresh = f; notifyListeners(); }
    return f != null;
  }

  /// Its lists on the disk are damaged, or from another version of the app.
  bool _short(Service s) => s.channels + s.movies + s.shows < (_services.firstWhere((x) => x['id'] == s.id)['titles'] as int? ?? 0);

  // ---- the file

  Future<void> _writing = Future.value();
  void _keep() {
    final text = jsonEncode(_mine);
    _writing = _writing.then((_) => writePrivate(path: _file.path, text: text)).catchError((_) {}); // the logins are in it
    _homeChanged();
  }

  @override
  Map<String, dynamic> get kept => _mine;
  @override
  void keep() => _keep();
  @override
  void changed() => unawaited(_tell().then((_) => _outside == null ? null : _forMe()).catchError((_) {}));

  Future<void> settled() => _writing;
  List<Map<String, dynamic>> get _services => (_mine['services'] as List).cast();
  Map<String, dynamic> get _saved => own('saved') as Map<String, dynamic>;
  Map<String, dynamic> get _history => own('history') as Map<String, dynamic>;

  /// A login that is being tried: the core has it, in place of the one with its number, but it is not the person's until its lists came.
  Map<String, dynamic>? _trying;
  List<ServiceIn> _in() => [
    for (final s in [..._services.where((s) => s['id'] != _trying?['id']), ?_trying]) ServiceIn(id: s['id'] as int, name: s['name'] as String, on_: s['on'] as bool, addresses: (s['addresses'] as List).cast(), user: s['user'] as String, password: s['password'] as String,
      playlist: s['playlist'] as String, address: s['address'] as String? ?? '', zone: s['zone'] as String? ?? '', hlsOnly: s['hls'] as bool? ?? false, besides: _otherIn(s)),
  ];

  // ---- what is shown at once

  final _counts = <int, Counts>{};
  final _groups = <String, Map<String, String>>{};
  List<Item> _featured = const [];
  List<Channel> _onNow = const [];

  // One after the other, so that the last one is right.
  Future<void> _setting = Future.value(), _loading = Future.value();
  Future<void> _set() { final f = _setting.then((_) async { await _core.setLimits(limits: _limits(), who: me.id); await _core.setWants(wants: _wants()); await _core.setServices(all: _in()); await _ruleNow(); }); _setting = f.catchError((_) {}); return f; }
  /// Only the rules about channels are others.
  Future<void> _ruleAgain() { final f = _setting.then((_) => _ruleNow()); _setting = f.catchError((_) {}); return f.then((_) => _again()); }
  Future<void> _tell() async { await _set(); await _again(); }
  Future<void> _again() { final f = _loading.then((_) => _load()); _loading = f.catchError((_) {}); return f; }

  /// The core once it knows which services are on: screens ask again as soon as a service is switched.
  Future<Core> get _ready async { await _setting; return _core; }

  Future<void> _load() async {
    await _setting;
    await _ruled();
    // Another version may only stand for a title because of the limits: what others keep stays as it is.
    if (_limits() == null) await _follow();
    await _lookAdult();
    await _lookHidden();
    for (final s in [..._services]) { _counts[s['id'] as int] = await _core.counts(service: s['id'] as int); }
    for (final (i, n) in const ['live', 'movies', 'shows'].indexed) { _groups[n] = {for (final g in await _core.groups(of: i)) g.name: g.code}; }
    final m = await _core.titles(of: 1, group: '', order: 4, from: 0, most: 40), s = await _core.titles(of: 2, group: '', order: 4, from: 0, most: 12);
    List<Item> best(List<TitleOut> l, int n) => (l.where((t) => t.picture.isNotEmpty).toList()..sort((a, b) => b.year.compareTo(a.year))).take(n).map(_item).toList();
    _featured = [...best(m, 5), ...best(s, 2)];
    await _findRegions();
    final fav = [for (final c in await _channels('Favourites')) c], known = {for (final c in fav) c.id};
    _onNow = [...fav, for (final t in await _core.titles(of: 0, group: '', order: 0, from: 0, most: 20)) if (known.add(t.key)) _channel(t)].take(20).toList();
    await _read();
    notifyListeners();
    _homeLists();
  }

  /// After an update another version can stand for a title. What is kept of it goes along, so that its heart and its place stay.
  Future<void> _follow() async {
    var any = false;
    for (final m in [...everybodys('saved'), ...everybodys('history')]) {
      final to = <String, String>{};
      for (final k in m.keys.toList()) { if (await _core.head(key: k) case final t? when t.key != k) to[k] = t.key; }
      to.removeWhere((k, v) => !m.containsKey(k) || m.containsKey(v));
      if (to.isEmpty) continue;
      final l = [for (final e in m.entries) MapEntry(to[e.key] ?? e.key, e.value)];
      m..clear()..addEntries(l);
      any = true;
    }
    if (any) _keep();
  }

  @override
  List<Service> get services => [
    for (final s in _services) Service(id: s['id'] as int, name: s['name'] as String, on: s['on'] as bool, channels: _counts[s['id']]?.channels ?? 0, movies: _counts[s['id']]?.movies ?? 0, shows: _counts[s['id']]?.shows ?? 0,
      updated: s['updated'] == null ? null : DateTime.fromMillisecondsSinceEpoch(s['updated'] as int), kind: _Sources._kindOf(s), about: _Sources._aboutOf(s), addresses: [for (final a in s['addresses'] as List) Address(a as String, _health['${s['id']} $a'] ?? (a == s['address'] ? Health.good : Health.unknown))]),
  ];
  @override
  List<Item> get featured => _featured;
  @override
  List<Channel> get onNow => _onNow;
  @override
  List<String> groups(String section) => [if (section == 'live') ...['Favourites', 'All channels'] else ...['All $section', 'Recently added'], ...?_groups[section]?.keys];

  // ---- titles

  Item _item(TitleOut t) => Item(id: t.key, kind: t.kind == 2 ? Kind.show : Kind.movie, name: t.name, poster: t.picture, year: t.year > 0 ? t.year : null, genre: t.genre, rating: t.rating > 0 ? (t.rating * 10).round() / 10 : null, plot: t.plot,
    cast: _people(t.people), versions: [for (var i = 0; i < t.versions; i++) Version(i == 0 ? t.key : '', '')]);
  static List<String> _people(String s) => s.split(',').map((p) => p.trim()).where((p) => p.isNotEmpty).take(4).toList();
  static const _tones = [0xFF3B4F8F, 0xFF2F5F73, 0xFFA93B52, 0xFF28324D, 0xFF3F7590, 0xFF5B2AA0, 0xFF7A4A2B, 0xFF2F6B4F];
  Channel _channel(TitleOut t) => Channel(id: t.key, name: t.name, number: t.number, logo: t.picture, group: t.genre, color: _tones[t.name.codeUnits.fold(0, (a, b) => (a * 31 + b) & 0xffff) % _tones.length], replayDays: t.archiveDays, region: t.region);

  @override
  Future<List<Item>> items(Kind kind, {String? group, int from = 0, int count = 60}) async {
    final n = kind == Kind.movie ? 'movies' : 'shows', code = _groups[n]?[group] ?? '';
    return [for (final t in await (await _ready).titles(of: kind == Kind.movie ? 1 : 2, group: code, order: group == 'Recently added' ? 1 : 4, from: from, most: count)) _item(t)]; // 1 the newest, 4 what most people know
  }

  @override
  Future<Item> item(String id) async {
    final t = await (await _ready).title(key: id);
    if (t == null) return _downs?.title(id) ?? _kept(id) ?? (throw StateError('This title is no longer there.'));
    final i = _item(t), v = await _versions(id);
    try {
      if (i.kind == Kind.show) {
        // Both at once: only a media server and Home know more about a show, and the episodes do not wait for that.
        final more = _core.details(key: id).then<DetailsOut?>((d) => d, onError: (_) => null);
        final seasons = (await _core.episodes(key: id)).fold<int>(0, (a, b) => max(a, b.season)), d = await more;
        return _with(i, versions: v, seasons: seasons, plot: d?.plot ?? '', cast: _people(d?.people ?? ''), wide: d?.wide ?? '');
      }
      final d = await _core.details(key: id);
      return _with(i, versions: v, plot: d.plot, cast: _people(d.people), wide: d.wide, minutes: d.seconds ~/ 60, times: d.times);
    } catch (_) { return _downs?.title(id) ?? _with(i, versions: v); }
  }

  /// The one that was watched last comes first.
  Future<List<Version>> _versions(String id) async {
    final v = [for (final v in await (await _ready).versions(key: id, language: choice('language', 'Any'))) Version(v.key, v.label.isEmpty ? 'Standard' : v.label, edition: v.region)], last = '${(_history[id] as Map?)?['version'] ?? ''}'.split('~').first;
    return [...v.where((x) => x.id == last), ...v.where((x) => x.id != last)];
  }

  Item _with(Item i, {List<Version>? versions, String plot = '', List<String> cast = const [], String wide = '', int minutes = 0, int seasons = 0, String? quality, String? languages, String times = ''}) => Item(times: times.isEmpty ? i.times : times, quality: quality ?? i.quality, languages: languages ?? i.languages, id: i.id, kind: i.kind, name: i.name, poster: i.poster, year: i.year, genre: i.genre, rating: i.rating,
    plot: plot.isEmpty ? i.plot : plot, cast: cast.isEmpty ? i.cast : cast, wide: wide.isEmpty ? i.wide : wide, minutes: minutes > 0 ? minutes : i.minutes, seasons: seasons, versions: versions ?? i.versions);
  @override
  Future<List<Item>> similar(Item item) async => [for (final t in await (await _ready).similar(key: item.id, most: 20)) _item(t)];

  Future<List<EpisodeOut>> _all(String show) async => (await _ready).episodes(key: show);
  Episode _episode(String show, EpisodeOut e) => Episode(id: e.id, season: e.season, number: e.number, name: e.name.isEmpty ? 'Episode ${e.number}' : e.name, picture: e.picture, date: DateTime.tryParse(e.day), minutes: e.seconds > 0 ? e.seconds ~/ 60 : null, plot: e.plot, rating: e.rating > 0 ? (e.rating * 10).round() / 10 : null, times: e.times, marks: _Setup._marked(e.marks),
    part: (((_history[show] as Map?)?['parts'] as Map?)?['${e.season}x${e.number}'] as num?)?.toDouble() ?? 0);
  @override
  Future<List<Episode>> episodes(Item show, int season) async {
    final List<EpisodeOut> all;
    try { all = await _all(show.id); } catch (_) {
      final here = [for (final d in downs.ofShow(show, season)) d.episode!];
      if (here.isEmpty) rethrow;
      return here;
    }
    final l = [for (final e in all) if (e.season == season) _episode(show.id, e)], story = show.plot.trim();
    // Some services tell the show's story at each of its episodes: that is not theirs.
    return [for (final e in l) e.plot.isEmpty || e.plot.trim() != story ? e : Episode(id: e.id, season: e.season, number: e.number, name: e.name, picture: e.picture, date: e.date, minutes: e.minutes, part: e.part, rating: e.rating, times: e.times, marks: e.marks)];
  }

  @override
  Future<List<Channel>> channels({String? group}) async { await _setting; return _channels(group); }
  Future<List<Channel>> _channels(String? group) async {
    await _ruleNow();
    if (group == 'Favourites') return [for (final t in await tv.liveShown(core: _core, keys: [for (final k in _saved.keys) if (k.split(':').elementAtOrNull(1) == '0') k])) _channel(t)];
    return [for (final t in await _core.titles(of: 0, group: _groups['live']?[group] ?? '', order: byName ? 2 : 0, from: 0, most: 100000)) _channel(t)];
  }

  static DateTime _at(int ms) => DateTime.fromMillisecondsSinceEpoch(ms);
  @override
  Future<List<Programme>> guide(Channel channel) async => [for (final p in await (await _ready).guide(key: channel.id)) Programme(p.name, _at(p.start.toInt()), _at(p.stop.toInt()), p.plot)];
  @override
  Future<Found> find(String text) async {
    final f = await (await _ready).find(text: text, live: true, movies: true, shows: true, most: 60), l = [...f.titles, ...f.others];
    return Found([for (final t in l) if (t.kind == 1) _item(t)], [for (final t in l) if (t.kind == 2) _item(t)], [for (final t in l) if (t.kind == 0) _channel(t)]);
  }

  int _sought = 0;
  Future<void> _looking = Future.value();
  /// The one asked last counts. Each waits until the one before has stopped: several at once could overtake each other, and the newest then found nothing.
  @override
  Future<List<Airing>> programmes(String text) {
    final mine = ++_sought, stop = _ready.then((c) => c.airings(text: '', most: 1));
    final found = Future.wait([_looking, stop]).then((_) async => mine != _sought || text.trim().isEmpty ? const <Airing>[] : [for (final a in await (await _ready).airings(text: text, most: 60)) Airing(_channel(a.channel), Programme(a.programme.name, _at(a.programme.start.toInt()), _at(a.programme.stop.toInt()), a.programme.plot))]);
    _looking = found.then((_) {}, onError: (_) {});
    return found;
  }

  // ---- what is the person's own

  static Map<String, dynamic> _card(Item i) => {'kind': i.kind.index, 'name': i.name, 'poster': i.poster, 'wide': i.wide, 'year': i.year, 'genre': i.genre};
  /// One that may have its pictures on this device: a record gets those that everybody finds.
  Map<String, dynamic> _cardOf(Item i) => _card(_downs?.plain(i) ?? i);
  Item? _kept(String id) {
    final m = (_history[id] ?? _saved[id]) as Map?;
    if (m == null || m['name'] == null) return null;
    final i = _ofCard(id, m), s = _serviceOf(id), here = _here;
    // Home may have another address than when this was written, or another device wrote it.
    return here == null || s == null || _Sources._kindOf(s) != 'home' ? i : _with(Item(id: i.id, kind: i.kind, name: i.name, poster: here(i.poster), year: i.year, genre: i.genre), wide: here(i.wide));
  }
  static Item _ofCard(String id, Map m) {
    return Item(id: id, kind: Kind.values[m['kind'] as int], name: m['name'] as String, poster: m['poster'] as String, wide: m['wide'] as String? ?? '', year: m['year'] as int?, genre: m['genre'] as String? ?? '');
  }

  @override
  bool saved(String id) => _saved.containsKey(id);
  @override
  void save(String id, bool on) {
    if (!on) { _saved.remove(id); _keep(); notifyListeners(); return; }
    final i = _kept(id);
    _saved[id] = i == null ? <String, dynamic>{} : _cardOf(i);
    _newTitle(id);
    notifyListeners();
    if (i == null) {
      _ready.then((c) => c.title(key: id)).then((t) { if (t != null && t.kind != 0 && saved(id)) _saved[id] = _card(_item(t)); _keep(); notifyListeners(); });
    } else { _keep(); }
  }

  @override
  List<Item> get list => _cards().where((i) => _on(i.id)).toList();
  List<Item> _cards() => [for (final k in _saved.keys.toList().reversed) ?_kept(k)];

  /// Titles of a service that is off would not play; they are back when it is on again.
  bool _on(String id) => _services.any((s) => s['on'] == true && id.startsWith('${s['id']}:')) && _fit(id) && shows(id);
  @override
  List<Resume> get resume => _places().where((r) => _on(r.item.id)).take(30).toList();
  List<Resume> _places() {
    final l = [for (final e in _history.entries) if ((e.value as Map)['done'] != true) e]..sort((a, b) => ((b.value as Map)['when'] as int).compareTo((a.value as Map)['when'] as int));
    return [
      for (final e in l) if (_kept(e.key) case final i?) () {
        final m = e.value as Map, at = m['at'] as int, len = m['length'] as int, ep = m['episode'] as Map?;
        final left = max(1, (len - at) ~/ 60);
        return Resume(i, len == 0 ? 0 : (at / len).clamp(0, 1).toDouble(), ep == null ? '${spell(left)} left' : 'S${ep['season']} E${ep['number']}', ep == null ? null : Episode(id: ep['id'] as String, season: ep['season'] as int, number: ep['number'] as int, name: ep['name'] as String, picture: ep['picture'] as String? ?? '', part: len == 0 ? 0 : at / len), len == 0 ? 0 : left);
      }(),
    ];
  }

  @override
  void forget(Resume r) { _forgotten(r.item.id, _history.remove(r.item.id) as Map?); _keep(); notifyListeners(); }
  @override
  void clearHistory() { _cleared(); _history.clear(); _keep(); notifyListeners(); }
  @override
  String choice(String key, String standard) => (secrets.contains(key) ? _keys : _mine['choices'] as Map)[key] as String? ?? standard;
  @override
  void choose(String key, String value) { (secrets.contains(key) ? _keys : _mine['choices'] as Map)[key] = value; _keep(); if (_Setup._shaping.contains(key)) changed(); notifyListeners(); }

  // ---- lib/browse.dart: the pages for movies and shows, and history

  Item _shown(pages.CardOut c) => _with(_item(c.title), quality: c.quality, languages: c.languages);
  static int _of(Kind k) => k == Kind.movie ? 1 : 2;

  /// What was watched and saved of one kind, the last first.
  List<Item> _known(Kind kind) => {for (final i in [for (final b in history) b.item, ...list]) if (i.kind == kind) i.id: i}.values.toList();
  @override
  Future<List<Shelf>> shelves(Kind kind) async {
    final core = await _ready, seen = _known(kind), f = await pages.front(core: core, of: _of(kind), seen: [for (final i in seen) i.id]);
    List<Item> l(List<pages.CardOut> x) => [for (final c in x) _shown(c)];
    return [
      if (f.forYou.length > 2) Shelf('For you', note: 'Because you watched ${seen.first.name}', items: l(f.forYou)),
      if (f.apps.length > 1) Shelf('Streaming services', apps: [for (final a in f.apps) App(a.code, a.name, a.count, l(a.top))]),
      if (f.known.isNotEmpty) Shelf('Popular', items: l(f.known), ask: const Ask(all: true)),
      if (f.newest.isNotEmpty) Shelf('Added lately', items: l(f.newest), ask: const Ask(all: true, sort: 1)),
      if (f.rated.isNotEmpty) Shelf('Best rated', items: l(f.rated), ask: const Ask(all: true, sort: 3)),
      for (final g in f.genres) Shelf(g.name, items: l(g.cards), ask: Ask(all: true, kind: Group(g.code, g.name))),
    ];
  }

  @override
  Future<Choices> choices(Kind kind) async {
    final c = await pages.choices(core: await _ready, of: _of(kind));
    List<Group> l(List<GroupOut> x) => [for (final g in x) Group(g.code, g.name, g.count)];
    return Choices(kinds: l(c.genres), apps: l(c.apps), categories: l(c.categories), languages: l(c.languages));
  }

  @override
  Future<Pageful> page(Kind kind, Ask ask, {int from = 0, int count = 60}) async {
    final p = await pages.browse(core: await _ready, of: _of(kind), ask: pages.AskOut(codes: ask.codes, quality: ask.quality, year: ask.year, rating: ask.rating, order: const [4, 1, 2, 3, 5][ask.sort]), from: from, most: count);
    return Pageful([for (final c in p.cards) _shown(c)], p.count);
  }

  @override
  List<Been> get history {
    final l = [
      for (final e in _history.entries) if (_on(e.key)) if (_kept(e.key) case final i?) () {
        final m = e.value as Map, at = m['at'] as int, len = m['length'] as int, ep = m['episode'] as Map?, done = m['done'] == true;
        return Been(i, _at(m['when'] as int), part: done ? 1 : len == 0 ? 0 : (at / len).clamp(0, 1).toDouble(), done: done, left: len == 0 ? 0 : max(0, (len - at) ~/ 60),
          episode: ep == null ? null : Episode(id: ep['id'] as String, season: ep['season'] as int, number: ep['number'] as int, name: ep['name'] as String, picture: ep['picture'] as String? ?? ''));
      }(),
    ];
    return l..sort((a, b) => b.when.compareTo(a.when));
  }

  @override
  bool watchedAll(String id) => (_history[id] as Map?)?['done'] == true;
  @override
  void mark(Item item, bool done, {List<Episode> episodes = const []}) {
    _marked(item, done, episodes);
    final old = _history[item.id] as Map?;
    if (item.kind == Kind.movie || episodes.isEmpty) {
      if (done) { _history[item.id] = <String, dynamic>{..._cardOf(item), 'at': 0, 'length': 0, 'when': now.millisecondsSinceEpoch, 'version': old?['version'], 'parts': old?['parts'] ?? <String, dynamic>{}, 'done': true}; } else { _history.remove(item.id); }
      _keep(); notifyListeners();
      return;
    }
    final parts = <String, dynamic>{...?old?['parts'] as Map?}, last = episodes.last;
    for (final e in episodes) { done ? parts['${e.season}x${e.number}'] = 1 : parts.remove('${e.season}x${e.number}'); }
    if (!done && old == null) return;
    // What comes after the last of them is next.
    _history[item.id] = <String, dynamic>{..._cardOf(item), 'at': 0, 'length': 0, 'when': now.millisecondsSinceEpoch, ...?old?.cast<String, dynamic>(), 'parts': parts,
      if (done) ...{'at': 0, 'when': now.millisecondsSinceEpoch, 'done': true, 'episode': {'id': last.id, 'season': last.season, 'number': last.number, 'name': last.name, 'picture': last.picture}}};
    _keep(); notifyListeners();
    if (done) _next(item.id, last).ignore();
  }

  @override
  void forgetTitle(String id) { _forgotten(id, _history.remove(id) as Map?); _keep(); notifyListeners(); }
  @override
  void clearService(int service) { _cleared(service); _history.removeWhere((k, _) => k.startsWith('$service:')); _keep(); notifyListeners(); }

  // ---- playing

  Map<String, String> _headers(PlayOut p) => {'User-Agent': p.agent, if (p.referer.isNotEmpty) 'Referer': p.referer, for (final (k, v) in p.more?.headers ?? const <(String, String)>[]) k: v};
  /// Where Home has this channel for everybody. A browser gets everything by Home anyway, which then does the same by itself.
  Future<String?> _shared(String id) async {
    final l = id.split(':'), service = int.tryParse(l.first);
    return kIsWeb || !_hasHome || service == null || l.length < 3 ? null : Shares.at(this, _home, sidOf(service), l.sublist(2).join(':'));
  }
  @override
  Future<Playing> open({Item? item, Episode? episode, Channel? channel, Version? version, bool fromStart = false}) async {
    if (item != null) { if (await _downs?.play(item, episode: episode, version: version, fromStart: fromStart) case final p?) return p; }
    if (plans.instead(channel?.id ?? item!.id, channel: channel) case final p?) return p; // a recording has the connection
    if (channel != null && !plans.asking) _seen(channel);
    final core = await _ready;
    if (channel != null) {
      final (p, gain, by) = await (core.play(key: channel.id), _gain(channel.id), _shared(channel.id)).wait;
      served.watch();
      return Playing(by ?? p.url, title: channel.name, live: true, channel: channel, gain: gain, headers: by == null ? _headers(p) : const {}, more: by == null ? _extras(p, channel.id) : null);
    }
    final id = item!.id, h = _history[id] as Map?;
    final all = item.versions.isEmpty || item.versions.any((v) => v.name.isEmpty) ? _with(item, versions: await _versions(id)) : item;
    if (all.versions.isEmpty) throw StateError('This title is no longer there.');
    final v = all.versions.where((v) => v.id == version?.id).firstOrNull ?? all.versions.where((v) => v.id == '${h?['version'] ?? ''}'.split('~').first).firstOrNull ?? all.versions.first; // until 0.3.0 a smaller stream was a version of its own: "...~4000000"
    var e = episode;
    final where = h?['episode'] as Map?;
    bool last(int season, int number) => where?['season'] == season && where?['number'] == number;
    if (all.kind == Kind.show && e == null) { // goes on where it was, or begins
      final l = await _all(id), o = (h?['done'] == true ? null : l.where((x) => last(x.season, x.number)).firstOrNull) ?? l.firstOrNull;
      e = o == null ? throw StateError('Your service has no episodes of this show.') : _episode(id, o);
    }
    final from = fromStart || h == null || h['done'] == true || e != null && !last(e.season, e.number) ? Duration.zero : Duration(seconds: h['at'] as int);
    if (e == null) { final p = await core.play(key: v.id); served.watch(); return Playing(p.url, title: all.name, note: v.name, item: _with(all, seasons: all.seasons, times: p.more?.times ?? ''), version: v, from: from, headers: _headers(p), more: _extras(p, v.id)); }
    // Another version, or a new list, can have another number for the same episode.
    final l = await _all(v.id), o = (v.id == id ? l.where((x) => x.id == e!.id).firstOrNull : null) ?? l.where((x) => x.season == e!.season && x.number == e.number).firstOrNull;
    if (o == null) throw StateError('${v.name} does not have this episode.');
    final p = await core.playEpisode(key: v.id, episode: o.id);
    served.watch();
    if (p.more?.times case final t? when t.isNotEmpty) e = Episode(id: e.id, season: e.season, number: e.number, name: e.name, picture: e.picture, date: e.date, minutes: e.minutes, part: e.part, plot: e.plot, rating: e.rating, times: t);
    return Playing(p.url, title: '${e.number}. ${e.name}', note: [all.name, v.name].join(', '), item: all, episode: e, version: v, from: from, headers: _headers(p), more: _extras(p, v.id));
  }

  @override
  Future<Playing> inSize(Playing s, int bits) async {
    final key = s.version?.id, core = await _ready;
    if (key == null) return s;
    final to = bits > 0 ? '$key~$bits' : key, e = s.episode;
    // Another service can have another number for the same episode.
    final o = e == null ? null : (await _all(key)).where((x) => x.season == e.season && x.number == e.number).firstOrNull;
    if (e != null && o == null) return s;
    final p = await (o == null ? core.play(key: to) : core.playEpisode(key: to, episode: o.id));
    return Playing(p.url, title: s.title, note: s.note, from: s.from, item: s.item, episode: e, version: s.version, headers: _headers(p), more: _extras(p, key));
  }

  @override
  Future<Playing> replay(Channel channel, Programme programme) async {
    plans.instead(channel.id, channel: channel, again: true);
    final p = await (await _ready).playPast(key: channel.id, start: PlatformInt64Util.from(programme.start.millisecondsSinceEpoch), stop: PlatformInt64Util.from(programme.end.millisecondsSinceEpoch), other: false);
    return Playing(p.url, title: programme.name, note: channel.name, channel: channel, headers: _headers(p), gain: await _gain(channel.id));
  }
  Future<int> _gain(String channel) async { try { return await tv.liveGain(core: await _ready, key: channel); } catch (_) { return 0; } }

  @override
  Future<({int used, int of})?> counted(Playing s) async {
    final key = s.version?.id ?? s.item?.id ?? s.channel?.id;
    if (key == null) return null;
    try { final n = await _core.screens(key: key); return n.of > 0 || n.used > 0 ? (used: n.used, of: n.of) : null; } catch (_) { return null; }
  }

  @override
  void watched(Playing s, Duration at, Duration length) {
    if (looking) return;
    final i = s.item, e = s.episode;
    if (i == null) return plans.watched(s, at, length);
    if (length.inSeconds < 1) return;
    final part = at.inSeconds / length.inSeconds, done = part > .92, old = _history[i.id] as Map?;
    _tellPlaces(s, part);
    _downs?.watched(s, at.inSeconds, length.inSeconds, done);
    if (at.inSeconds < 20 && old == null) return;
    final parts = <String, dynamic>{...?old?['parts'] as Map?};
    if (e != null) parts['${e.season}x${e.number}'] = done ? 1 : part;
    _history[i.id] = <String, dynamic>{
      ..._cardOf(i), 'at': at.inSeconds, 'length': length.inSeconds, 'when': now.millisecondsSinceEpoch, 'version': s.version?.id, 'parts': parts, 'done': done,
      if (e != null) 'episode': {'id': e.id, 'season': e.season, 'number': e.number, 'name': e.name, 'picture': RealDowns._ours.hasMatch(e.picture) ? '' : e.picture},
    };
    _keep();
    notifyListeners();
    if (old == null) _newTitle(i.id);
    if (done && e != null) _next(i.id, e).ignore(); // the core still has the list from playing it
  }

  /// A finished episode makes way for the one after it.
  Future<void> _next(String show, Episode e) async {
    final n = (await _all(show)).where((x) => x.season > e.season || x.season == e.season && x.number > e.number).firstOrNull, h = _history[show] as Map?;
    if (n == null || h == null || (h['episode'] as Map?)?['id'] != e.id || h['done'] != true) return;
    final next = _episode(show, n);
    h..['at'] = 0..['length'] = n.seconds..['done'] = false..['episode'] = {'id': next.id, 'season': next.season, 'number': next.number, 'name': next.name, 'picture': next.picture};
    _keep();
    notifyListeners();
  }

  // ---- services

  @override
  void use(int service, bool on) {
    for (final s in _services) { if (s['id'] == service) s['on'] = on; }
    final told = _tell();
    _keep(); notifyListeners(); unawaited(told);
  }

  /// With its login, its lists, and what was watched and kept of it.
  @override
  void remove(int service) {
    _left(_services.where((s) => s['id'] == service).firstOrNull);
    _services.removeWhere((s) => s['id'] == service);
    for (final m in [...everybodys('saved'), ...everybodys('history')]) { m.removeWhere((k, _) => k.startsWith('$service:')); }
    _health.removeWhere((k, _) => k.startsWith('$service '));
    _counts.remove(service);
    _downs?.gone(service);
    final told = _tell();
    _keep(); notifyListeners(); unawaited(told);
  }

  @override
  SignIn? login(int service) {
    final s = _services.where((s) => s['id'] == service).firstOrNull;
    if (_Sources._sourceOf(s) case final o?) return SignIn.other(o);
    return s == null ? null : (s['playlist'] as String).isNotEmpty ? SignIn.playlist(s['playlist'] as String) : SignIn.xtream((s['addresses'] as List).cast(), s['user'] as String, s['password'] as String);
  }

  final _health = <String, Health>{};
  @override
  Future<List<Address>> addresses(int service) async {
    final l = [for (final a in await _core.checkAddresses(service: service)) Address(a.address, a.works ? Health.good : Health.bad, a.works ? a.ms : null)];
    for (final a in l) { _health['$service ${a.url}'] = a.health; }
    _quickest(service, l);
    notifyListeners();
    return l;
  }

  /// A login is only kept once its lists came. Until then, and when it fails or is stopped, everything is as it was.
  @override
  Stream<List<Step>> signIn(SignIn login, {int? service}) {
    if (login.other case final o?) return _signOther(o, service);
    final typed = login.playlist.isEmpty ? readLogin(addresses: login.addresses.join('\n'), user: login.user, password: login.password) : null;
    final s = <String, dynamic>{'addresses': typed?.addresses ?? const <String>[], 'user': typed?.user ?? '', 'password': typed?.password ?? '', 'playlist': login.playlist};
    // The same login once more is the same service.
    final old = _services.where((x) => service != null ? x['id'] == service : s.keys.every((k) => jsonEncode(x[k]) == jsonEncode(s[k]))).firstOrNull;
    final id = service ?? old?['id'] as int? ?? HomeSync.numberFor(kIsWeb ? HomeSync.sidOf(s)! : '', [for (final x in _services) x['id'] as int]), host = Uri.tryParse(typed?.addresses.firstOrNull ?? login.playlist)?.host ?? '';
    s.addAll({'id': id, 'name': old?['name'] ?? (host.isEmpty ? 'My TV' : host), 'on': true, 'sid': ?old?['sid'] ?? s['sid']});
    return _run(s, trying: true);
  }

  @override
  Stream<List<Step>> update(int service) => _run(_services.where((s) => s['id'] == service).firstOrNull);

  /// The services whose lists are on their way.
  final _running = <int>{};

  Stream<List<Step>> _run(Map<String, dynamic>? s, {bool trying = false}) {
    late final StreamController<List<Step>> out;
    final steps = <int, Step>{}, id = s?['id'] as int? ?? 0;
    var over = s == null, inside = false;
    Future<void> end() async {
      if (over) return;
      over = true;
      _running.remove(id);
      Loading.one.end(id);
      if (identical(_trying, s)) _trying = null;
      try { await (trying ? _tell() : _again()); } finally { if (!out.isClosed) unawaited(out.close()); }
      unawaited(_prepare());
    }
    // The lists are there: everything can be watched while the guide is still coming.
    Future<void> arrived() async {
      inside = true;
      if (steps[1]?.failed != true) s!['updated'] = now.millisecondsSinceEpoch;
      if (trying) {
        if (identical(_trying, s)) _trying = null;
        final l = _mine['services'] as List, at = _services.indexWhere((x) => x['id'] == id);
        at < 0 ? l.add(s!) : l[at] = s!;
      }
      _keep();
      await (trying ? _tell() : _again());
      final c = _counts[id];
      if (c != null) { s!['titles'] = c.channels + c.movies + c.shows; _keep(); }
      if (_Sources._isMedia(s)) unawaited(_fetchPlaces(s!, all: true));
    }
    out = StreamController(onListen: () async {
      if (over) return unawaited(out.close());
      _running.add(id);
      Loading.one.begin(id, s?['name'] as String? ?? '', had: [0, _counts[id]?.channels ?? 0, _counts[id]?.movies ?? 0, _counts[id]?.shows ?? 0, 0]);
      if (trying) { _trying = s; await _set(); } else { await _fetchFile(s!); }
      if (over) return;
      _core.ready(service: id);
      _core.refresh(service: id).listen((x) {
        if (over) return;
        Loading.one.step(id, x.step, count: x.count, done: x.done, failed: x.failed && x.step < 2, why: x.words);
        const names = ['Signing in', 'Channels', 'Movies', 'Shows', 'Guide'];
        final n = x.count > 0 ? _thousands(x.count) : '';
        steps[x.step] = Step(x.step == 0 && x.done ? 'Signed in' : names[x.step], done: x.done, failed: x.failed && x.step < 2, note: x.words.isNotEmpty ? x.words : x.done ? n : n.isEmpty ? '' : '$n so far');
        if (x.facts case final f?) {
          s!..['address'] = f.address..['zone'] = f.zone..['hls'] = f.hlsOnly..['ends'] = f.ends.toInt()..['screens'] = f.screens;
          _health['$id ${f.address}'] = Health.good;
        }
        if (x.step == 4 && !inside) unawaited(arrived());
        out.add(_stepsOf(s!, steps));
      }, onError: (Object e) { if (!over) out.addError(e); end(); }, onDone: end);
    }, onCancel: () {
      if (over || trying && inside) return null; // a sign-in screen that closes leaves the guide coming
      _core.stop(service: id);
      return end();
    });
    return out.stream;
  }

  static String _thousands(int n) => '$n'.replaceAllMapped(RegExp(r'\B(?=(\d{3})+$)'), (_) => ',');

  // ---- a new version

  Fresh? _fresh;
  @override
  Fresh? get fresh => _fresh;
  @override
  Future<void> install(void Function(double part) progress) async {
    final dir = await Directory.systemTemp.createTemp('lectusplay');
    await _releases!.install(await _releases.fetch(_fresh!, progress, dir));
  }

  @override
  void later() {
    choose('later', _fresh!.version);
    choose('laterUntil', '${now.add(const Duration(days: 1)).millisecondsSinceEpoch}');
    _fresh = null;
    notifyListeners();
  }
}
