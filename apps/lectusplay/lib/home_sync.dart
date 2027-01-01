import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math';

import 'package:flutter/foundation.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show PlatformInt64Util;

import 'data.dart';
import 'portal.dart';
import 'faces.dart';
import 'home.dart';
import 'people.dart' show adminElsewhere;
import 'rust/api/home.dart';
import 'rust/api/library.dart' show Core;
import 'tapes.dart' show Tapes;

export 'rust/api/home.dart' show AskedOut, CameOut, FoundHome, GuestOut, HomeCodeOut, HomeDeviceOut, Looking, NoHome;

/// In a test: nobody is looked for on the network, as the real Home of whoever runs it may be there.
final bool alone = !kIsWeb && Platform.environment.containsKey('FLUTTER_TEST');

/// LectusPlay Home as the screens see it (lib/screens/devices.dart). [HomeSync] is the real one.
abstract class Homes extends ChangeNotifier implements Logins {
  static const usualPort = 18333;

  /// What may take part, and what it is called.
  static const kinds = [('seen', 'Progress and history', 'history'), ('list', 'My list and favourites', 'heart'), ('service', 'TV services and their passwords', 'server'), ('set', 'Settings', 'gear')];

  bool get joined;

  /// Another device let this one go.
  bool get removed;
  String get name;
  String get address;

  /// Home does not answer at the moment.
  bool get away;
  bool get busy;
  DateTime? get same;

  /// The admin watches on this device now: only they let devices in and change what is kept together.
  bool get admin;

  /// Changes that Home does not have yet.
  int get waiting;
  Set<String> get off;

  /// Those who want in now, the first first.
  List<GuestOut> get guests;

  Stream<Looking> find();
  void stopFinding();

  /// The address of the one home there can be, while it has no account: then the first one is made there, and needs a password. Only a browser that a home sent the app to has it.
  String? get fresh => null;

  /// What answers there.
  Future<FoundHome> at(String address);

  /// With the digits of a code, the key of a QR code, or neither when nobody has joined yet: then an [account] that is kept here goes there too. Everything is here when it is done, except long lists.
  Future<void> join(String address, {String code = '', String key = ''});

  /// Asks to be let in; then [letIn] waits for the answer, and joins.
  Future<AskedOut> ask(String address);
  Future<void> letIn(AskedOut asked);
  void stopAsking();

  Future<HomeCodeOut> code();
  Future<List<HomeDeviceOut>> devices();
  Future<void> letGo(String id);
  Future<GuestOut> guest(String ask);
  Future<void> answer(GuestOut guest, bool ok);
  void takesPart(String what, bool on);

  /// The squares of a QR code, row after row, true for dark ones.
  List<bool> squares(String link);

  /// Another device has just joined. Never this one, and never one that was here before.
  Stream<CameOut> get came => _arrived.stream;
  final _arrived = StreamController<CameOut>.broadcast(sync: true);
  void arrived(CameOut c) => _arrived.add(c);

  /// The app is in front, or no longer. With [listens] it goes on hearing of new devices for a while, as long as the system lets it.
  void front(bool on, {bool listens = false}) {}

  /// The page may be gone in a moment: what waits goes now.
  void hurry() {}

  /// Everything now; it says why when it does not work.
  Future<void> sync();

  /// Any call of docs/home.md, such as `request('GET', '/v1/care/disks')`, on a device and in a browser. Gives the answer as it was read; what Home refuses is a [NoHome] with its short word as the code, and words that can be shown.
  Future<dynamic> request(String method, String path, [Object? body]);

  /// How an address of Home begins just now, for files that need no token.
  Future<String> base();

  /// Tries another address: it counts only when it proves to be this very Home, and is kept then. In a browser nothing can be tried.
  Future<void> prove(String address);

  static const _refused = {
    'own': 'Only an admin may do this.', 'path': 'Your LectusPlay Home cannot do this. It needs the newest one, on a computer.', 'limit': 'Somebody with limits cannot do this.', 'last': 'Somebody has to stay admin.', 'many': 'That was too often. Wait a moment.',
    'kind': 'This cannot be shared.', 'busy': 'LectusPlay Home is busy. Try again in a minute.', 'copy': 'This copy is not there any more.', 'ticket': 'That took too long. Begin again.', 'address': 'This is no address with https.', 'proxy': 'This is no address of your network.',
    'key': 'TMDB does not know this key.', 'item': 'This title is not there any more.',
    'disk': 'The disk of LectusPlay Home is full or cannot be written.', 'away': 'LectusPlay Home does not answer.',
  };
  static NoHome refusal(Object? answer) {
    final m = answer is Map ? answer : const {}, why = '${m['why'] ?? 'failed'}', words = '${m['words'] ?? ''}';
    return NoHome(code: why, words: words.isNotEmpty ? words : why.contains(' ') ? why : _refused[why] ?? 'LectusPlay Home could not do that.');
  }
  Future<void> leave();
}

/// A library that a Home can keep together with others.
abstract interface class HomeHost {
  Homes get home;

  /// The person's file as it is in memory: services, people, saved, history, recent, own, choices.
  Map<String, dynamic> get homeFile;
  DateTime get now;

  /// The core once it knows the services.
  Future<Core> get homeCore;

  /// Something came from another device: writes the file and tells the screens. [services]: the core gets them anew, and lists that are missing are fetched.
  /// [people]: also people, or what the admin set for them.
  void homeCame({required bool services, required bool people});
  void remove(int service);

  /// The library of this Home has this number now.
  void homeFilms(int number);

  /// A finished episode makes way for the one after it.
  Future<void> homeNext(String who, String show);
}

/// One that also keeps what was made of the channels.
abstract interface class RuleHost {
  /// Other records about channels came: they are in the file already.
  void homeRules();
}

/// Turns the person's file into the records of docs/home.md and back. Changes are found by comparing, so nothing else in the app has to know about it.
/// Each record remembers its place here, a key such as "3:1:4711", and a sign: what it looked like there the last time.
class HomeSync extends Homes {
  HomeSync._(this._host, this._link);
  final HomeHost _host;
  final HomeLink _link;

  static Future<HomeSync> open(HomeHost host, String file) async {
    final h = HomeSync._(host, await HomeLink.open(file: file));
    h._state = h._link.state();
    if (h.joined) { for (final r in await h._link.records()) { h._take(r); } await h._older(); } else { host.homeFile.remove('home'); }
    return h;
  }

  /// Records about channels that an app before this one kept without using them.
  Future<void> _older() async {
    final l = [for (final r in _records.values) if (_channels.contains(r.what) && r.value != null && r.place.isEmpty) r], all = (_file['channels'] ??= <String, dynamic>{}) as Map;
    for (final r in l) { all[r.key] = r.value; _put(r, r.key); r.sign = jsonEncode(r.value); }
    if (l.isNotEmpty) await _link.placed(all: [for (final r in l) PlacedIn(key: r.key, place: r.place, sign: r.sign)]);
  }

