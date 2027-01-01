// ignore_for_file: invalid_use_of_internal_member, implementation_imports
import 'dart:async';
import 'dart:convert';
import 'dart:js_interop';
import 'dart:math';
import 'dart:typed_data';

import 'package:crypto/crypto.dart';
import 'package:flutter/services.dart' show TextInput;
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show PlatformInt64, PlatformInt64Util;
import 'package:web/web.dart' as web;

import '../pin_hash.dart';
import '../portal.dart';
import '../rust/api/channels.dart';
import '../rust/api/discover.dart';
import '../rust/api/home.dart';
import '../rust/api/library.dart';
import '../rust/api/limits.dart';
import '../rust/api/sources.dart' hide linkId;
import '../tapes.dart' show Tapes;
import '../together.dart' show Rooms;
import 'far.g.dart';
import 'typed.dart';

part 'far_home.dart';

const _away = 'LectusPlay Home does not answer.';

/// What Home says about itself, and who is signed in in this browser.
class FarMe {
  const FarMe({this.id = '', this.name = 'LectusPlay Home', this.fresh = false, this.logins = false, this.device = '', this.who = '', this.admin = false});
  final String id, name;

  /// Nobody has an account there yet.
  final bool fresh, logins;

  /// This browser among the devices of the home; empty while nobody is signed in.
  final String device;

  /// Empty when the browser was let in for the whole home, as a TV.
  final String who;
  final bool admin;
  bool get inside => device.isNotEmpty;
}

/// The core for a browser: it has no lists and reaches no TV service, so Home answers in its place, over one line (apps/home/src/watch). Small things are worked out here.
class FarApi extends FarCalls {
  FarApi(this.me);
  final FarMe me;

  /// Who watches in this browser now. Null until the library is there.
  String? Function() who = () => null;

  /// Brings what changed to Home, before something is asked that needs it.
  Future<void> Function() bring = () async {};

  static Future<FarMe> look() async {
    final (_, h) = await _call('GET', '/v1/hello');
    final (code, m) = await _call('GET', '/web/me');
    final j = h as Map;
    String of(Object? v) => v is String ? v : '';
    final i = code == 200 && m is Map ? m : const {};
    return FarMe(id: of(j['id']), name: of(j['name']), fresh: j['new'] == true, logins: j['logins'] == true, device: of(i['id']), who: of(i['who']), admin: i['admin'] == true);
  }

  // ---- the line

  web.WebSocket? _line;
  bool _up = false, _over = false;
  int _last = 0, _tries = 0;
  Timer? _again;

  /// Questions without a last answer yet; they are asked again after a break.
  final _open = <int, _Question>{};

  /// What Home has to know again when the line was cut: it forgets it with the line.
  final _state = <String, List<Object?>>{};
  static const _kept = {'set_wants', 'set_off', 'home_be', 'home_try'};
  late final link = FarLink(this);

  @override
  Future<dynamic> ask(String what, List<Object?> args) {
    if (!me.inside) return Future.value(const <dynamic>[]); // nobody is signed in: there is nothing yet
    if (_kept.contains(what)) _state[what] = args;
    final q = _Question(what, args);
    _put(q);
    return q.done.future;
  }

  @override
  Stream<dynamic> hear(String what, List<Object?> args) {
    if (!me.inside) return const Stream.empty();
    late final StreamController<dynamic> out;
    int? n;
    out = StreamController(
      onListen: () {
        final q = _Question(what, args, out.add);
        n = _put(q);
        q.done.future.then((_) => out.close(), onError: (Object e) { out.addError(e); out.close(); });
      },
      onCancel: () { if (n != null) _open.remove(n); });
    return out.stream;
  }

  int _put(_Question q) {
    final n = ++_last;
    _open[n] = q;
    if (_up) { _send(n, q); } else { _connect(); q.waits(() { if (_open.remove(n) != null) q.done.completeError(q.error('away')); }); }
    return n;
  }

  void _send(int n, _Question q) { q.sent(); _line!.send(jsonEncode([n, q.what, ...q.args]).toJS); }

