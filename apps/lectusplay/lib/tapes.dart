import 'dart:async';

import 'package:flutter/foundation.dart';

import 'data.dart';
import 'home_sync.dart';
import 'limits.dart';
import 'thing.dart';

/// What LectusPlay Home records (docs/home.md, "Recordings"), for whoever watches here. Where no Home does it, the app records by itself (record.dart).

typedef TapeMap = Map<String, dynamic>;
String _s(Object? v) => v is String ? v.trim() : '';
int _n(Object? v) => v is num && v.isFinite ? v.toInt() : 0;
DateTime _t(Object? v) => DateTime.fromMillisecondsSinceEpoch(_n(v));
List<TapeMap> _l(Object? v) => v is List ? [for (final x in v) if (x is Map) x.cast<String, dynamic>()] : const [];

/// Something recorded, something planned, or the rule of a series.
class Tape {
  Tape(TapeMap m)
    : id = _s(m['id']), rule = _s(m['rule']), kind = _s(m['kind']), state = _s(m['state']), will = _s(m['will']), sub = _s(m['sub']), sid = _s(m['sid']), channel = _s(m['channel']), name = _s(m['name']),
      title = _s(m['title']).isEmpty ? _s(m['name']) : _s(m['title']), head = _s(m['head']), words = _s(m['words']), item = _s(m['item']), mine = m['mine'] == true, keep = m['keep'] == true, onlyNew = m['only_new'] == true, anyChannel = m['any_channel'] == true,
      start = _t(m['start']), stop = _t(m['stop']), bytes = _n(m['bytes']), length = Duration(seconds: _n(m['seconds'])), missing = _n(m['missing']), count = _n(m['keep']), before = m['before'] is num ? _n(m['before']) : null, after = m['after'] is num ? _n(m['after']) : null,
      others = [for (final x in (m['clash'] is Map ? (m['clash'] as Map)['others'] as List? : null) ?? const []) '$x'], again = [for (final x in _l(m['clash'] is Map ? (m['clash'] as Map)['again'] : null)) Tape(x)];
  final String id, rule, kind, state, will, title, sub, sid, channel, name, head, words, item;
  final DateTime start, stop;
  final Duration length;
  final int bytes, missing;

  /// Changed by its sheet at once, before Home has answered.
  bool keep, onlyNew, anyChannel;
  int count;

  /// Minutes, or null for what the settings say.
  int? before, after;

  /// Whoever watches here may change it.
  final bool mine;

  /// When too many are wanted at once: the others, and other times of the same programme.
  final List<String> others;
  final List<Tape> again;
  bool get now => state == 'now';
  bool get lost => will == 'lost';
  bool get failed => state == 'failed';
}

/// What Home records in a minute, on a service whose screens are all taken.
class Need {
  const Need(this.id, this.sid, this.words);
  final String id, sid, words;
}

class Tapes extends ChangeNotifier {
  /// Another number: something about recordings changed. A browser hears it on its line, a device while it waits for news.
  static final news = StreamController<int>.broadcast(sync: true);
  StreamSubscription<int>? _hears;

  Library? _lib;
  Homes? _home;
  String _for = '';

  List<Tape> done = const [], planned = const [], series = const [];
  List<Need> needs = const [];
  int used = 0, limit = 0, free = 0;

  /// Whether the Home of this device records. It stays so while Home is away: then it says that, and nothing is recorded here in silence.
  bool get on => _lib != null && _home!.joined && _lib!.choice('tapes', '') == _home!.address;
  bool get may => on && switch (_lib) { final Limits l => l.mayRecord, _ => true };

  /// The first time, and whenever somebody else watches or Home is another one.
  void look(Library lib, Homes home) {
    _hears ??= news.stream.listen((_) => load().catchError((_) {}));
    if (!identical(home, _home)) { _home?.removeListener(_again); _home = home..addListener(_again); }
    if (!identical(lib, _lib)) { _lib?.removeListener(_again); _lib = lib..addListener(_again); }
    _again();
  }
  void _again() {
    final now = _home!.joined ? '${_lib!.me.id} ${_home!.address}' : '';
    if (now == _for) return;
    _for = now;
    _take(const {});
    if (now.isNotEmpty) load().catchError((_) {});
  }
  @visibleForTesting
  void forget() { _hears?.cancel(); _hears = null; _home?.removeListener(_again); _lib?.removeListener(_again); _home = null; _lib = null; _for = ''; _take(const {}); }