  late HomeState _state;
  final _records = <String, _Record>{};

  /// The keys of the records that are at one place, by "what|who|place".
  final _at = <String, Set<String>>{};
  bool _away = false, _front = false;
  int _busy = 0;

  /// What comes from Home is no change of this device.
  bool _coming = false;

  @override
  bool get joined => _state.joined;
  @override
  bool get removed => _state.removed;
  @override
  String get name => _state.name;
  @override
  String get address => _state.address;
  @override
  bool get away => _away;
  @override
  bool get busy => _busy > 0;
  @override
  DateTime? get same => switch (_state.same.toInt()) { 0 => null, final t => DateTime.fromMillisecondsSinceEpoch(t) };
  /// This device in `used|<who>|<date>|<device>`; it has one before it joins, too.
  String get device => _state.device;

  /// The names of the services for limits and records, by their number here. A folder of this device has none.
  Map<int, String> get sids => {for (final MapEntry(:key, :value) in _names().entries) int.parse(key): value};
  @override
  bool get admin { final who = '${_file['who'] ?? _people.first['id']}'; return adminOf(_people) == who || !adminElsewhere && (_file['rules'] as List? ?? const []).contains(who); }

  @override
  Future<dynamic> request(String method, String path, [Object? body]) async {
    final a = await _link.plain(method: method, path: path, body: body == null ? '' : jsonEncode(body));
    Object? j;
    try { j = jsonDecode(a.body); } on FormatException { /* no answer of Home */ }
    return a.code == 200 || a.code == 204 ? j : throw Homes.refusal(j);
  }
  @override
  Future<String> base() => _link.base();
  String _base = '';

  /// A picture of Home without the address this device knows it by, for the others (docs/home.md); and with the one of today, for this one.
  static final _homes = RegExp(r'^https?://[^/]+/media/(?=Items/)');
  static String pictureOut(Object? url) => '${url ?? ''}'.replaceFirst(_homes, 'home:/');
  String pictureHere(String url) {
    final p = pictureOut(url);
    return !p.startsWith('home:/') ? url : '${_base.isNotEmpty ? _base : address.contains('://') ? address : 'http://$address'}/media/${p.substring(6)}';
  }
  bool _ofHome(String key) => _services.any((s) => key.startsWith('${s['id']}:') && (s['other'] as Map?)?['kind'] == 'home');
  @override
  Future<void> prove(String address) => _link.also(address: address);

  /// Who the admin is among rows with `id` and perhaps `admin`: nobody marked is '0', of several the smallest counts.
  static String adminOf(List<Map<String, dynamic>> people) {
    if (adminElsewhere) return '';
    int n(String id) => int.tryParse(id) ?? 1 << 40;
    final all = [for (final p in people) '${p['id']}']..sort((a, b) => n(a).compareTo(n(b))), marked = {for (final p in people) if (p['admin'] == true) '${p['id']}'};
    return all.where(marked.contains).firstOrNull ?? all.firstOrNull ?? '0';
  }
  @override
  int get waiting => _state.waiting;
  @override
  Set<String> get off => _state.off.toSet();

  /// The number for a service that is new here. In a browser it is that of Home, whose lists it uses: the beginning of its name (apps/home/src/watch/allowed.rs).
  static int numberFor(String sid, Iterable<int> had) {
    if (!kIsWeb) return had.fold<int>(0, max) + 1;
    var n = max(1, int.tryParse(sid.length < 4 ? '' : sid.substring(0, 4), radix: 16) ?? 1);
    while (had.contains(n)) { n = n == 0xffff ? 1 : n + 1; }
    return n;
  }

  /// The home that sent the app to this browser, while it has no account.
  static String? freshAt;
  @override
  String? get fresh => joined ? null : freshAt;

  // ---- finding and joining

  static String get deviceName {
    if (kIsWeb) return 'Browser'; // where nothing may ask for the Platform
    if (Platform.isIOS) return _small ? 'iPhone' : 'iPad';
    if (Platform.isAndroid) return _small ? 'Android phone' : 'Android tablet';
    final n = Platform.localHostname.split('.').first.replaceAll(RegExp('[-_]+'), ' ').trim();
    return n.isEmpty || n == 'localhost' ? 'Computer' : n;
  }

  static String get deviceKind => kIsWeb ? 'browser' : Platform.isIOS || Platform.isAndroid ? _small ? 'phone' : 'tablet' : 'computer';
  static bool get _small {
    final v = PlatformDispatcher.instance.views.firstOrNull;
    return v == null || v.physicalSize.shortestSide / v.devicePixelRatio < 600;
  }

  @override
  Stream<Looking> find() async* {
    if (kIsWeb || alone) return; // its home is the one it came from
    final own = <String>[];
    try {
      for (final n in await NetworkInterface.list(type: InternetAddressType.IPv4)) { own.addAll(n.addresses.map((a) => a.address)); }
    } catch (_) { /* then it can still be typed */ }
    // Containers and virtual machines have networks of their own; those of the home come first.
    own.sort((a, b) => (a.startsWith('172.') ? 1 : 0) - (b.startsWith('172.') ? 1 : 0));
    yield* _link.find(own: own, port: Homes.usualPort);
  }

  @override
  void stopFinding() => _link.stopFinding();
  @override
  Future<FoundHome> at(String address) => homeAt(address: address);
  @override
  Future<void> join(String address, {String code = '', String key = ''}) => _working(() async {
    if (code.isEmpty && key.isEmpty && _logins[_boss['id']] != null) {
      // Not new: like any other device then.
      try { return await _setUp(address, _logins['${_boss['id']}']!); } on NoHome catch (e) { if (e.code != 'own') rethrow; }
    }
    await _link.join(address: address, code: code, key: code.isEmpty && key.isEmpty ? HomeHere.one.keyFor(address) : key, name: deviceName, kind: deviceKind);
    await _joined();
  });
  @override
  Future<AskedOut> ask(String address) => _link.askIn(address: address, name: deviceName, kind: deviceKind);
  @override
  Future<void> letIn(AskedOut asked) async { await _link.letIn(asked: asked); await _working(_joined); }
  @override
  void stopAsking() => _link.stopAsking();

  Future<void> _joined() async {
    _records.clear(); _at.clear();
    _host.homeFile..remove('home')..remove('rules');
    _state = _link.state();
    _away = false;
    try { await sync(); } on NoHome { /* it is joined, and comes as soon as Home answers */ }
    _listen();
  }

  @override
  Future<String> login(String address, String name, String password) => _working(() async {
    final who = await _link.login(address: address, name: name, password: password, device: deviceName, kind: deviceKind);
    _as = who;
    await _joined();
    return who;
  });

  /// The person who signed in, until this device knows them.
  String? _as;
  void _become() {
    final who = _as, host = _host;
    if (who == null || !_people.any((p) => '${p['id']}' == who)) return;
    _as = null;
    if (host is Library) (host as Library).become(who);
  }