  void _connect() {
    if (_line != null || _over || !me.inside) return;
    final at = web.window.location, s = _line = web.WebSocket('${at.protocol == 'https:' ? 'wss' : 'ws'}://${at.host}/web/line');
    s.onopen = ((web.Event _) => unawaited(_opened())).toJS;
    s.onmessage = ((web.MessageEvent e) => _came(jsonDecode((e.data as JSString).toDart) as List)).toJS;
    s.onclose = ((web.CloseEvent _) => _closed()).toJS;
  }

  Future<void> _opened() async {
    // First what it has to know, then the questions.
    final again = <Future<Object?>>[];
    for (final MapEntry(key: what, value: args) in _state.entries) {
      final n = ++_last, q = _open[n] = _Question(what, args);
      _send(n, q);
      again.add(q.done.future.then<Object?>((x) => x, onError: (_) => null));
    }
    final line = _line;
    await Future.wait(again);
    if (!identical(line, _line)) return;
    _up = true; _tries = 0;
    link.heard(news: true, away: false);
    for (final MapEntry(key: n, value: q) in _open.entries.toList()) { if (!q.asked) _send(n, q); }
  }

  void _closed() {
    _line = null; _up = false;
    if (_over) return;
    for (final MapEntry(key: n, value: q) in _open.entries.toList()) {
      if (_state.containsKey(q.what) && q.asked) { _open.remove(n); q.done.complete(null); continue; } // it is told anew
      q.asked = false;
      q.waits(() { if (_open.remove(n) != null) q.done.completeError(q.error('away')); });
    }
    link.heard(away: true);
    _again?.cancel();
    _again = Timer(Duration(seconds: min(15, 1 << _tries++)), () async {
      // Was it let go meanwhile?
      try { final (code, m) = await _call('GET', '/web/me'); if (code == 200 && m is Map && m['id'] == null) return gone(); } on NoHome { return _closed(); }
      _connect();
    });
  }

  /// This browser is no longer signed in: everything begins anew.
  void gone() { _over = true; Kept.clear(); web.window.location.reload(); }

  void _came(List<dynamic> l) {
    switch (l) {
      case ['news', final num _, final List<dynamic> asks]: link.heard(news: true, away: false, asks: [for (final a in asks) FarLink.guest(a as Map)]);
      case ['came', final List<dynamic> l]: link.heard(came: [for (final c in l) if (c is Map) CameOut(name: '${c['name']}', kind: '${c['kind']}')]);
      case ['library', final num n]: link.heard(shelf: n.toInt());
      case ['together', final Map<dynamic, dynamic> view]: Rooms.pushed.add(view);
      case ['recordings', final num n, _]: Tapes.news.add(n.toInt());
      case ['gone']: gone();
      case [final int n, final int how, final x]:
        final q = _open[n];
        if (how == 2) { q?.say?.call(x); return; }
        _open.remove(n);
        if (q == null || q.done.isCompleted) return;
        how == 0 ? q.done.complete(x) : q.done.completeError(q.error('$x'));
    }
  }

  // ---- the core: what a browser says another way, or has no use for

  @override
  Future<void> crateApiLibraryInitApp() async {}
  @override
  Future<Core> crateApiLibraryCoreOpen({required String dir}) async => FarCore();
  @override
  Future<HomeLink> crateApiHomeHomeLinkOpen({required String file}) async => link;
  @override
  Future<Outside> crateApiDiscoverOutsideOpen({required String dir, required String standIn}) async => FarOutside();
  @override
  Door crateApiSourcesDoorOpen({required DeviceIn d}) => FarDoor();
  /// These two are asked for at the start, when perhaps nobody is signed in: then there are no rules, and nothing is hidden.
  @override
  Future<HiddenOut> crateApiChannelsLiveHidden({required Core core}) async => me.inside ? await super.crateApiChannelsLiveHidden(core: core) : const HiddenOut(channels: [], groups: []);
  @override
  Future<bool> crateApiChannelsLiveRules({required Core core, required String who, required bool byName, required List<SidIn> sids, required List<RuleIn> records}) async => me.inside && await super.crateApiChannelsLiveRules(core: core, who: who, byName: byName, sids: sids, records: records);
  @override
  void crateApiSourcesDoorStop({required Door that}) => unawaited(ask('door_stop', const []).catchError((_) => null));
  @override
  void crateApiLibraryCoreReady({required Core that, required int service}) {}
  @override
  void crateApiLibraryCoreStop({required Core that, required int service}) {}

