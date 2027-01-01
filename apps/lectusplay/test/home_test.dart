@TestOn('linux')
@Timeout(Duration(seconds: 90))
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show ExternalLibrary;
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/backup.dart';
import 'package:lectusplay/home.dart' show HomeHere;
import 'package:lectusplay/home_sync.dart' show HomeSync;
import 'package:lectusplay/real.dart';
import 'package:lectusplay/rust/api/home.dart';
import 'package:lectusplay/shares.dart';
import 'package:lectusplay/rust/frb_generated.dart';

import 'clean_up.dart';

// Devices of one home: the real library and core on each, the real server between them, and the pretend service of tests/fake_tv.py.
// Build both first: apps/r.sh lectusplay/rust cargo build --release, and apps/r.sh home cargo build --release
late final Directory root;
late final Process tv;
late final int port;

final _dirs = <Directory>[];
Directory folder() { final d = Directory.systemTemp.createTempSync('lectusplay-home'); _dirs.add(d); return d; }
Future<int> free() async { final s = await ServerSocket.bind('127.0.0.1', 0); final p = s.port; await s.close(); return p; }
Future<void> until(FutureOr<bool> Function() ok, String what) async {
  final end = DateTime.now().add(const Duration(seconds: 20));
  while (!await ok()) { if (DateTime.now().isAfter(end)) fail('waited too long: $what'); await Future<void>.delayed(const Duration(milliseconds: 20)); }
}

class Server {
  Server._(this.dir, this.port);
  final Directory dir;
  final int port;
  late Process _p;
  String get at => '127.0.0.1:$port';
  static Future<Server> start() async { final s = Server._(folder(), await free()); await s.on(); return s; }
  Future<void> on() async {
    _p = await Process.start('${root.path}/apps/home/target/release/lectusplay-home', const [], environment: {'HOME_DATA': dir.path, 'HOME_PORT': '$port', 'HOME_FOUND_PORT': '0', 'HOME_SCREENS': 'off'});
    await _p.stdout.transform(utf8.decoder).firstWhere((l) => l.contains('running'));
  }
  Future<void> off() async { _p.kill(ProcessSignal.sigkill); await _p.exitCode; }
}

/// A device. [users] are logins at the pretend service, the last one is on.
Future<Real> device([List<String> users = const [], Directory? dir]) async {
  final l = await Real.start(dir ?? folder());
  for (final u in users) { expect((await l.signIn(SignIn.xtream(['http://127.0.0.1:$port'], u, 'x')).toList()).last.any((s) => s.failed), false); }
  return l;
}
Future<void> joinWithAt(Real there, Real here, String at) async => here.home.join(at, code: (await there.home.code()).digits);
Future<void> joinWith(Real there, Real here, Server s) async => here.home.join(s.at, code: (await there.home.code()).digits);
Future<Item> film(Real l, String name) async => l.item((await l.find(name)).movies.first.id);
Future<Item> show(Real l) async => l.item((await l.find("keeper's log")).shows.first.id);
Future<void> both(Real a, Real b) async { await a.home.sync(); await b.home.sync(); await a.home.sync(); }
Matcher why(String code) => throwsA(isA<NoHome>().having((e) => e.code, 'code', code));