  // ---- the names and passwords of a device without a home: "logins" of the person's file has {name, salt, rounds, stored} by person, as docs/home.md has it, beside the PINs

  Map<String, Map<String, dynamic>> get _logins => (_file['logins'] as Map?)?.cast<String, Map<String, dynamic>>() ?? const {};
  Map<String, dynamic> get _boss { final id = adminOf(_people); return _people.firstWhere((p) => '${p['id']}' == id); }
  static LoginKept _kept(Map<String, dynamic> l) => LoginKept(name: '${l['name']}', salt: '${l['salt']}', rounds: (l['rounds'] as num).toInt(), stored: '${l['stored']}');
  void _keepLogins(Map<String, Map<String, dynamic>> all) {
    all.isEmpty ? _file.remove('logins') : _file['logins'] = <String, dynamic>{...all};
    _came(services: false);
    notifyListeners();
  }

  @override
  String? get account => joined ? null : _logins['${_boss['id']}']?['name'] as String?;
  @override
  Future<void> setUp(String address, String name, String password) => _working(() async {
    final l = await makeLogin(name: name, password: password);
    await _setUp(address, {'name': l.name, 'salt': l.salt, 'rounds': l.rounds, 'stored': l.stored});
  });

  Future<void> _setUp(String address, Map<String, dynamic> login) async {
    final p = Person(id: '${_boss['id']}', name: '', face: '${_boss['face'] ?? ''}', color: '${_boss['color'] ?? ''}');
    await _link.setUp(address: address, login: _kept(login), who: p.id, face: faceOf(p), color: colorOf(p), device: deviceName, kind: deviceKind);
    _keepLogins({..._logins}..remove(p.id));
    await _joined();
  }

  /// After the first sync with a home: the passwords of people it did not know go there, those of the others give way to what it has.
  Future<void> _bringLogins() async {
    if (_logins.isEmpty) return;
    final there = {for (final l in await _link.logins()) l.who}, left = {..._logins};
    for (final MapEntry(key: who, value: l) in _logins.entries) {
      if (!there.contains(who) && _people.any((p) => '${p['id']}' == who)) {
        // Somebody else has the name, or only the admin may: it is given up. What else goes wrong is tried again with the next sync.
        try { await _link.putLogin(who: who, login: _kept(l)); } on NoHome catch (e) { if (e.code != 'name' && e.code != 'own') continue; }
      }
      left.remove(who);
    }
    _keepLogins(left);
  }

  @override
  Future<List<LoginName>> logins() async => joined ? [for (final l in await _link.logins()) LoginName(l.who, l.name)] : [for (final l in _logins.entries) LoginName(l.key, '${l.value['name']}')];
  @override
  Future<void> setLogin(String who, String name, String password) async {
    if (joined) return _link.setLogin(who: who, name: name, password: password);
    String same(Object? n) => '$n'.trim().toLowerCase();
    if (_logins.entries.any((l) => l.key != who && same(l.value['name']) == same(name))) throw const NoHome(code: 'name', words: 'Somebody else signs in with this name.');
    final l = await makeLogin(name: name, password: password);
    _keepLogins({..._logins, who: {'name': l.name, 'salt': l.salt, 'rounds': l.rounds, 'stored': l.stored}});
  }
  @override
  Future<void> removeLogin(String who) async => joined ? await _link.removeLogin(who: who) : _keepLogins({..._logins}..remove(who));
  @override
  Future<HomeCodeOut> code() => _link.code();
  @override
  Future<List<HomeDeviceOut>> devices() async => (await _link.devices())..sort((a, b) => a.this_ != b.this_ ? (a.this_ ? -1 : 1) : b.seen.compareTo(a.seen));
  @override
  Future<void> letGo(String id) => _link.letGo(id: id);
  @override
  Future<GuestOut> guest(String ask) => _link.asked(ask: ask);
  @override
  Future<void> answer(GuestOut guest, bool ok) async {
    try { await _link.answer(ask: guest.ask, ok: ok); } finally { guests = [...guests.where((g) => g.ask != guest.ask)]; notifyListeners(); }
  }

  @override
  Future<void> leave() => _working(() async { await _link.leave(); _gone(); });

  void _gone() {
    _link.quiet();
    _state = _link.state();
    _records.clear(); _at.clear();
    guests = const [];
    _away = false;
    _as = null;
    _host.homeFile.remove('rules'); // who else is an admin is only known there
    if (_host.homeFile.remove('home') != null) _came(services: false);
    notifyListeners();
  }

  @override
  void takesPart(String what, bool on) => unawaited(_one(() async {
    await _link.takesPart(what: what, on_: on);
    _state = _link.state();
    _begun.remove(what);
    if (!on) { for (final r in [..._records.values.where((r) => r.kind == what)]) { _put(r, null); _records.remove(r.key); } }
    notifyListeners();
  }).then((_) => sync()).catchError((_) {}));

  Future<T> _working<T>(Future<T> Function() f) async {
    _busy++; notifyListeners();
    try { return await f(); } finally { _busy--; notifyListeners(); }
  }

  void _came({required bool services, bool people = false}) { _coming = true; try { _host.homeCame(services: services, people: people); } finally { _coming = false; } }

  // ---- when

  @override
  List<GuestOut> guests = const [];
  StreamSubscription<LiveOut>? _live;
  Timer? _soon;
  DateTime? _looked;
  int _lost = 0;

  @override
  List<bool> squares(String link) => qr(text: link);

  @override
  void front(bool on, {bool listens = false}) {
    _rest?.cancel(); _rest = null;
    if (on) { _front = true; _listen(); if (joined) sync().catchError((_) {}); return; }
    // A phone that is the home stays awake anyway. Any other rests after ten minutes, if it was not put to sleep before.
    if (listens && joined) { _rest = Timer(const Duration(minutes: 10), () { if (!HomeHere.one.on) _quiet(); }); } else { _quiet(); }
    hurry();
  }
  Timer? _rest;
  void _quiet() { _front = false; _live?.cancel(); _live = null; _link.quiet(); }

  @override
  void hurry() { if (_soon != null) { _soon!.cancel(); _soon = null; sync().catchError((_) {}); } }

  void _listen() {
    if (!_front || !joined) return;
    _live?.cancel();
    _live = _link.live().listen((l) {
      if (l.gone) return _gone();
      if (l.away != _away || !listEquals([for (final g in l.asks) g.ask], [for (final g in guests) g.ask])) { _away = l.away; guests = l.asks; notifyListeners(); }
      l.came.forEach(arrived);
      if (l.news) sync().catchError((_) {});
      if (l.shelf.toInt() case final n when n != 0) _host.homeFilms(n);
      if (l.taped.toInt() case final n when n != 0) Tapes.news.add(n);
      if (!l.away) { _lost = 0; } else if (++_lost == 3) { unawaited(_seek()); }
    });
  }

