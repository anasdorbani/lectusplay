import 'dart:async';
import 'dart:convert';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show PlatformInt64, PlatformInt64Util;

import 'home.dart';
import 'home_sync.dart';

/// A sample Home, for designs and tests. It has joined; [DemoHome.alone] has not.
class DemoHome extends Homes {
  DemoHome({this.joined = true, this.removed = false});
  static final one = DemoHome();
  static PlatformInt64 _ago(int minutes) => PlatformInt64Util.from(DateTime.now().subtract(Duration(minutes: minutes)).millisecondsSinceEpoch);

  @override
  bool joined, removed, away = false, busy = false;
  @override
  bool admin = true;
  @override
  int waiting = 0;
  @override
  String name = 'LectusPlay Home', address = '192.168.1.20';
  @override
  DateTime? get same => DateTime.now();
  @override
  Set<String> off = {'set'};
  @override
  List<GuestOut> guests = const [];
  /// It gives the whole app to a browser.
  bool web = true;
  List<FoundHome> near = const [FoundHome(address: '192.168.1.20', id: 'h', name: 'LectusPlay Home', new_: false)];
  final said = <String>[];

  /// What goes wrong next.
  NoHome? wrong;
  Completer<void>? letting;
  void fail() => _maybe();
  void _maybe() { final w = wrong; wrong = null; if (w != null) throw w; }
  void tell() => notifyListeners();

  @override
  Stream<Looking> find() => Stream.fromIterable([const Looking(done: 64, all: 254), for (final f in near) Looking(done: 100, all: 254, found: f), const Looking(done: 254, all: 254)]);
  @override
  void stopFinding() {}
  @override
  Future<void> join(String address, {String code = '', String key = ''}) async { said.add('join $address $code$key'); _maybe(); joined = true; this.address = address.split(':').first; notifyListeners(); }
  List<LoginName> names = const [LoginName('0', 'Sam')];
  @override
  Future<String> login(String address, String name, String password) async { said.add('login $address $name $password'); _maybe(); joined = true; this.address = address.split(':').first; notifyListeners(); return '0'; }
  @override
  String? account, fresh;
  @override
  Future<void> setUp(String address, String name, String password) async { said.add('setUp $address $name $password'); _maybe(); names = [LoginName('0', name)]; joined = true; this.address = address.split(':').first; notifyListeners(); }
  @override
  Future<FoundHome> at(String address) async { _maybe(); return FoundHome(address: address, id: 'h', name: name, new_: names.isEmpty, logins: names.isNotEmpty, web: web); }
  @override
  Future<List<LoginName>> logins() async { _maybe(); return names; }
  @override
  Future<void> setLogin(String who, String name, String password) async { said.add('setLogin $who $name $password'); _maybe(); names = [...names.where((l) => l.who != who), LoginName(who, name)]; notifyListeners(); }
  @override
  Future<void> removeLogin(String who) async { said.add('removeLogin $who'); _maybe(); names = [...names.where((l) => l.who != who)]; notifyListeners(); }
  @override
  Future<AskedOut> ask(String address) async { said.add('ask $address'); _maybe(); return AskedOut(address: address, ask: '0011223344556677', secret: '', digits: '47', link: 'http://$address:18333/a#0011223344556677'); }
  @override
  Future<void> letIn(AskedOut asked) async { await (letting = Completer()).future; joined = true; notifyListeners(); }
  @override
  void stopAsking() {}
  @override
  Future<HomeCodeOut> code() async => const HomeCodeOut(digits: '482913', link: 'http://192.168.1.20:18333/j#00112233445566778899aabbccddeeff');
  List<HomeDeviceOut> all = [
    HomeDeviceOut(id: 'a', name: 'Fire TV', kind: 'tv', seen: _ago(0), this_: false), HomeDeviceOut(id: 'b', name: 'MacBook', kind: 'computer', seen: _ago(0), this_: true), HomeDeviceOut(id: 'c', name: 'iPhone', kind: 'phone', seen: _ago(5), this_: false),
  ];
  @override
  Future<List<HomeDeviceOut>> devices() async => [...all];
  @override
  Future<void> letGo(String id) async { said.add('letGo $id'); all = [...all.where((d) => d.id != id)]; }
  @override
  Future<GuestOut> guest(String ask) async { _maybe(); return GuestOut(ask: ask, name: 'Fire TV', kind: 'tv', digits: '47'); }
  @override
  Future<void> answer(GuestOut guest, bool ok) async { said.add('answer ${guest.ask} $ok'); guests = [...guests.where((g) => g.ask != guest.ask)]; notifyListeners(); }
  @override
  void takesPart(String what, bool on) { on ? off.remove(what) : off.add(what); notifyListeners(); }
  @override
  Future<void> sync() async { said.add('sync'); _maybe(); }

  /// What the pages that look after Home get, by "GET /v1/care/disks"; a function gets what was sent. The part behind a "?" may be left out.
  Map<String, Object? Function(Object? body)> answers = {};

  /// Answers what /media is asked (lib/demo_shelf.dart).
  Object? Function(String method, Uri at, Object? body)? media;

  /// Answers for other screens and rooms (lib/demo_rooms.dart).
  Future<Object?> Function(String method, Uri at, Object? body)? others;
  @override
  Future<dynamic> request(String method, String path, [Object? body]) async {
    if (others case final o? when path.startsWith('/v1/together') || path.startsWith('/v1/screens')) return jsonDecode(jsonEncode(await o(method, Uri.parse(path), body)));
    if (method != 'GET') said.add('$method $path${body == null ? '' : ' ${jsonEncode(body)}'}');
    if (!path.startsWith('/v1/together')) _maybe(); // what listens all the time does not take it
    if (media != null && path.startsWith('/media/')) return jsonDecode(jsonEncode(media!(method, Uri.parse(path), body)));
    final a = answers['$method $path'] ?? answers['$method ${path.split('?').first}'];
    return a == null ? throw Homes.refusal(const {'why': 'path'}) : jsonDecode(jsonEncode(a(body)));
  }
  @override
  Future<void> prove(String address) async { said.add('prove $address'); _maybe(); }
  @override
  Future<String> base() async => 'http://$address:18333';
  @override
  Future<void> leave() async { said.add('leave'); joined = false; notifyListeners(); }
  @override
  List<bool> squares(String link) { const n = 33; return [for (final c in _code.split('')) ...[for (var i = 3; i >= 0; i--) int.parse(c, radix: 16) >> i & 1 == 1]].take(n * n).toList(); }
  static const _code = 'fe4613bfc11bb6506ebf414bb7536805dbae17baec14c92107faaaaafe01416a00be0de83e542508fbdb9a79128c994299d7649500c3ab95df9d2d9d88448a4d2a846607681c8e1a09fbe3d541329a9204e9e6ed8410c7c625ff961c3fb2d512cb0a84bf2d68fd804e4845ff96616a905396d16ba9a42fc5d655c0deea17abd1048f0ab4fef168bd0';
}