void main() {
  setUpAll(() async {
    var d = Directory(Platform.environment['LECTUSPLAY_ROOT'] ?? Directory.current.path);
    while (!File('${d.path}/tests/fake_tv.py').existsSync()) { d = d.parent; }
    root = d;
    await RustLib.init(externalLibrary: ExternalLibrary.open(Platform.environment['LECTUSPLAY_BRIDGE'] ?? '${root.path}/apps/lectusplay/rust/target/release/liblectusplay_bridge.so'));
    port = await free();
    tv = await Process.start('python3', ['${root.path}/tests/fake_tv.py'], environment: {'PORT': '$port'});
    unawaited(tv.stderr.drain<void>());
    await tv.stdout.transform(utf8.decoder).firstWhere((l) => l.contains('ready'));
  });
  tearDownAll(() {
    tv.kill(ProcessSignal.sigkill);
    for (final d in _dirs) { cleanUp(d); }
  });
  late Server s;
  setUp(() async => s = await Server.start());
  tearDown(() => s.off());

  test('a channel that everybody watches by Home is one screen for the service', () async {
    final home = await Server.start(), a = await device(['one']);
    await a.home.join(home.at);
    final b = await device();
    await joinWith(a, b, home);
    await both(a, b);
    await until(() => b.services.any((s) => s.channels > 0), 'the service on the second device');
    final sid = a.sidOf(a.services.first.id), c = (await a.channels()).first, d = (await b.channels()).firstWhere((x) => x.name == c.name);
    expect([a.home.sids.values, Shares.can(a.home, a.services.first), (await b.open(channel: d)).url.contains('/live/')], [[sid], true, true]);
    a.share(sid, true);
    await both(a, b);
    expect([b.shares(sid), b.shares('x')], [true, false]);
    final l = await Future.wait([a.open(channel: c), b.open(channel: d)]), web = HttpClient();
    expect([for (final p in l) p.url.startsWith('http://${home.at}/shared/') && p.headers.isEmpty && p.live], [true, true]);
    final open = [for (final p in l) await (await web.getUrl(Uri.parse(p.url))).close()];
    expect([for (final r in open) r.statusCode], [200, 200]);
    for (final r in open) { final x = <int>[]; await for (final y in r) { x.addAll(y); if (x.length > 200000) break; } expect([x[0], x[188 * 1000]], [0x47, 0x47]); }
    web.close(force: true);
    // Without Home the service is asked as ever.
    await home.off();
    expect((await b.open(channel: d)).url, contains('/live/'));
    a.share(sid, false);
    expect(a.shares(sid), false);
  });

  test('a new device gets everything, and a film stopped on one goes on on the other', () async {
    final a = await device(['test']), b = await device();
    final m = await film(a, 'metropolis'), v = m.versions.last;
    expect(m.versions.length, greaterThan(1));
    a.watched(await a.open(item: m, version: v), const Duration(minutes: 31), const Duration(hours: 2));
    a.save(m.id, true);
    final c = (await a.channels()).first;
    a.save(c.id, true);
    a.savePerson(const Person(id: '0', name: 'Anna', face: 'sofa', color: 'Teal'));
    final ben = a.savePerson(const Person(name: 'Ben', face: 'duke', color: 'Red'))!;
    a.become(ben.id);
    a.save((await film(a, 'nosferatu')).id, true);
    a.become('0');
    await a.home.join(s.at);
    expect([a.home.joined, a.home.name, a.home.off], [true, 'LectusPlay Home', {'set'}]);

    // People and services come together with the first notice that anything came.
    final first = <String>[];
    b.addListener(() { if (first.isEmpty && (b.services.isNotEmpty || b.people.length > 1)) first.add('${b.people.map((p) => p.name)} ${b.services.length}'); });
    await joinWith(a, b, s);
    expect(first, ['(Anna, Ben) 1']);
    expect([b.me.name, b.me.face, b.me.color, b.people.last.color, b.services.single.name], ['Anna', 'sofa', 'Teal', 'Red', a.services.single.name]);
    await until(() => b.resume.isNotEmpty && b.services.single.movies > 0, 'its lists');
    final r = b.resume.single;
    expect([r.item.name, r.part, r.item.poster], [m.name, closeTo(31 / 120, .001), m.poster]);
    final p = await b.open(item: r.item);
    expect([p.from, p.version!.id], [const Duration(minutes: 31), v.id]);
    await until(() => b.list.isNotEmpty, 'its list');
    expect([b.list.single.name, (await b.channels(group: 'Favourites')).single.name], [m.name, c.name]);
    b.become(ben.id);
    expect([b.list.single.name, b.resume], ['Nosferatu', isEmpty]);
    b.become('0');

    // On from there, and back.
    b.watched(p, const Duration(minutes: 50), const Duration(hours: 2));
    await both(b, a);
    expect((await a.open(item: a.resume.single.item)).from, const Duration(minutes: 50));
    // Finished there: it leaves Continue here.
    b.watched(p, const Duration(minutes: 119), const Duration(hours: 2));
    b.save(m.id, false);
    b.removePerson(ben.id);
    await both(b, a);
    expect([a.resume, a.list, a.people.length, a.watchedAll(m.id)], [isEmpty, isEmpty, 1, true]);
    // Nothing is left to say, on either.
    final rev = await _rev(s, a);
    await both(a, b);
    expect(await _rev(s, a), rev);
  });

  test('a show: every episode, what comes next, and removals', () async {
    final a = await device(['test']), b = await device();
    final x = await show(a), l = await a.episodes(x, 1);
    await a.home.join(s.at);
    await joinWith(a, b, s);
    await until(() => b.services.single.shows > 0, 'its lists');
    a.watched(await a.open(item: x, episode: l[0]), const Duration(minutes: 25), const Duration(minutes: 25));
    await until(() => a.resume.singleOrNull?.episode?.number == l[1].number, 'the next one');
    await a.home.sync(); await b.home.sync();
    await until(() => b.resume.singleOrNull?.episode?.number == l[1].number, 'the next one there');
    expect((await b.episodes(x, 1)).map((e) => e.part).take(2), [1, 0]);
    final p = await b.open(item: b.resume.single.item, episode: b.resume.single.episode);
    b.watched(p, const Duration(minutes: 10), const Duration(minutes: 25));
    await both(b, a);
    expect([a.resume.single.note, a.resume.single.episode!.id, (await a.open(item: x)).from], ['S1 E${l[1].number}', l[1].id, const Duration(minutes: 10)]);
    // An earlier one again, half: both places are kept.
    a.watched(await a.open(item: x, episode: l[0]), const Duration(minutes: 5), const Duration(minutes: 25));
    await both(a, b);
    expect((await b.episodes(x, 1)).map((e) => e.part).take(2), [closeTo(.2, .01), closeTo(.4, .01)]);
    a.mark(x, true, episodes: l);
    await both(a, b);
    expect((await b.episodes(x, 1)).map((e) => e.part).toSet(), {1});
    b.mark(x, false, episodes: [l[0]]);
    await both(b, a);
    expect((await a.episodes(x, 1)).map((e) => e.part).take(2), [0, 1]);
    if (a.resume.isNotEmpty) { a.forget(a.resume.single); } else { a.clearHistory(); }
    await both(a, b);
    expect([b.resume, (await b.episodes(x, 1)).map((e) => e.part).toSet()], [isEmpty, {0}]);
    b.watched(await b.open(item: x, episode: l[2]), const Duration(minutes: 5), const Duration(minutes: 25));
    await both(b, a);
    expect(a.resume.single.episode!.number, l[2].number);
    b.clearHistory();
    await both(b, a);
    expect(a.resume, isEmpty);
  });

  test('other numbers for the services, and other services with the same film', () async {
    final a = await device(['test']), b = await device(['many', 'test']), c = await device(['one']);
    expect([a.services.map((x) => x.id), b.services.map((x) => x.id)], [[1], [1, 2]]);
    final m = await film(a, 'metropolis');
    await a.home.join(s.at);
    await joinWith(a, b, s);
    await joinWith(a, c, s);
    await both(a, b);
    // Each has all three now, once.
    expect([for (final x in [a, b, c]) x.services.length], [3, 3, 3]);
    c.home.takesPart('service', false);
    for (final x in [...c.services]) { c.use(x.id, x.id == 1); } // only its own
    a.watched(await a.open(item: m), const Duration(minutes: 20), const Duration(hours: 2));
    await a.home.sync(); await b.home.sync(); await c.home.sync();
    // With several services on the film is there once, under one of its numbers, and goes on where it was.
    expect([b.resume.single.item.id.split(':').skip(1), (await b.open(item: b.resume.single.item)).from], [m.id.split(':').skip(1), const Duration(minutes: 20)]);
    await until(() => c.resume.isNotEmpty, 'the same film by its name');
    expect([c.resume.single.item.id.split(':').first, c.resume.single.item.name], ['1', m.name]);
    final p = await c.open(item: c.resume.single.item);
    expect(p.from, const Duration(minutes: 20));
    c.watched(p, const Duration(minutes: 40), const Duration(hours: 2));
    await both(c, a); await b.home.sync();
    for (final x in [a, b]) { expect((await x.open(item: x.resume.single.item)).from, const Duration(minutes: 40)); }
    // One title, one record, whoever writes it.
    expect((await _all(s, a)).keys.where((k) => k.startsWith('seen|')).length, 1);
  });

  test('changes on both while they are apart', () async {
    final a = await device(['test']), db = folder(), b = await device([], db);
    await a.home.join(s.at);
    await joinWith(a, b, s);
    await until(() => b.services.single.movies > 0, 'its lists');
    final m = await film(a, 'metropolis'), g = await film(a, 'the general'), n = await film(a, 'nosferatu');
    a.save(g.id, true);
    await both(a, b);
    expect(b.saved(g.id), true);
    await s.off();
    a.watched(await a.open(item: m), const Duration(minutes: 10), const Duration(hours: 2));
    a.save(g.id, false);
    await expectLater(a.home.sync(), why('away'));
    expect(a.home.away, true);
    await Future<void>.delayed(const Duration(milliseconds: 30));
    b.watched(await b.open(item: m), const Duration(minutes: 77), const Duration(hours: 2));
    b.save(n.id, true);
    await until(() => b.home.away, 'the change that found nobody');
    await b.settled();
    b.home.dispose();
    // B is closed and opened again before Home is back.
    final b2 = await device([], db);
    await s.on();
    await both(a, b2); await b2.home.sync();
    for (final x in [a, b2]) {
      expect((await x.open(item: m)).from, const Duration(minutes: 77));
      expect([x.saved(g.id), x.saved(n.id), x.home.away], [false, true, false]);
    }
  });

  test('two that both have something join', () async {
    final a = await device(['test']), b = await device(['test']);
    final m = await film(a, 'metropolis'), g = await film(a, 'the general'), n = await film(a, 'nosferatu');
    a.watched(await a.open(item: m), const Duration(minutes: 10), const Duration(hours: 2));
    await Future<void>.delayed(const Duration(milliseconds: 50)); // the clocks of two devices agree to a few milliseconds
    b.watched(await b.open(item: m), const Duration(minutes: 20), const Duration(hours: 2)); // later
    b.watched(await b.open(item: n), const Duration(minutes: 5), const Duration(hours: 2));
    await Future<void>.delayed(const Duration(milliseconds: 50));
    a.watched(await a.open(item: n), const Duration(minutes: 6), const Duration(hours: 2)); // later
    a.save(g.id, true); b.save(m.id, true);
    await a.home.join(s.at);
    await joinWith(a, b, s);
    await a.home.sync();
    for (final x in [a, b]) {
      expect(x.services.length, 1);
      expect([(await x.open(item: m)).from.inMinutes, (await x.open(item: n)).from.inMinutes], [20, 6]);
      expect([x.saved(g.id), x.saved(m.id)], [true, true]);
    }
    // Joining again after something was removed at home does not take the services of the device away.
    a.remove(1);
    await a.home.sync();
    await b.home.leave();
    await joinWith(a, b, s);
    expect(b.services.length, 1);
    await a.home.sync();
    expect(a.services.length, 1);
  });

  test('codes, leaving, being let go', () async {
    final a = await device(['test']), b = await device();
    await a.home.join(s.at);
    await expectLater(b.home.join(s.at, code: '000000'), why('code'));
    await expectLater(b.home.join('127.0.0.1:1'), why('away'));
    await expectLater(b.home.join('127.0.0.1:$port'), why('other'));
    expect([b.home.joined, b.services], [false, isEmpty]);
    final q = await b.home.ask(s.at);
    a.home.front(true);
    await until(() => a.home.guests.isNotEmpty, 'the question');
    expect(a.home.guests.single.digits, q.digits);
    final waits = b.home.letIn(q);
    final came = <String>[], ear = a.home.came.listen((c) => came.add('${c.name}, ${c.kind}'));
    await a.home.answer(a.home.guests.single, true);
    await waits;
    expect([b.home.joined, b.services.length, a.home.guests], [true, 1, isEmpty]);
    await until(() => came.isNotEmpty, 'the news that it has joined');
    expect(came, ['${HomeSync.deviceName}, ${HomeSync.deviceKind}']);
    await ear.cancel();
    final all = await a.home.devices();
    expect([all.length, all.first.this_], [2, true]);
    // While its app is open it hears of changes by itself.
    b.home.front(true);
    a.choose('language', 'French');
    final m = await film(a, 'metropolis');
    a.save(m.id, true);
    await until(() => b.saved(m.id) || b.list.isNotEmpty, 'news without asking');
    expect(b.choice('language', 'Any'), 'Any', reason: 'settings are off at first');
    a.home.takesPart('set', true); b.home.takesPart('set', true);
    await until(() => b.choice('language', 'Any') == 'French', 'settings');

    await a.home.letGo(all.last.id);
    await until(() => !b.home.joined, 'it hears of it');
    expect([b.home.removed, b.services.length, b.list.length], [true, 1, 1], reason: 'what it has stays');
    await a.home.leave();
    expect([a.home.joined, a.home.removed, a.services.length], [false, false, 1]);
    a.home.front(false); b.home.front(false);
  });

  test('a changed password goes along, and a service that is removed', () async {
    final a = await device(['test']), b = await device(), m = await film(a, 'metropolis');
    a.save(m.id, true);
    await a.home.join(s.at);
    await joinWith(a, b, s);
    await until(() => b.list.isNotEmpty, 'its list');
    await a.signIn(SignIn.xtream(['http://127.0.0.1:$port'], 'test', 'new'), service: 1).drain<void>();
    await both(a, b);
    expect([b.services.length, b.login(1)!.password, b.saved(m.id)], [1, 'new', true]);
    b.remove(1);
    await both(b, a);
    expect(a.services, isEmpty);
    // What was kept of it comes back with it.
    final all = await _all(s, a);
    expect(all.entries.where((e) => e.key.startsWith('list|')).single.value, isNotNull);
  });

  test('another version, and records of a device with other lists', () async {
    final a = await device(['test']), tv = await HomeLink.open(file: '${folder().path}/tv.jsonl');
    await a.home.join(s.at);
    await tv.join(address: s.at, code: (await a.home.code()).digits, key: '', name: 'TV', kind: 'tv');
    final m = await film(a, 'metropolis'), sid = serviceSid(of: 'xtream\ntest\nx'), v = m.versions.last;
    Future<void> say(String key, Map<String, dynamic>? value) async { await tv.put(all: [ChangeIn(key: key, time: 0, value: value == null ? null : jsonEncode(value), place: '', sign: '', before: false)]); await tv.sync_(); await a.home.sync(); }
    // The title is not here, but the version that played is.
    await say('seen|0|$sid:1:nothere', {'name': 'x', 'year': 0, 'icon': '', 'pos': 600, 'len': 6000, 'done': false, 'ver': '$sid${v.id.substring(1)}'});
    expect([a.resume.single.item.id, (await a.open(item: m)).version!.id, (await a.open(item: m)).from], [m.id, v.id, const Duration(minutes: 10)]);
    // From another service, only the name is the same; it is later, so it counts.
    await say('seen|0|ffffffffffffffff:1:77', {'name': 'METROPOLIS', 'year': m.year, 'icon': '', 'pos': 900, 'len': 6000, 'done': false, 'ver': 'ffffffffffffffff:1:77'});
    expect((await a.open(item: m)).from, const Duration(minutes: 15));
    // Nothing like it here: it stays at home, and nothing shows.
    await say('seen|0|ffffffffffffffff:1:78', {'name': 'Something nobody has', 'year': 1999, 'icon': '', 'pos': 900, 'len': 6000, 'done': false, 'ver': 'ffffffffffffffff:1:78'});
    expect(a.resume.length, 1);
    a.forget(a.resume.single);
    await a.home.sync();
    final all = await _all(s, a);
    expect([all['seen|0|$sid:1:nothere'], all['seen|0|ffffffffffffffff:1:77'], all['seen|0|ffffffffffffffff:1:78']], [isNull, isNull, isNotNull]);
    // A kind of record from later than this app does no harm.
    await say('future|0|x', {'a': 1});
    await say('service|eeeeeeeeeeeeeeee', {'type': 'hologram', 'name': 'x', 'addresses': <String>[], 'user': '', 'pass': '', 'url': '', 'guide': '', 'on': true});
    expect(a.services.length, 1);
  });

  test('a person without a colour, from an older app, takes no colour away', () async {
    final a = await device(['test']), b = await device(), old = await HomeLink.open(file: '${folder().path}/old.jsonl');
    await a.home.join(s.at);
    await joinWith(a, b, s);
    await old.join(address: s.at, code: (await a.home.code()).digits, key: '', name: 'Old', kind: 'tv');
    Future<void> say(String key, Map<String, dynamic> value) async { await old.sync_(); await old.put(all: [ChangeIn(key: key, time: 0, value: jsonEncode(value), place: '', sign: '', before: false)]); await old.sync_(); }
    // It never had one: nothing breaks, and nobody makes one up.
    await say('person|77', {'name': 'Ben', 'face': 'duke', 'kids': true});
    await a.home.sync(); await b.home.sync();
    for (final x in [a, b]) { final p = x.people.last; expect([p.id, p.name, p.face, p.color, p.kids], ['77', 'Ben', 'duke', '', true]); }
    // Chosen on one device, then renamed by the old one: the colour stays, everywhere and at home.
    a.savePerson(a.people.last.but(color: 'Teal'));
    await both(a, b);
    expect(b.people.last.color, 'Teal');
    await say('person|77', {'name': 'Benjamin', 'face': 'duke', 'kids': true});
    await both(a, b);
    for (final x in [a, b]) { expect([x.people.last.name, x.people.last.color], ['Benjamin', 'Teal']); }
    expect((await _all(s, a))['person|77'], contains('"color":"Teal"'));
    // Then it rests.
    final rev = await _rev(s, a);
    await both(a, b); await both(b, a);
    expect(await _rev(s, a), rev);
    // Another colour goes along; a screen that saves without one does not clear it.
    b.savePerson(b.people.last.but(color: 'Pink'));
    await both(b, a);
    expect(a.people.last.color, 'Pink');
    a.savePerson(const Person(id: '77', name: 'Benny', face: 'duke', kids: true));
    await both(a, b);
    for (final x in [a, b]) { expect([x.people.last.name, x.people.last.color], ['Benny', 'Pink']); }
  });

  test('the admin, limits, PINs and minutes', () async {
    final a = await device(['test']), b = await device();
    String day(int ago) => a.now.subtract(Duration(days: ago)).toIso8601String().substring(0, 10);
    final kid = a.savePerson(const Person(name: 'Ben', kids: true))!.id, sid = a.home.sids[1]!, today = day(0);
    expect([sid, a.home.admin], [serviceSid(of: 'xtream\ntest\nx'), true]);
    final limit = {'services': [sid], 'groups': {'$sid:1': {'mode': 'not', 'ids': ['12']}}, 'age': 12, 'minutes': 90, 'record': false};
    a.kept..['limits'] = <String, dynamic>{kid: <String, dynamic>{...limit}}..['pins'] = <String, dynamic>{'0': <String, dynamic>{'salt': '00' * 16, 'hash': 'ab' * 32}};
    a.kept['used'] = <String, dynamic>{kid: <String, dynamic>{today: <String, dynamic>{a.home.device: 20}, day(9): <String, dynamic>{a.home.device: 99}}};
    a.keep();
    await a.home.join(s.at);
    await joinWith(a, b, s);
    expect([b.kept['limits'], b.kept['pins']], [{kid: limit}, a.kept['pins']]);
    // Each device counts its own minutes; the old day stayed behind.
    expect((b.kept['used'] as Map)[kid], {today: {a.home.device: 20}});
    ((b.kept['used'] as Map)[kid] as Map)[today][b.home.device] = 15;
    b.kept['more'] = <String, dynamic>{kid: <String, dynamic>{today: 30}};
    b.keep();
    await both(b, a);
    expect(((a.kept['used'] as Map)[kid] as Map)[today], {a.home.device: 20, b.home.device: 15});
    expect((a.kept['more'] as Map)[kid], {today: 30});
    expect((await _all(s, a)).keys.where((k) => k.startsWith('used|')).toSet(), {'used|$kid|$today|${a.home.device}', 'used|$kid|$today|${b.home.device}'});
    // A limit goes, the PIN goes, and somebody else becomes the admin.
    (a.kept['limits'] as Map).remove(kid); (a.kept['pins'] as Map).remove('0');
    for (final p in (a.kept['people'] as List).cast<Map>()) { p['admin'] = '${p['id']}' == kid; }
    a.keep();
    await both(a, b);
    expect([b.kept['limits'], b.kept['pins'], b.home.admin], [isEmpty, isEmpty, false]);
    b.become(kid);
    expect(b.home.admin, true);
    // A screen that saves a person without the mark does not lose it.
    b.savePerson(Person(id: kid, name: 'Benjamin'));
    await both(b, a);
    a.become(kid);
    expect([a.me.name, a.home.admin], ['Benjamin', true]);
    final rev = await _rev(s, a);
    await both(a, b);
    expect(await _rev(s, a), rev);
    // Whoever leaves takes what is theirs along.
    for (final p in (a.kept['people'] as List).cast<Map>()) { p['admin'] = '${p['id']}' == '0'; }
    a.become('0');
    a.removePerson(kid);
    await both(a, b);
    expect([(b.kept['used'] as Map)[kid], (b.kept['more'] as Map)[kid], b.people.length], [null, null, 1]);
  });

  test('the examples about the admin', () async {
    final e = jsonDecode(File('${root.path}/apps/home/tests/vectors.json').readAsStringSync()) as Map;
    for (final x in e['admins'] as List) { expect(HomeSync.adminOf([for (final p in x['people'] as List) {...p as Map<String, dynamic>, 'id': p['who']}]), x['admin'], reason: '${x['about']}'); }
    for (final x in e['pins'] as List) { expect(await pinHash(pin: x['pin'] as String, salt: x['salt'] as String), x['hash']); }
  });

  test('bells for films to come', () async {
    final a = await device(['test']), b = await device();
    Map bells(Real r) => r.kept['bells'] as Map? ?? const {};
    await a.home.join(s.at);
    await joinWith(a, b, s);
    final film = Coming(id: 4242, name: 'A film nobody has', date: DateTime(2027, 1, 16));
    a.tellMe(film, true);
    await both(a, b);
    expect(bells(b)['4242'], {'name': 'A film nobody has', 'date': '2027-01-16'});
    b.tellMe(film, false);
    await both(b, a);
    expect([bells(a), bells(b)], [isEmpty, isEmpty]);
    a.tellMe(film, true);
    await both(a, b);
    expect(bells(b).length, 1);
    // It came and was seen here: no news on the other.
    (bells(a)['4242'] as Map)['seen'] = true;
    a.keep();
    await both(a, b);
    expect([bells(a).length, bells(b)], [1, isEmpty]);
  });

  test('5,000 records', () async {
    final d = folder(), a = await device(['test'], d), b = await device();
    await a.settled();
    final f = File('${d.path}/lectusplay.json'), m = jsonDecode(f.readAsStringSync()) as Map<String, dynamic>, real = (await a.items(Kind.movie, count: 5)).map((i) => i.id).toList(), now = DateTime.now().millisecondsSinceEpoch;
    m['history'] = {for (var i = 0; i < 5000; i++) i < real.length ? real[i] : '1:1:gone$i': {'kind': 0, 'name': 'Film number $i', 'poster': 'http://pics.example/$i.jpg', 'wide': '', 'year': 1950, 'genre': '', 'at': 60 + i, 'length': 6000, 'when': now - i * 1000, 'version': null, 'parts': <String, dynamic>{}, 'done': false}};
    f.writeAsStringSync(jsonEncode(m));
    final a2 = await device([], d), t = Stopwatch()..start();
    await a2.home.join(s.at);
    final join = t.elapsedMilliseconds;
    await joinWith(a2, b, s);
    await until(() => b.resume.length == real.length, 'those it has lists for');
    // ignore: avoid_print
    print('5,000 records: $join ms to join, ${t.elapsedMilliseconds} ms until the other has them');
    t.reset();
    a2.watched(await a2.open(item: (await a2.items(Kind.movie, count: 1)).single), const Duration(minutes: 50), const Duration(hours: 2));
    await a2.home.sync();
    // ignore: avoid_print
    print('one more: ${t.elapsedMilliseconds} ms');
    expect((await _all(s, a2)).length, greaterThan(5000));
    expect(t.elapsedMilliseconds, lessThan(1500));
  });

  test('QR codes and links', () {
    final e = (jsonDecode(File('${root.path}/apps/home/tests/vectors.json').readAsStringSync()) as Map)['links'] as Map, q = qr(text: (e['join'] as Map)['qr'] as String);
    expect(q.length, 33 * 33);
    expect(q.take(8), [true, true, true, true, true, true, true, false]);
    for (final a in e['good'] as List) { expect(nearAddress(at: a as String), true, reason: a); }
    for (final a in e['bad'] as List) { expect(nearAddress(at: a as String), false, reason: a); }
  });

  test('signing in with a name and a password opens the app as that person', () async {
    final a = await device(['test']);
    a.savePerson(const Person(id: '0', name: 'Anna', face: 'sofa'));
    final ben = a.savePerson(const Person(name: 'Ben', face: 'duke'))!, b = await device();
    await expectLater(b.home.login(s.at, 'Anna', 'correct horse'), why('new'));
    await a.home.join(s.at);
    await a.home.setLogin('0', 'Anna', 'correct horse');
    await a.home.setLogin(ben.id, 'Ben', 'été 2026');
    await expectLater(a.home.setLogin(ben.id, 'anna ', '123456'), why('name'));
    await expectLater(a.home.setLogin(ben.id, 'Ben', '12345'), why('short'));
    expect([for (final l in await a.home.logins()) l.name]..sort(), ['Anna', 'Ben']);

    await expectLater(b.home.login(s.at, 'Ben', 'wrong one'), why('login'));
    expect([b.home.joined, b.me.id], [false, '0']);
    // An é in two parts, as a Mac types it.
    expect(await b.home.login(s.at, ' ben ', 'e\u0301te\u0301 2026'), ben.id);
    expect([b.home.joined, b.me.id, b.me.name, b.home.admin], [true, ben.id, 'Ben', false]);
    expect(b.services.length, 1);
    // Only their own.
    await expectLater(b.home.setLogin('0', 'Anna', 'mine now'), why('own'));
    await expectLater(b.home.removeLogin('0'), why('own'));
    await b.home.setLogin(ben.id, 'Ben', 'a new one');

    final c = await device();
    for (var i = 0; i < 5; i++) { await expectLater(c.home.login(s.at, 'Ben', 'été 2026'), why('login')); }
    await expectLater(c.home.login(s.at, 'Ben', 'a new one'), throwsA(isA<NoHome>().having((e) => e.code, 'code', 'many').having((e) => e.words, 'words', 'Too many tries. Wait 5 minutes.')));
    expect(await c.home.login(s.at, 'Anna', 'correct horse'), '0');
    // Whoever is removed cannot sign in any more.
    a.removePerson(ben.id); await a.home.sync();
    expect([for (final l in await a.home.logins()) l.name], ['Anna']);
  });

  test('signing in to a home that has an account and nothing to watch: who it is is known at once, and the services come later', () async {
    final a = await device();
    a.savePerson(const Person(id: '0', name: 'Anna', face: 'sofa'));
    final ben = a.savePerson(const Person(name: 'Ben', face: 'duke'))!, b = await device(), c = await device();
    await a.home.join(s.at);
    await a.home.setLogin('0', 'Anna', 'correct horse');
    await a.home.setLogin(ben.id, 'Ben', 'a good one');
    await b.home.login(s.at, 'Ben', 'a good one'); await c.home.login(s.at, 'Anna', 'correct horse');
    expect([b.me.name, b.me.admin, b.services.length], ['Ben', false, 0]);
    expect([c.me.name, c.me.admin, c.services.length], ['Anna', true, 0]);
  });

  test('an account made without a home goes to a new one, and opens everything on a second device', () async {
    final d = folder(), a = await device(['test'], d);
    expect([a.home.account, await a.home.logins()], [null, isEmpty]);
    a.savePerson(const Person(id: '0', name: 'Noor', face: 'sofa', color: 'Teal'));
    await expectLater(a.home.setLogin('0', 'Noor', '12345'), why('short'));
    await a.home.setLogin('0', 'Noor', 'correct horse');
    final ben = a.savePerson(const Person(name: 'Ben', face: 'duke'))!, kim = a.savePerson(const Person(name: 'Kim', face: 'fox'))!;
    await expectLater(a.home.setLogin(ben.id, ' noor', '123456'), why('name'));
    await a.home.setLogin(ben.id, 'Ben', '123456'); await a.home.setLogin(kim.id, 'Kim', '123456');
    await a.home.removeLogin(kim.id);
    // Never the password itself, and the name goes with the person.
    a.savePerson(a.people[1].but(name: 'Benny'));
    expect({for (final l in await a.home.logins()) l.who: l.name}, {'0': 'Noor', ben.id: 'Benny'});
    final it = a.homeFile['logins'] as Map;
    expect(readBackup(makeBackup(a.homeFile))['logins'], it);
    expect((it['0'] as Map).keys, unorderedEquals(['name', 'salt', 'rounds', 'stored']));
    expect(jsonEncode(a.homeFile).contains('correct horse'), false);

    expect((await a.home.at(s.at)).new_, true);
    await a.home.join(s.at);
    expect([a.home.joined, a.home.account, a.homeFile['logins'], a.me.name, a.me.face, a.me.color], [true, null, null, 'Noor', 'sofa', 'Teal']);
    expect({for (final l in await a.home.logins()) l.who: l.name}, {'0': 'Noor', ben.id: 'Benny'});

    final b = await device(), c = await device();
    expect(await b.home.login(s.at, 'noor', 'correct horse'), '0');
    expect([b.me.name, b.me.face, b.home.admin, b.services.length], ['Noor', 'sofa', true, 1]);
    expect(await c.home.login(s.at, 'Benny', '123456'), ben.id);
    expect([c.me.name, c.home.admin], ['Benny', false]);
  });

  test('a home that is not new keeps what it has: the account of the device gives way', () async {
    final a = await device(), b = await device();
    a.savePerson(const Person(id: '0', name: 'Anna', face: 'sofa'));
    await a.home.setUp(s.at, 'Anna', 'correct horse');
    b.savePerson(const Person(id: '0', name: 'Sam', face: 'duke'));
    await b.home.setLogin('0', 'Sam', 'something else');
    final kim = b.savePerson(const Person(name: 'Kim', face: 'fox'))!;
    await b.home.setLogin(kim.id, 'Kim', '123456');
    await expectLater(b.home.join(s.at), why('code'));
    expect([b.home.joined, b.home.account], [false, 'Sam']);
    await joinWith(a, b, s);
    expect({for (final l in await b.home.logins()) l.who: l.name}, {'0': 'Anna', kim.id: 'Kim'});
    expect(b.homeFile['logins'], null);
    await expectLater((await device()).home.login(s.at, 'Sam', 'something else'), why('login'));
  });

  test('the home with an account and only this device, off and on again: it comes back in without a code', () async {
    final d = folder(), here = HomeHere.one;
    addTearDown(() async { await here.stop(); HomeHere.one = HomeHere(); });
    await here.begin(d.path, port: await free());
    await here.start();
    final a = await device();
    await a.home.setUp(here.own, 'Noor', 'correct horse');
    for (var i = 0; i < 2; i++) {
      await a.home.leave(); await here.stop();
      await here.start();
      expect((await a.home.at(here.own)).new_, false);
      await a.home.join(here.own);
      expect([a.home.joined, a.me.name, [for (final l in await a.home.logins()) l.name], (await a.home.devices()).length], [true, 'Noor', ['Noor'], 1]);
    }
    // For this device only: another one still needs a code.
    HomeHere.one = HomeHere();
    try { await expectLater((await device()).home.join(here.own), why('code')); } finally { HomeHere.one = here; }
  });

  test('this computer is the home', () async {
    final d = folder(), at = await free(), here = HomeHere.one;
    addTearDown(() async { await here.stop(); HomeHere.one = HomeHere(); });
    expect(here.there, false);
    await here.begin(d.path, port: at);
    expect([here.there, here.on, here.address], [true, false, '']);
    final a = await device(['test']), b = await device();
    await here.start();
    await a.home.join(here.own);
    expect([here.on, a.home.joined, a.home.name], [true, true, 'LectusPlay Home']);
    await joinWithAt(a, b, here.own);
    expect(b.services.length, 1);
    // It ends: nobody answers, and nobody is removed.
    await a.home.leave(); await here.stop();
    expect([here.on, here.address], [false, '']);
    await expectLater(b.home.sync(), why('away'));
    expect(b.home.joined, true);
    // Again, with the same devices: this one comes in without a code.
    await here.start(); await a.home.join(here.own); await b.home.sync();
    expect((await a.home.devices()).length, 2);
    // An iPhone took the port away while the app slept: it is opened anew, and nothing happens while all is well.
    await here.awake(); await b.home.sync();
    await homeHereStop();
    await expectLater(b.home.sync(), why('away'));
    await here.awake();
    expect([here.on, here.why], [true, '']);
    await b.home.sync();
    // It starts with the app again; and the port can be taken.
    final next = HomeHere(), other = HomeHere();
    await next.begin(d.path, port: at);
    expect([next.on, next.why], [true, '']);
    await next.stop();
    final l = await ServerSocket.bind('127.0.0.1', at);
    await other.begin(d.path, port: at);
    expect([other.on, other.why], [false, '']);
    await expectLater(other.start(), why('port'));
    expect([other.on, other.busy], [false, false]);
    File('${d.path}/home/on').writeAsStringSync('');
    final third = HomeHere();
    await third.begin(d.path, port: at);
    expect(third.why, 'Another program uses port $at already.');
    await l.close();
  });
}

/// Everything at home, asked by a device of its own.
Future<Map<String, Object?>> _all(Server s, Real by) async {
  final x = await HomeLink.open(file: '${folder().path}/x.jsonl'), id = x.state().device;
  await x.join(address: s.at, code: (await by.home.code()).digits, key: '', name: 'Test', kind: 'tv');
  await x.sync_();
  final l = {for (final r in await x.records()) r.key: r.value};
  await by.home.letGo(id);
  return l;
}
Future<String> _rev(Server s, Real by) async => (File('${s.dir.path}/home.jsonl').readAsLinesSync().where((l) => l.startsWith('{"k"')).length).toString();