  String? _was;
  /// Home knows the limits of everybody; it only has to know who watches.
  @override
  Future<void> crateApiLibraryCoreSetLimits({required Core that, LimitsIn? limits, required String who}) async {
    final now = this.who();
    if (now == null || now == _was) return;
    _was = now;
    await ask('home_be', [now]);
  }

  /// Home knows the services, too: it hears which are off here, and gets one that is new or has another login to try it out.
  @override
  Future<void> crateApiLibraryCoreSetServices({required Core that, required List<ServiceIn> all}) async {
    if (!me.inside) return;
    (String, String)? tries;
    for (final s in all) {
      final had = link.serviceOf(s.id), o = s.besides, kind = o == null ? s.playlist.isNotEmpty ? 'm3u' : 'xtream' : o.kind == 'home' ? 'folder' : o.kind;
      final now = <String, dynamic>{
        'addresses': s.addresses, 'user': s.user, 'pass': o?.token.isNotEmpty ?? false ? o!.token : s.password, 'url': s.playlist, 'type': kind,
        if (o != null && kind == 'link') 'links': [for (final l in o.links) {'live': l.live, 'name': l.name, 'url': l.url}], if (o != null && o.server.isNotEmpty) ...{'server': o.server, 'userId': o.userId},
      };
      if (had != null && now.entries.every((e) => jsonEncode(sorted(e.value)) == jsonEncode(sorted(had.$2[e.key] ?? (e.value is List ? const [] : ''))))) continue;
      final sid = had?.$1 ?? sidOf(switch (kind) {
        'm3u' => 'm3u\n${s.playlist}', 'xtream' => loginName(s.user, s.password, s.addresses), 'jellyfin' || 'emby' => 'jellyfin\n${o!.server}\n${o.userId}', 'plex' => 'plex\n${o!.server}\n${o.userId}', 'folder' => 'folder\n${me.id}', _ => 'link',
      });
      tries = (sid, jsonEncode({'who': ?who(), ...?had?.$2, 'name': s.name, ...now}..remove('n')));
    }
    if (tries != null) { await ask('home_try', [tries.$1, tries.$2]); } else if (_state['home_try'] case final l? when l.first != '') { await ask('home_try', const ['']); }
    final off = [for (final s in all) if (!s.on_) s.id];
    if (_state.containsKey('set_off') || off.isNotEmpty) await ask('set_off', [off]);
  }

  @override
  Future<int> crateApiLibraryCoreRefreshGuide({required Core that, required int service}) async { await bring(); return super.crateApiLibraryCoreRefreshGuide(that: that, service: service); }

  // What comes from outside is made by Home, once for everybody.
  @override
  bool crateApiDiscoverOutsideMade({required Outside that, required int hours}) => true;
  @override
  bool crateApiDiscoverOutsideFirstMade({required Outside that, required int hours}) => true;
  @override
  Future<void> crateApiDiscoverOutsideMake({required Outside that, required Core core, required bool outside}) async {}
  @override
  Future<void> crateApiDiscoverOutsideMakeFirst({required Outside that, required Core core, required bool outside}) async {}
  @override
  Future<bool> crateApiDiscoverOutsideFetch({required Outside that, required Core core}) async => false;
  @override
  Future<bool> crateApiDiscoverOutsideAges({required Outside that, required Core core, required bool ask}) async => false;
  @override
  Future<void> crateApiDiscoverOutsideForget({required Outside that, required String who}) async {}
  @override
  Future<String?> crateApiDiscoverOutsideCheckTmdb({required Outside that, required String key}) async => null;
  @override
  void crateApiDiscoverOutsideSetKeys({required Outside that, required String tmdb, required String omdb, required String trakt}) {}
  @override
  void crateApiDiscoverOutsideSetRegion({required Outside that, required String to}) {}