  /// Home may have another address now.
  Future<void> _seek() async {
    if (_looked != null && _host.now.difference(_looked!).inMinutes < 10) return;
    _looked = _host.now;
    try { await for (final l in find()) { if (l.found case final f?) { await _link.also(address: f.address); _link.stopFinding(); break; } } } catch (_) { /* not at home */ }
    if (_front && joined) _listen();
  }

  /// The person's file changed. What changed goes to Home within two seconds.
  void changed() {
    if (_coming || !joined || _soon != null) return;
    _soon = Timer(const Duration(milliseconds: 400), () { _soon = null; sync().catchError((_) {}); });
  }

  /// The lists of the services are there, or others than before: titles that were not found before may be now.
  void listsCame() { if (joined) unawaited(_one(() async { final l = [for (final r in _records.values) if (r.value != null && r.place.isEmpty && r.title != null) r]; if (l.isNotEmpty) await _bring(l); }).catchError((_) {})); }

  Future<void> _last = Future.value();
  Future<T> _one<T>(Future<T> Function() f) { final r = _last.then((_) => f()); _last = r.then((_) {}, onError: (_) {}); return r; }

  @override
  Future<void> sync() => _one(() async {
    if (!joined) return;
    try {
      // The first time everything of Home comes first, so that what is there already is known before anything goes there.
      final fresh = [for (final k in _parts) if (!_begun.contains(k)) k];
      if (fresh.isEmpty) await _tell(const {});
      for (var i = 0; i < 3; i++) {
        final came = await _link.sync_();
        if (i == 0 && fresh.contains('person')) {
          // Whom Home knows already signs in as Home has it.
          final known = {for (final r in came) if (r.key.startsWith('person|') && r.value != null) r.key.substring(7)};
          if (_logins.keys.any(known.contains)) _keepLogins({..._logins}..removeWhere((who, _) => known.contains(who)));
        }
        await _bring([for (final r in came) _take(r)], fresh: fresh.toSet());
        _become();
        final again = await _tell(i == 0 ? fresh.toSet() : const {});
        if (i == 0 && fresh.isNotEmpty) { _begun.addAll(fresh); _came(services: false); }
        if (!again) break;
      }
      await _bringLogins();
      _away = false;
      if (!kIsWeb) _base = await _link.base();
    } on NoHome catch (e) {
      _state = _link.state();
      if (e.code == 'gone') { _gone(); } else { _away = true; }
      rethrow;
    } finally { _state = _link.state(); notifyListeners(); }
  });

  Iterable<String> get _parts => ['person', 'service', 'seen', 'list', 'set'].where((k) => !_state.off.contains(k));

  /// The kinds of record that this device has already brought together with those of Home.
  List<dynamic> get _begun => ((_host.homeFile['home'] ??= <String, dynamic>{'begun': <dynamic>[]}) as Map)['begun'] as List<dynamic>;

  // ---- the records

  _Record _take(RecordOut r) {
    final x = _records[r.key] ??= _Record(r.key);
    x..time = r.time.toInt()..text = r.value..sign = r.sign;
    if (x.place != r.place) _put(x, r.place);
    return x;
  }

  void _put(_Record r, String? place) {
    if (r.place.isNotEmpty) _at['${r.what}|${r.who}|${r.place}']?.remove(r.key);
    r.place = place ?? '';
    if (r.place.isNotEmpty) (_at['${r.what}|${r.who}|${r.place}'] ??= {}).add(r.key);
  }

  List<_Record> _of(String what, String who, String place) => [for (final k in _at['$what|$who|$place'] ?? const <String>{}) _records[k]!];

  // ---- the person's file

  Map<String, dynamic> get _file => _host.homeFile;
  List<Map<String, dynamic>> get _services => (_file['services'] as List).cast();
  List<Map<String, dynamic>> get _people => (_file['people'] as List?)?.cast() ?? const [{'id': '0', 'name': 'Me', 'kids': false}];
  Map<String, dynamic>? _own(String who, String name, {bool make = false}) {
    Map? m = _file;
    if (who != '0') m = make ? ((_file['own'] ??= <String, dynamic>{}) as Map).putIfAbsent(who, () => <String, dynamic>{}) as Map : (_file['own'] as Map?)?[who] as Map?;
    if (make) m![name] ??= <String, dynamic>{};
    return m?[name] as Map<String, dynamic>?;
  }

  static bool _nobody(Map<String, dynamic> p) => '${p['id']}' == '0' && p['name'] == 'Me' && '${p['face'] ?? ''}${p['color'] ?? ''}'.isEmpty && p['kids'] != true;

  /// Somebody as a record. A picture or colour nobody chose is left out, so that it never takes away one that was chosen elsewhere.
  static Map<String, dynamic> _whoOf(Map<String, dynamic> p) => {for (final k in const ['color', 'face']) if ('${p[k] ?? ''}'.isNotEmpty) k: p[k], if (p['admin'] is bool) 'admin': p['admin'], 'kids': p['kids'] == true, 'name': p['name']};

  static final _links = serviceSid(of: 'link');

  /// What a service of the person's file is called on every device; worked out once and kept with it. Null for a folder or file of this device, which has no record.
  static String? sidOf(Map<String, dynamic> s) {
    if (_typeOf(s) == null) return null;
    final sid = (s['sid'] ??= serviceSid(of: _nameOf(s))) as String;
    return sid == 'link' ? _links : sid;
  }

  /// The names of the services of this device on every device. A folder or file of this device means nothing elsewhere.
  Map<String, String> _names() {
    final m = <String, String>{};
    for (final s in _services) {
      if (sidOf(s) case final sid?) m['${s['id']}'] = sid;
    }
    return m;
  }

  static Map<String, dynamic>? _other(Map<String, dynamic> s) => (s['other'] as Map?)?.cast<String, dynamic>();

  /// What a service is called in a record; null for one that stays on this device, such as a folder of it.
  static String? _typeOf(Map<String, dynamic> s) => switch (_other(s)?['kind']) {
    null => (s['playlist'] as String? ?? '').isNotEmpty ? 'm3u' : (s['addresses'] as List? ?? const []).isEmpty ? null : 'xtream',
    'home' => 'folder',
    final String k when const {'plex', 'jellyfin', 'emby', 'link'}.contains(k) => k,
    _ => null,
  };

  /// What the name of a service is worked out from, once.
  static String _nameOf(Map<String, dynamic> s) => switch (_typeOf(s)) {
    'm3u' => 'm3u\n${s['playlist']}',
    'xtream' => loginName('${s['user']}', '${s['password']}', s['addresses'] as List? ?? const []),
    _ => 'link', // the others have it since they were added
  };