  // In a browser Home knows itself who watches there.
  String _way(String path) => kIsWeb ? '/v1/recordings$path' : Uri(path: '/v1/recordings$path', queryParameters: {'userId': _lib!.me.id}).toString();

  Future<void> load() async {
    final home = _home, lib = _lib, who = _for;
    if (home == null || lib == null || !home.joined) return;
    try {
      final a = await home.request('GET', _way(''));
      if (who != _for) return;
      if (lib.choice('tapes', '') != home.address) lib.choose('tapes', home.address);
      _take(a is Map ? a.cast<String, dynamic>() : const {});
    } on NoHome catch (e) {
      if (e.code == 'path' && who == _for) { if (lib.choice('tapes', '').isNotEmpty) lib.choose('tapes', ''); _take(const {}); return; }
      rethrow;
    }
  }
  void _take(TapeMap a) {
    final s = a['space'] is Map ? a['space'] as Map : const {};
    done = [for (final m in _l(a['recordings'])) Tape(m)]; planned = [for (final m in _l(a['planned'])) if (m['will'] != 'skip') Tape(m)]; series = [for (final m in _l(a['series'])) Tape(m)];
    needs = [for (final m in _l(a['needs'])) Need(_s(m['id']), _s(m['sid']), _s(m['words']))];
    used = _n(s['used']); limit = _n(s['limit']); free = (_n(s['free']) - _n(s['spare'])).clamp(0, 1 << 62);
    Future<void>.microtask(notifyListeners);                         // never while a page is being built
  }

  /// What is left for recordings: the disk's room, or what the admin allows.
  int get left => limit > 0 ? (limit - used).clamp(0, free) : free;

  /// Changes something, and reads what came of it.
  /// Several at once. What could not be deleted stays, and the reason comes after the others are gone.
  Future<void> deleteAll(Iterable<Tape> l) async {
    Object? wrong;
    for (final t in l.toList()) { try { await _home!.request('DELETE', _way('/${t.id}')); } catch (e) { wrong = e; } }
    try { await load(); } on NoHome { /* the news say it again */ }
    if (wrong != null) throw wrong;
  }

  Future<Object?> send(String method, String path, [Object? body]) async {
    final a = await _home!.request(method, _way(path), body);
    try { await load(); } on NoHome { /* the news say it again */ }
    return a;
  }

  Future<TapeMap> settings() async => (await _home!.request('GET', _way('/settings')) as Map).cast<String, dynamic>();

  static String words(Object e) => switch (e) {
    NoHome(code: 'record') => 'You may not record here.', NoHome(code: 'own') => 'Somebody else asked for this one.', NoHome(code: 'channel') => 'LectusPlay Home does not have this channel.',
    NoHome(code: 'over') => 'This one is over, and the service does not keep it.', NoHome(code: 'room') => 'There is no room left for it.', NoHome(code: 'folder') => 'LectusPlay Home may not write to that folder.',
    NoHome(code: 'path') => 'That is not there any more.', NoHome(:final words) => words, _ => 'That did not work.' };

  // ---- the channels of this device

  /// The channel as Home knows it: the service, and its number there. Null for one that only this device has.
  static (String, String)? Function(Library, Channel) known = _known;
  static (String, String)? _known(Library lib, Channel c) {
    final k = Thing.of(lib, channel: c)?.key ?? '', at = k.indexOf(':0:'), service = int.tryParse(c.id.split(':').first);
    return at < 1 || !lib.services.any((s) => s.id == service && (s.kind == 'xtream' || s.kind == 'm3u')) ? null : (k.substring(0, at), k.substring(at + 3));
  }

  /// Home can record this one, and whoever watches may.
  bool can(Channel c) => may && !_home!.off.contains('service') && known(_lib!, c) != null;
  bool _of(Tape t, Channel c) { final k = on ? known(_lib!, c) : null; return k != null && t.sid == k.$1 && t.channel == k.$2; }
  Tape? running(Channel c) => done.isEmpty ? null : done.where((t) => t.now && _of(t, c)).firstOrNull;

  /// What is recorded or planned of this programme.
  Tape? at(Channel c, Programme p) => done.where((t) => t.now && t.start.isBefore(p.end) && p.start.isBefore(t.stop) && _of(t, c)).firstOrNull
    ?? planned.where((t) => t.start.difference(p.start).inSeconds.abs() < 60 && _of(t, c)).firstOrNull;