  @override
  String crateApiSourcesHomeId() => me.id;
  @override
  String crateApiSourcesHomeName() => me.name;
  @override
  Future<bool> crateApiSourcesIsFolder({required String path}) async => false;
  @override
  Future<bool> crateApiSourcesLookAgain({required Core core, required int service}) async => false;
  @override
  Future<int> crateApiSourcesLookIntoPlaylist({required String path}) async => throw 'A browser cannot read a playlist file.';
  /// Home has the key of a media server, and signs out there.
  @override
  Future<void> crateApiSourcesLeave({required OtherIn service, required String address}) async {}
  @override
  String crateApiSourcesSid({required String of}) => sidOf(of);
  @override
  String crateApiHomeServiceSid({required String of}) => sidOf(of);
  @override
  String crateApiSourcesLinkId({required String url}) => linkId(url);
  @override
  bool crateApiSourcesIsChannel({required String url}) => isChannelAt(url);
  @override
  TypedLogin crateApiLibraryReadLogin({required String addresses, required String user, required String password}) => typedLogin(addresses, user, password);
  @override
  Future<void> crateApiLibraryWritePrivate({required String path, required String text}) async => Kept.write(jsonDecode(text) as Map<String, dynamic>);

  // ---- LectusPlay Home itself

  @override
  Future<FoundHome> crateApiHomeHomeAt({required String address}) async { final m = await look(); return FoundHome(address: address, id: m.id, name: m.name, new_: m.fresh, logins: m.logins); }
  @override
  HomeHereOut crateApiHomeHomeHereState() => const HomeHereOut(on_: false, address: '');
  @override
  String crateApiHomeHomeHereKey() => '';
  @override
  bool crateApiHomeNearAddress({required String at}) => false;
  @override
  String? crateApiHomeTypedAddress({required String typed}) => typed.trim().isEmpty ? null : typed.trim();
  @override
  Future<LoginKept> crateApiHomeMakeLogin({required String name, required String password}) => FarLink.made(name, password);
  @override
  List<bool> crateApiHomeQr({required String text}) => link.squares[text] ?? const [];
  @override
  Future<String?> crateApiHomePinHash({required String pin, required String salt}) async => hashPin(pin, salt: salt)['hash'];

  @override
  dynamic noSuchMethod(Invocation invocation) => throw UnsupportedError('A browser has no ${invocation.memberName}');
}

class _Question {
  _Question(this.what, this.args, [this.say]);
  final String what;
  final List<Object?> args;
  final void Function(dynamic)? say;
  final done = Completer<dynamic>();
  bool asked = false;
  Timer? _wait;

  void sent() { asked = true; _wait?.cancel(); _wait = null; }
  /// Home is away: nobody waits for ever.
  void waits(void Function() over) => _wait ??= Timer(const Duration(seconds: 20), over);
  Object error(String why) => const {'home_ask', 'home_set_admin'}.contains(what) ? NoHome(code: why, words: why.contains(' ') ? why : '') : what.startsWith('home_') ? FarLink.no(why) : why == 'away' ? _away : why;
}

/// What stays in this browser: choices, who watched last, which services are off, and what was searched. All that is Home's comes from there each time.
abstract final class Kept {
  static const _at = 'lectusplay', _device = 'lectusplay.device';

  static Map<String, dynamic> read() {
    try { return jsonDecode(web.window.localStorage.getItem(_at) ?? '{}') as Map<String, dynamic>; } catch (_) { return {}; }
  }

  static void write(Map<String, dynamic> file) {
    final own = (file['own'] as Map?)?.cast<String, dynamic>() ?? const {}, off = [for (final s in file['services'] as List? ?? const []) if ((s as Map)['on'] == false) s['id']];
    final keys = {for (final MapEntry(:key, :value) in ((file['keys'] as Map?) ?? const {}).entries) if ('$key'.startsWith('trakt.')) key: value};
    Map<String, dynamic> mine(Map<dynamic, dynamic> m) => {for (final k in const ['searches', 'region']) if (m[k] case final List l when l.isNotEmpty) k: l};
    _set(jsonEncode({
      'choices': file['choices'], 'who': ?file['who'], 'hidden': ?file['hidden'], if (keys.isNotEmpty) 'keys': keys, if (off.isNotEmpty) 'off': off, ...mine(file),
      if (own.isNotEmpty) 'own': {for (final MapEntry(:key, :value) in own.entries) if (mine(value as Map) case final m when m.isNotEmpty) key: m},
    }));
  }