  static Map<String, dynamic> _service(Map<String, dynamic> s) {
    final o = _other(s);
    return {
      'addresses': s['addresses'] ?? const <String>[], 'guide': s['guide'] ?? '', 'links': ?o?['links'], 'name': s['name'], 'pass': o?['token'] ?? s['password'] ?? '',
      if (o?['server'] case final String x) 'server': x, 'type': _typeOf(s), 'url': s['playlist'] ?? '', 'user': s['user'] ?? '', if (o?['userId'] case final String x) 'userId': x, if (s['who'] case final String x) 'who': x,
    };
  }

  /// The other way round, onto what this device knows of it already. False for a kind this app cannot take.
  static bool _serviceFrom(Map<String, dynamic> v, Map<String, dynamic> to) {
    final type = v['type'], media = const {'plex', 'jellyfin', 'emby'}.contains(type);
    if (!const {'xtream', 'm3u', 'plex', 'jellyfin', 'emby', 'folder', 'link'}.contains(type)) return false;
    String of(String k) => '${v[k] ?? ''}';
    final was = to['addresses'] as List?, now = [for (final a in v['addresses'] as List? ?? const []) '$a'];
    // The one that worked last on this device stays the first to be asked.
    if (was != null && now.isNotEmpty && !now.contains(to['address'])) to.remove('address');
    to..['addresses'] = now..['name'] = of('name')..['user'] = of('user')..['password'] = media ? '' : of('pass')..['playlist'] = type == 'm3u' ? of('url') : '';
    if (of('guide').isNotEmpty) to['guide'] = of('guide');
    if (media) { to..['other'] = {...?to['other'] as Map?, 'kind': type, 'server': of('server'), 'userId': of('userId'), 'token': of('pass')}..['who'] = of('who').isEmpty ? '0' : of('who'); if (to['address'] == null && now.isNotEmpty) to['address'] = now.first; }
    if (type == 'link') to['other'] = {'kind': 'link', 'links': [for (final l in v['links'] as List? ?? const []) if (l is Map) l]};
    if (type == 'folder') to['other'] = {'kind': 'home'};
    return true;
  }

  /// Settings that mean the same everywhere.
  static const _settings = ['language', 'subtitles', 'chorder'];

  /// "3:1:4711" with the name of its service for others in place of the 3; null when the service has no name for others.
  static String? _title(String key, Map<String, String> names) { final at = key.indexOf(':'), s = at < 0 ? null : names[key.substring(0, at)]; return s == null ? null : s + key.substring(at); }

  static String _signOf(Map h) { final e = h['episode'] as Map?; return '${h['when']}/${h['at']}/${h['length']}/${h['done']}/${h['version']}${e == null ? '' : '/${e['season']}x${e['number']}'}'; }

  // ---- from here to Home