  /// The channel something is recorded from, as whoever watches has it.
  Channel? channel(Tape t, Iterable<Channel> all) {
    final lib = _lib;
    if (lib is! Limits) return null;
    final ids = {for (final s in lib.services) if (lib.sidOf(s.id) == t.sid) ...['${s.id}:0:${t.channel}', t.channel]};
    return ids.isEmpty ? null : all.where((c) => ids.contains(c.id)).firstOrNull;
  }

  /// [kind] is `once`, `series` or `time`; [week] the days of the week for a time, 1 for Monday, 2 for Tuesday, 4 for Wednesday. What does not fit comes back, for somebody to choose.
  Future<({String words, Tape? clash})> record(Channel c, {String kind = 'once', required String title, String about = '', required DateTime start, required DateTime stop, int week = 0}) async {
    final k = known(_lib!, c)!, now = _lib!.now;
    final a = await send('POST', '', {'kind': kind, 'week': week, 'sid': k.$1, 'channel': k.$2, 'start': start.millisecondsSinceEpoch, 'stop': stop.millisecondsSinceEpoch, 'title': title, 'about': about});
    final l = [for (final m in _l(a is Map ? a['planned'] : null)) Tape(m)], first = l.firstOrNull;
    final clash = l.where((t) => t.lost && t.mine && (kind == 'series' ? t.start.difference(now).inDays < 7 : t == first)).firstOrNull;
    return (clash: clash == null ? null : planned.where((t) => t.id == clash.id).firstOrNull ?? clash, words: kind == 'series' ? 'New episodes of $title will be recorded' : !stop.isAfter(now) ? '$title will be fetched from the service' : !start.isAfter(now) ? 'Recording $title' : '$title will be recorded');
  }

  /// Not this one: a running one ends, one of a series is left out, and one that stands alone is forgotten.
  Future<void> undo(Tape t) => t.now ? send('POST', '/stop/${t.id}', const <String, Object>{}) : series.any((r) => r.id == t.rule) ? send('POST', '/skip/${t.id}', const {'skip': true}) : send('DELETE', '/rule/${t.rule}');
  Tape? ruleOf(Tape t) => series.where((r) => r.id == t.rule).firstOrNull;

  final _said = <String>{};

  /// What needs the screen that plays [id] here, until somebody has chosen.
  Need? need(String id) {
    final lib = _lib, service = int.tryParse(id.split(':').first);
    if (needs.isEmpty || lib is! Limits || service == null || !lib.services.any((s) => s.id == service)) return null;
    final sid = lib.sidOf(service);
    return needs.where((n) => n.sid == sid && n.words.isNotEmpty && !_said.contains(n.id)).firstOrNull;
  }
  /// It is recorded, because nothing plays here any more; or it is left out.
  Future<void> chose(Need n, {required bool record}) async { _said.add(n.id); notifyListeners(); if (!record) await send('POST', '/skip/${n.id}', const {'skip': true}); }

  // ---- watching

  /// From the library of Home, so that its place, its sounds and its adverts are those of the film or the episode.
  Future<Playing> open(Tape t) async {
    final lib = _lib!, home = lib.services.where((s) => s.kind == 'home').firstOrNull, id = t.item.replaceAll('-', '');
    if (home == null) throw StateError('The library of LectusPlay Home is not on this device.');
    final short = id.length > 16 ? id.substring(0, 16) : id;
    Future<Item?> find(String key) async { try { return await lib.item(key); } catch (_) { return null; } }
    if (await find('${home.id}:1:$short') case final i?) return lib.open(item: i);
    Future<TapeMap> about(String id) async => (await _home!.request('GET', Uri(path: '/media/Items/$id', queryParameters: {'userId': lib.me.id}).toString()) as Map).cast<String, dynamic>();
    final m = await about(id), of = _s(m['SeriesId']);
    if (of.isNotEmpty) {
      final show = await about(of), own = _s(show['LectusId']), its = of.replaceAll('-', '');
      if (await find('${home.id}:2:${own.isNotEmpty ? own : its.substring(0, its.length > 16 ? 16 : its.length)}') case final i?) {
        final e = (await lib.episodes(i, _n(m['ParentIndexNumber']))).where((e) => e.id == short || e.number == _n(m['IndexNumber'])).firstOrNull;
        if (e != null) return lib.open(item: i, episode: e);
      }
    }
    throw StateError('It is not in your lists yet. Try again in a minute.');
  }
}

/// The recordings of Home, for the whole app.
final tapes = Tapes();