  static void choose(String key, String value) { final m = read(); m['choices'] = {...?m['choices'] as Map?, key: value}; _set(jsonEncode(m)); }
  static void _set(String text) { try { web.window.localStorage.setItem(_at, text); } catch (_) { /* full, or not allowed: then it is asked again next time */ } }
  static void clear() { try { web.window.localStorage..removeItem(_at)..removeItem('$_at.waiting'); } catch (_) {} }

  /// Records that did not get to Home before the page was closed, of this sign-in only.
  static Map<String, dynamic> waiting(String device) {
    try { final m = jsonDecode(web.window.localStorage.getItem('$_at.waiting') ?? '{}') as Map; return m['of'] == device ? (m['set'] as Map).cast<String, dynamic>() : {}; } catch (_) { return {}; }
  }
  static void keepWaiting(String device, Map<String, dynamic> set) {
    try { set.isEmpty ? web.window.localStorage.removeItem('$_at.waiting') : web.window.localStorage.setItem('$_at.waiting', jsonEncode({'of': device, 'set': set})); } catch (_) { /* full, or not allowed */ }
  }

  /// What this window of the browser remembers: true from the second time on. [forget] is for what counts once.
  static bool seen(String what, {bool forget = false}) {
    final s = web.window.sessionStorage, had = s.getItem('$_at.$what') != null;
    try { forget ? s.removeItem('$_at.$what') : s.setItem('$_at.$what', '1'); } catch (_) {}
    return had;
  }

  /// The number of this browser among the devices of the home.
  static String device() {
    final had = web.window.localStorage.getItem(_device) ?? '';
    if (RegExp(r'^[0-9a-f]{16}$').hasMatch(had)) return had;
    final r = Random.secure(), id = [for (var i = 0; i < 8; i++) r.nextInt(256).toRadixString(16).padLeft(2, '0')].join();
    try { web.window.localStorage.setItem(_device, id); } catch (_) {}
    return id;
  }
}

/// One question to Home that needs no line: the status and the answer.
Future<(int, Object?)> _call(String method, String path, {String token = '', Object? body}) async {
  try {
    final r = await web.window.fetch(path.toJS, web.RequestInit(method: method, headers: {if (token.isNotEmpty) 'Authorization': 'Bearer $token'}.jsify() as web.HeadersInit, body: body == null ? null : (body is String ? body : jsonEncode(body)).toJS)).toDart;
    final t = (await r.text().toDart).toDart;
    Object? j;
    try { j = jsonDecode(t); } on FormatException { /* no answer of Home */ }
    return (r.status, j);
  } catch (_) { throw FarLink.no('away'); }
}

/// A file from Home, or from a place outside that lets browsers in.
Future<List<int>> fetchBytes(String url, {Map<String, String> headers = const {}, Object? body}) async {
  final r = await web.window.fetch(url.toJS, web.RequestInit(method: body == null ? 'GET' : 'POST', headers: {...headers, if (body != null) 'Content-Type': 'application/json'}.jsify() as web.HeadersInit, body: body == null ? null : jsonEncode(body).toJS)).toDart;
  if (!r.ok) throw StateError('${r.status}');
  return (await r.arrayBuffer().toDart).toDart.asUint8List();
}

/// Home gives it as a file, so the page stays.
Future<bool> loadFile(String url, String name) async { web.window.location.href = url; return true; }

/// A piece of a file for Home.
Future<(int, Object?)> putBytes(String url, Uint8List piece) async {
  final r = await web.window.fetch(url.toJS, web.RequestInit(method: 'PUT', body: piece.toJS)).toDart, t = (await r.text().toDart).toDart;
  Object? j;
  try { j = jsonDecode(t); } on FormatException { /* no answer of Home */ }
  return (r.status, j);
}

/// Another tab, which learns nothing of this one.
Future<bool> openTab(String url) async {
  final u = Uri.tryParse(url);
  if (u == null || u.scheme != 'https' && u.scheme != 'http') return false;
  web.window.open('$u', '_blank', 'noopener,noreferrer');
  return true;
}