  /// Finds what changed on this device, and keeps it for Home. [before]: kinds that this device brings for the first time. True when there is something to bring.
  Future<bool> _tell(Set<String> before) async {
    final names = _names(), on = _parts.toSet(), out = <ChangeIn>[], placed = <PlacedIn>[], core = await _host.homeCore, first = before.contains('seen');
    void say(String key, String place, String sign, Map<String, dynamic>? v, {int time = 0, bool old = false}) =>
      out.add(ChangeIn(key: key, time: PlatformInt64Util.from(time), value: v == null ? null : jsonEncode(v), place: v == null ? '' : place, sign: sign, before: old));
    void move(_Record r, String place, String sign) { _put(r, place); r.sign = sign; placed.add(PlacedIn(key: r.key, place: place, sign: sign)); }

    final people = {for (final p in _people) '${p['id']}': p}, ids = {for (final s in _services) '${s['id']}'};
    for (final MapEntry(key: id, value: p) in people.entries) {
      final r = _records['person|$id'];
      if (r?.value case final had? when _file['people'] != null) { for (final k in const ['color', 'face']) { if ('${p[k] ?? ''}'.isEmpty && '${had[k] ?? ''}'.isNotEmpty) p[k] = '${had[k]}'; } if (p['admin'] == null && had['admin'] is bool) p['admin'] = had['admin']; }
      final v = _whoOf(p), sign = jsonEncode(v);
      if (r?.sign != sign && !(r?.value == null && _nobody(p) && p['admin'] != true)) say('person|$id', id, sign, v);
    }
    for (final who in people.keys) {
      void one(String key, String place, Object? v) { if (v is Map && v.isNotEmpty) { final s = _sorted(v), sign = jsonEncode(s); if (_records[key]?.sign != sign) say(key, place, sign, s); } }
      one('limit|$who', who, _in('limits', who));
      one('pin|$who', who, _in('pins', who));
      for (final MapEntry(key: date, value: m) in [...?_in('used', who)?.entries]) { if (_young(date, 6)) one('used|$who|$date|$device', '$date/$device', {'min': ?(m as Map)[device]}); }
      for (final MapEntry(key: date, value: m) in [...?_in('more', who)?.entries]) { if (_young(date, 6)) one('more|$who|$date', date, {'min': m}); }
    }
    if (on.contains('service')) {
      for (final s in _services) {
        final sid = names['${s['id']}'];
        if (sid == null) continue;
        final v = _service(s), sign = jsonEncode(v);
        if (_records['service|$sid']?.sign != sign) say('service|$sid', '${s['id']}', sign, {...v, 'on': s['on'] == true});
      }
    }
    if (on.contains('set')) {
      for (final k in _settings) { if ((_file['choices'] as Map)[k] case final String v when _records['set|$k']?.sign != v) say('set|$k', k, v, {'v': v}); }
    }

    for (final who in people.keys) {
      if (on.contains('list')) {
        for (final MapEntry(key: at, value: card) in [...?_own(who, 'saved')?.entries]) {
          if (_of('list', who, at).any((r) => r.value != null)) continue;
          final t = _title(at, names);
          if (t == null) continue;
          var c = card as Map;
          if (c['name'] == null) { final x = await core.title(key: at); c = {'name': x?.name, 'poster': x?.picture, 'year': x?.year}; }
          say('list|$who|$t', at, '1', {'icon': _ofHome(at) ? pictureOut(c['poster']) : c['poster'] ?? '', 'name': c['name'] ?? '', 'year': c['year'] ?? 0});
        }
        for (final MapEntry(key: id, value: b) in [...?_own(who, 'bells')?.entries]) {
          if ((b as Map)['seen'] != true && _records['bell|$who|$id']?.value == null) say('bell|$who|$id', id, '1', {'date': b['date'] ?? '', 'name': b['name'] ?? ''});
        }
      }
      if (!on.contains('seen')) continue;
      for (final MapEntry(key: at, value: x) in [...?_own(who, 'history')?.entries]) {
        final h = x as Map, t = _title(at, names);
        if (t == null || h['name'] == null) continue;
        final all = _of('seen', who, at)..sort((a, b) => b.time.compareTo(a.time)), when = h['when'] as int? ?? 0;
        final card = {'icon': _ofHome(at) ? pictureOut(h['poster']) : h['poster'] ?? '', 'name': h['name'], 'year': h['year'] ?? 0, 'ver': _title('${h['version'] ?? at}', names) ?? t}, sign = _signOf(h);
        final ep = h['episode'] as Map?, done = h['done'] == true;
        if (h['kind'] != Kind.show.index) {
          if (all.firstOrNull?.sign != sign) say(all.firstOrNull?.key ?? 'seen|$who|$t', at, sign, {...card, 'done': done, 'len': h['length'], 'pos': h['at']}, time: when, old: first);
          continue;
        }
        final known = <String, _Record>{};
        for (final r in all) { known.putIfAbsent(r.episode, () => r); }
        final now = ep == null ? '' : '${ep['season']}x${ep['number']}', parts = (h['parts'] as Map?) ?? const {};
        if (ep != null && (done || (h['at'] as int) > 0) && known[now]?.sign != sign) {
          say(known[now]?.key ?? 'seen|$who|$t|$now', at, sign, {...card, 'done': done, 'ep': '${ep['id']}', 'len': h['length'], 'pos': h['at'], 'show': t, 'sub': ep['name'] ?? ''}, time: when, old: first);
        }
        for (final MapEntry(key: e, value: part) in parts.entries) {
          final r = known[e];
          // How far an episode was that is not the last one is only known by its record.
          if (e == now && (done || (h['at'] as int) > 0) || (part as num) < 1 || r?.value?['done'] == true) continue;
          say(r?.key ?? 'seen|$who|$t|$e', at, '1', {'ep': '', 'len': 0, 'pos': 0, 'sub': '', ...card, 'show': t, ...?r?.value, 'done': true}, time: when, old: first);
        }
        for (final r in known.values) { if (r.value != null && r.episode != now && !parts.containsKey(r.episode)) say(r.key, '', '', null); }
      }
      if ((who == '0' ? _file : (_file['own'] as Map?)?[who] as Map?)?['recent'] case final List l when l.isNotEmpty) {
        final at = l.first as String, t = _title(at, names);
        if (t != null && _records['last|$who']?.sign != at) say('last|$who', at, at, {'name': (await core.title(key: at))?.name ?? '', 'title': t}, old: first, time: first ? 1 : 0);
      }
    }

    // What was made of the channels has its keys already; each is its own place.
    final rules = _file['channels'] as Map? ?? const {};
    for (final MapEntry(key: k as String, :value) in rules.entries) {
      final r = _records[k], sign = jsonEncode(value);
      if (r?.sign != sign && !k.contains('|-') && on.contains(_Record(k).kind)) say(k, k, sign, (value as Map).cast());
    }

    // What is no longer here.
    for (final r in [..._records.values]) {
      if (r.place.isEmpty || r.value == null) continue;
      if (r.what == 'person') { if (!people.containsKey(r.place)) say(r.key, '', '', null); continue; }
      if (r.what == 'service') { if (!ids.contains(r.place)) say(r.key, '', '', null); continue; }
      if (r.what == 'limit' || r.what == 'pin') { if (_in('${r.what}s', r.who)?.isNotEmpty != true || !people.containsKey(r.who)) say(r.key, '', '', null); continue; }
      if (_channels.contains(r.what)) { if (!rules.containsKey(r.key)) say(r.key, '', '', null); continue; }
      if (r.what == 'more') { if (_young(r.place, 6) && people.containsKey(r.who) && _in('more', r.who)?[r.place] == null) say(r.key, '', '', null); continue; }
      if (r.what == 'bell') { final own = _own(r.who, 'bells'), b = own == null ? null : own[r.place]; if (!people.containsKey(r.who) || b is! Map || b['seen'] == true) say(r.key, '', '', null); continue; }
      if (r.what != 'seen' && r.what != 'list') continue;
      if (!people.containsKey(r.who)) { say(r.key, '', '', null); continue; }
      final own = _own(r.who, r.what == 'seen' ? 'history' : 'saved') ?? const {};
      if (own.containsKey(r.place)) continue;
      // Its service left this device: the record stays at home.
      if (!ids.contains(r.place.split(':').first)) { move(r, '', ''); continue; }
      // After an update another version can stand for the title (Real._follow).
      final to = await core.head(key: r.place);
      if (to != null && to.key != r.place && own.containsKey(to.key)) { move(r, to.key, r.sign); continue; }
      say(r.key, '', '', null);
    }
    if (placed.isNotEmpty) await _link.placed(all: placed);
    if (out.isEmpty) return false;
    for (final r in await _link.put(all: out)) { _take(r); }
    return true;
  }

  // ---- from Home to here

  Future<void> _bring(List<_Record> came, {Set<String> fresh = const {}}) async {
    if (came.isEmpty) return;
    var services = false;
    final placed = <_Record>{}, removed = <int>[], known = {for (final p in _people) '${p['id']}'};

    // People first, then services, then the rest.
    for (final r in came) {
      if (r.what == 'person') { _person(r, fresh.contains('person')); placed.add(r); }
    }
    // Who else is an admin (docs/home.md, "Admin").
    if (came.any((r) => r.what == 'rule')) { _file['rules'] = <dynamic>[for (final r in _records.values) if (r.what == 'rule' && r.value != null) r.who]; }
    // What the admin set. For somebody who is not here yet it waits until they come.
    final here_ = {for (final p in _people) '${p['id']}'}, more = [for (final r in _records.values) if (r.value != null && _set.contains(r.what) && here_.contains(r.who) && !known.contains(r.who)) r];
    for (final r in {...came.where((r) => _set.contains(r.what)), ...more}) {
      if (here_.contains(r.who)) { _limit(r, fresh.contains('person')); placed.add(r); }
    }
    for (final r in came.where((r) => r.what == 'service')) {
      final names = _names(), n = names.entries.where((e) => e.value == r.sid).firstOrNull?.key, here = n == null ? null : _services.firstWhere((s) => '${s['id']}' == n), v = r.value;
      if (v == null) {
        if (here != null && !fresh.contains('service')) removed.add(here['id'] as int);
        _put(r, '');
      } else {
        final to = here ?? <String, dynamic>{'id': v['n'] as int? ?? numberFor(r.sid, [for (final x in _services) x['id'] as int]), 'on': v['on'] != false, 'sid': r.sid == _links ? 'link' : r.sid}, was = jsonEncode(to);
        if (!_serviceFrom(v, to)) continue;
        if (here == null) (_file['services'] as List).add(to);
        services |= here == null || jsonEncode(to) != was;
        _put(r, '${to['id']}');
        r.sign = jsonEncode(_service(to));
      }
      placed.add(r);
    }
    for (final r in came.where((r) => r.what == 'set')) {
      if (r.value?['v'] case final String v when _settings.contains(r.who)) { (_file['choices'] as Map)[r.who] = v; _put(r, r.who); r.sign = v; placed.add(r); }
    }

    for (final r in came.where((r) => r.what == 'bell')) {
      if (!_people.any((p) => '${p['id']}' == r.who)) continue;
      final id = r.key.substring(r.key.lastIndexOf('|') + 1), own = _own(r.who, 'bells', make: true)!, b = own[id] as Map?, v = r.value;
      // One that came stays among the new films for a while, but is no news any more.
      if (v != null) { own[id] ??= <String, dynamic>{'name': '${v['name'] ?? ''}', 'date': '${v['date'] ?? ''}'}; } else if (!fresh.contains('list')) { b?['key'] == null ? own.remove(id) : b!['seen'] = true; }
      _put(r, v == null ? '' : id);
      r.sign = v == null ? '' : '1';
      placed.add(r);
    }

    var rules = false;
    for (final r in came.where((r) => _channels.contains(r.what))) {
      final all = (_file['channels'] ??= <String, dynamic>{}) as Map, v = r.value;
      if (v != null) { all[r.key] = v; } else if (!fresh.contains(r.kind)) { all.remove(r.key); }
      _put(r, v == null ? '' : r.key);
      r.sign = v == null ? '' : jsonEncode(v);
      placed.add(r);
      rules = true;
    }
    if (rules) { if (_host case final RuleHost h) h.homeRules(); }

    // Where the titles are on this device.
    final ids = {for (final MapEntry(:key, :value) in _names().entries) value: key};
    String here(String? t) { final at = t?.indexOf(':') ?? -1, n = at < 0 ? null : ids[t!.substring(0, at)]; return n == null ? '' : n + t!.substring(at); }
    for (final r in came) { if (r.what == 'last') _put(r, ''); } // the same record, another channel
    final titles = [for (final r in came) if (r.title != null) r], ask = [for (final r in titles) if (r.value != null && r.place.isEmpty) r], cards = <String, Map<String, dynamic>>{};
    if (ask.isNotEmpty) {
      final core = await _host.homeCore;
      final found = await homePlaces(core: core, all: [for (final r in ask) PlaceIn(key: here(r.title), version: here(r.value!['ver'] as String?), kind: r.kindOf, name: '${r.value!['name'] ?? ''}', year: (r.value!['year'] as num?)?.toInt() ?? 0)]);
      for (final (i, p) in found.indexed) {
        if (p == null) continue;
        _put(ask[i], p.title.key);
        cards[p.title.key] = p.title.kind == 0 ? <String, dynamic>{} : {'kind': p.title.kind == 2 ? Kind.show.index : Kind.movie.index, 'name': p.title.name, 'poster': p.title.picture, 'wide': '', 'year': p.title.year > 0 ? p.title.year : null, 'genre': p.title.genre};
      }
    }
    final people = {for (final p in _people) '${p['id']}'}, units = <String>{}, ended = <(String, String, int)>[];
    titles.sort((a, b) => a.time.compareTo(b.time));
    String where(_Record r) => r.place.isNotEmpty ? r.place : r.value == null ? here(r.title) : '';
    titles.removeWhere((r) => !people.contains(r.who) || where(r).isEmpty);
    placed.addAll(titles);
    for (final r in titles) {
      final at = where(r);
      if (r.what == 'last') { _recent(r, at); continue; }
      if (r.what == 'list') {
        final own = _own(r.who, 'saved', make: true)!;
        if (_of('list', r.who, at).any((x) => x.value != null)) {
          own[at] ??= cards[at] ?? <String, dynamic>{};
          r.sign = '1';
        } else if (!fresh.contains('list')) { own.remove(at); }
        if (r.value == null) _put(r, '');
        continue;
      }
      if (units.add('${r.who}|$at')) _seen(r.who, at, cards[at], here, placed, ended);
    }
    for (final r in titles) { if (r.value == null) _put(r, ''); }

    await _link.placed(all: [for (final r in placed) PlacedIn(key: r.key, place: r.place, sign: r.sign)]);
    for (final s in removed) { _host.remove(s); }
    _came(services: services, people: came.any((r) => r.what == 'person' || r.what == 'rule' || _set.contains(r.what)));
    // The next episode is only looked up for what is near the front of Continue: it asks the service.
    ended.sort((a, b) => b.$3.compareTo(a.$3));
    for (final (who, at, _) in ended.take(12)) { unawaited(_host.homeNext(who, at).catchError((_) {})); }
  }

  void _person(_Record r, bool fresh) {
    final l = (_file['people'] ??= <dynamic>[..._people]) as List, at = l.indexWhere((p) => '${(p as Map)['id']}' == r.who), v = r.value;
    if (v == null) {
      if (at >= 0 && l.length > 1 && !fresh) {
        l.removeAt(at);
        if (r.who == '0') { for (final k in const ['saved', 'history', 'recent', 'searches', 'bells', 'rated', 'rows']) { _file.remove(k); } _file..['saved'] = <String, dynamic>{}..['history'] = <String, dynamic>{}; } else { (_file['own'] as Map?)?.remove(r.who); }
        for (final k in const ['limits', 'pins', 'logins', 'used', 'more']) { (_file[k] as Map?)?.remove(r.who); }
        (_file['channels'] as Map?)?.removeWhere((k, _) => '$k'.split('|')[1] == r.who && !'$k'.startsWith('chan|'));
        if ('${_file['who'] ?? '0'}' == r.who) _file['who'] = '${(l.first as Map)['id']}';
      }
      _put(r, '');
      return;
    }
    final had = at < 0 ? null : l[at] as Map<String, dynamic>;
    // An older app or TV does not say the colour: the one that is here stays, and goes to the others with the next word (_tell).
    String of(String k) => '${v[k] ?? ''}'.isNotEmpty ? '${v[k]}' : '${had?[k] ?? ''}';
    final p = {...?had, 'id': r.who, 'name': '${v['name'] ?? 'Me'}', 'face': of('face'), 'color': of('color'), 'admin': ?(v['admin'] is bool ? v['admin'] : had?['admin']), 'kids': v['kids'] == true};
    at < 0 ? l.add(p) : l[at] = p;
    _put(r, r.who);
    r.sign = jsonEncode(_whoOf({...v, 'kids': p['kids'], 'name': p['name']}));
  }

  static const _set = {'limit', 'pin', 'used', 'more'}, _channels = {'chan', 'share', 'hide', 'group', 'order', 'episodes'};

  /// limits, pins, used or more of the person's file, of [who].
  Map<String, dynamic>? _in(String name, String who) => (_file[name] as Map?)?[who] as Map<String, dynamic>?;

  /// A day as "2027-01-16", no longer ago than [days].
  bool _young(String date, int days) { final d = DateTime.tryParse(date), n = _host.now; return d != null && DateTime.utc(n.year, n.month, n.day).difference(DateTime.utc(d.year, d.month, d.day)).inDays <= days; }

  static dynamic _sorted(dynamic v) => v is Map ? <String, dynamic>{for (final k in [...v.keys.cast<String>()]..sort()) k: _sorted(v[k])} : v is List ? [for (final x in v) _sorted(x)] : v;

  void _limit(_Record r, bool fresh) {
    final v = r.value, name = switch (r.what) { 'limit' => 'limits', 'pin' => 'pins', _ => r.what }, days = r.what == 'used' || r.what == 'more', rest = r.key.split('|'), date = days ? rest[2] : '';
    if (days && !_young(date, 7)) return;
    final all = (_file[name] ??= <String, dynamic>{}) as Map;
    Map<String, dynamic> of() => all.putIfAbsent(r.who, () => <String, dynamic>{}) as Map<String, dynamic>;
    final min = (v?['min'] as num?)?.toInt() ?? 0;
    switch (r.what) {
      case 'used':
        final by = (of()[date] ??= <String, dynamic>{}) as Map, own = rest.last == device ? by[device] as int? ?? 0 : 0;
        by[rest.last] = max(own, min);
      case 'more': if (v != null) { of()[date] = min; } else if (!fresh) { of().remove(date); }
      default: if (v != null) { all[r.who] = _sorted(v); } else if (!fresh) { all.remove(r.who); }
    }
    if (days) of().removeWhere((d, _) => !_young(d, 7));
    _put(r, v == null ? '' : r.what == 'used' ? '$date/${rest.last}' : days ? date : r.who);
    r.sign = v == null ? '' : jsonEncode(_sorted(v));
  }

  void _recent(_Record r, String at) {
    if (r.value == null) return;
    final m = r.who == '0' ? _file : ((_file['own'] ??= <String, dynamic>{}) as Map).putIfAbsent(r.who, () => <String, dynamic>{}) as Map, l = (m['recent'] ??= <dynamic>[]) as List;
    l..remove(at)..insert(0, at);
    if (l.length > 30) l.removeLast();
    r.sign = at;
  }

  /// Makes the history of one title from its records: the latest one says where it goes on.
  void _seen(String who, String at, Map<String, dynamic>? card, String Function(String?) here, Set<_Record> placed, List<(String, String, int)> ended) {
    final own = _own(who, 'history', make: true)!, old = own[at] as Map?, all = _of('seen', who, at)..sort((a, b) => b.time.compareTo(a.time)), live = [for (final r in all) if (r.value != null) r];
    final gone = [for (final r in placed) if (r.value == null && r.what == 'seen' && r.who == who && (r.place.isEmpty ? here(r.title) : r.place) == at) r];
    final mine = old?['when'] as int? ?? 0;
    // Watched here since then, and on its way to Home: it stays.
    if (old != null && mine > [...all, ...gone].fold<int>(0, (a, r) => max(a, r.time)) && !all.any((r) => r.sign == _signOf(old))) return;
    if (live.isEmpty) { own.remove(at); return; }
    final known = <String, _Record>{};
    for (final r in live) { known.putIfAbsent(r.episode, () => r); }
    final first = live.first, v = first.value!, len = (v['len'] as num?)?.toInt() ?? 0, pos = (v['pos'] as num?)?.toInt() ?? 0, done = v['done'] == true, version = here(v['ver'] as String?);
    final parts = <String, dynamic>{};
    if (first.kindOf == 2) {
      // What this device knew before it joined, except for what has a record.
      final said = {for (final r in [...all, ...gone]) r.episode};
      parts.addAll({for (final e in ((old?['parts'] as Map?) ?? const {}).entries) if (!said.contains(e.key)) '${e.key}': e.value});
      for (final MapEntry(key: e, value: r) in known.entries) {
        final n = (r.value!['len'] as num?) ?? 0, p = (r.value!['pos'] as num?) ?? 0;
        parts[e] = r.value!['done'] == true ? 1 : n > 0 ? (p / n).clamp(0, .99).toDouble() : 0.0;
        r.sign = '1';
        placed.add(r);
      }
    }
    final se = first.episode.split('x');
    final h = own[at] = <String, dynamic>{
      ...?(old == null ? card : <String, dynamic>{for (final k in const ['kind', 'name', 'poster', 'wide', 'year', 'genre']) k: old[k]}),
      if (old == null && card == null) ...{'kind': first.kindOf == 2 ? Kind.show.index : Kind.movie.index, 'name': '${v['name'] ?? ''}', 'poster': '${v['icon'] ?? ''}', 'wide': '', 'year': v['year'] == 0 ? null : v['year'], 'genre': ''},
      'at': pos, 'length': len, 'when': first.time, 'version': version.isEmpty ? null : version, 'parts': parts, 'done': done,
      if (se.length == 2) 'episode': {'id': '${v['ep'] ?? ''}', 'season': int.tryParse(se[0]) ?? 0, 'number': int.tryParse(se[1]) ?? 0, 'name': '${v['sub'] ?? ''}'.isEmpty ? 'Episode ${se[1]}' : v['sub'], 'picture': ''},
    };
    first.sign = _signOf(h);
    placed.add(first);
    if (done && se.length == 2) ended.add((who, at, first.time));
  }

  @override
  void dispose() { _soon?.cancel(); _live?.cancel(); _link..quiet()..stopFinding()..stopAsking(); super.dispose(); }
}

/// A record as it is at Home, and where it is on this device.
class _Record {
  _Record(this.key) {
    final a = key.indexOf('|'), b = key.indexOf('|', a + 1);
    what = a < 0 ? key : key.substring(0, a);
    who = a < 0 ? '' : key.substring(a + 1, b < 0 ? null : b);
    if (what == 'seen' || what == 'list') {
      var t = b < 0 ? '' : key.substring(b + 1);
      if (what == 'seen' && _kind(t) == 2) { final e = t.lastIndexOf('|'); if (e > 0) { episode = t.substring(e + 1); t = t.substring(0, e); } }
      _of = t;
    }
  }
  final String key;
  late final String what;

  /// The person; for a service its name, for a setting its name.
  late final String who;
  String episode = '';
  String? _of;

  int time = 0;
  String place = '', sign = '';
  String? _text;
  Map<String, dynamic>? _value;
  set text(String? t) { if (t == _text) return; _text = t; _value = null; }
  Map<String, dynamic>? get value => _text == null ? null : _value ??= jsonDecode(_text!) as Map<String, dynamic>;

  /// Its title with the name of the service; null when it is not about one.
  String? get title => what == 'last' ? (value?['title'] as String?) : _of;
  String get sid => who;
  String get kind => switch (what) { 'last' => 'seen', 'bell' || 'hide' || 'group' || 'order' || 'episodes' => 'list', 'chan' || 'share' => 'service', 'limit' || 'pin' || 'used' || 'more' => 'person', _ => what };
  int get kindOf => _kind(title ?? '');
  static int _kind(String t) { final p = t.split(':'); return p.length < 3 ? 1 : int.tryParse(p[1]) ?? 1; }
}
