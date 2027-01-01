@TestOn('linux')
@Timeout(Duration(seconds: 120))
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/care.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/home_sync.dart';
import 'package:lectusplay/real.dart';
import 'package:lectusplay/rust/api/home.dart' show NoHome;
import 'package:lectusplay/screens/care_guests.dart' show sharedOf;

import 'clean_up.dart';
import 'home_library.dart' show core;

// What the pages in lib/screens/care_*.dart ask, with the real library and core on two devices and the real LectusPlay Home. Needs ffmpeg.
// Build both first: apps/r.sh lectusplay/rust cargo build --release, and apps/r.sh home cargo build --release

Future<void> until(FutureOr<bool> Function() ok, String what) async {
  final end = DateTime.now().add(const Duration(seconds: 40));
  while (!await ok()) { if (DateTime.now().isAfter(end)) fail('waited too long: $what'); await Future<void>.delayed(const Duration(milliseconds: 50)); }
}

/// An engine that says it plays.
class Plays extends StillEngine {
  bool on = true;
  @override
  bool get playing => on;
  @override
  bool get waiting => false;
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  HttpOverrides.global = null;
  late final Directory root, all;
  late final int port;
  late final Process home;
  final said = StringBuffer();
  late final Real ada, lin;
  late final Care care;

  setUpAll(() async {
    root = await core();
    all = Directory.systemTemp.createTempSync('lectusplay-care');
    final made = await Process.run('python3', ['-c', 'import sys, pathlib; sys.path.insert(0, sys.argv[1]); from library_api_test import folder; folder(pathlib.Path(sys.argv[2]))', '${root.path}/tests', '${all.path}/films']);
    expect(made.exitCode, 0, reason: '${made.stderr}');
    final s = await ServerSocket.bind('127.0.0.1', 0); port = s.port; await s.close();
    // Never the usual port, never a look around for TVs, and nobody outside is asked.
    home = await Process.start('${root.path}/apps/home/target/release/lectusplay-home', ['--data', '${all.path}/data', '--port', '$port', '--films', '${all.path}/films'], environment: {'HOME_FOUND_PORT': '0', 'HOME_SCREENS': 'off', 'HOME_OUTSIDE': 'http://127.0.0.1:9'});
    unawaited(home.stderr.transform(utf8.decoder).forEach(said.write));
    await home.stdout.transform(utf8.decoder).firstWhere((l) => l.contains('running'));
    ada = await Real.start(Directory('${all.path}/ada'));
    ada.savePerson(ada.me.but(name: 'Ada'));
    await ada.home.join('127.0.0.1:$port');
    final bo = ada.savePerson(const Person(name: 'Lin'))!;
    await ada.home.sync();
    lin = await Real.start(Directory('${all.path}/lin'));
    await lin.home.join('127.0.0.1:$port', code: (await ada.home.code()).digits);
    await until(() => lin.people.any((p) => p.id == bo.id), 'the other person');
    lin.become(bo.id);
    care = Care(ada.home);
    ada.home.front(true); // as the open app does: it hears of new films
  });
  tearDownAll(() { ada.home.front(false); home.kill(ProcessSignal.sigkill); cleanUp(all); });

  Matcher why(String code) => throwsA(isA<NoHome>().having((e) => e.code, 'code', code));

  test('how it stands, and what happened', () async {
    expect(await care.version(), isNotEmpty);
    final d = await care.disks(); expect(d.first.all, greaterThan(d.first.free)); expect(d.first.free, greaterThan(0));
    final (l, _) = await care.log(); expect(l, isNotEmpty); expect(l.every((e) => e.words.isNotEmpty), isTrue);
    final (name, text) = await care.help(); expect(name, endsWith('.txt')); expect(text, isNot(contains('Lin')));
    final a = await care.away(); expect(a.state, isNotEmpty); expect(a.addresses, isNotEmpty); expect(a.devices, hasLength(2));
    await expectLater(care.setOwn(address: 'no address', on: true, proxies: const []), throwsA(isA<NoHome>()));
  });

  test('a copy: made, taken along, brought in again', () async {
    final before = await care.copies(), now = await care.copy();
    expect(now.all.length, before.all.length + 1); expect(now.last, isNotNull);
    final was = CareFiles.save;
    addTearDown(() => CareFiles.save = was);
    late List<int> file;
    CareFiles.save = (url, name) async { final c = HttpClient(); final r = await (await c.getUrl(Uri.parse(url))).close(); file = await r.expand((b) => b).toList(); c.close(); return r.statusCode == 200; };
    expect(await care.take(now.all.first, 'a long night'), isTrue);
    final at = await care.bring(CareFile('x', file.length, (a, b) async => Uint8List.fromList(file.sublist(a, b))), (_) {});
    await expectLater(care.bringEnd(at, 'a wrong night'), throwsA(isA<NoHome>()));
    expect((await care.bringEnd(at, 'a long night')).why, 'brought');
    expect((await care.throwAway((await care.copies()).all.firstWhere((c) => c.why == 'brought'))).all.length, now.all.length);
    expect((await care.setCopies(weekly: false)).weekly, isFalse);
    await care.setCopies(weekly: true);
  });

  test('a copy is put back: people and lists are as they were then', () async {
    final c = (await care.copy()).all.first, before = (await care.copies()).back;
    ada.savePerson(const Person(name: 'Later')); await ada.home.sync();
    await care.putBack(c);
    await until(() async { try { final b = (await care.copies()).back; return b != null && b != before && b.$2; } on NoHome { return false; } }, 'that Home is back');
    await until(() async { try { await ada.home.sync(); } on NoHome { return false; } return !ada.people.any((p) => p.name == 'Later'); }, 'that the person is gone here, too');
    expect(ada.people.map((p) => p.name), ['Ada', 'Lin']); expect((await care.copies()).all.any((c) => c.why == 'back'), isTrue);
  });

  test('keys and news', () async {
    final key = await care.makeKey('Garden screen', {'now'});
    expect((await care.keys()).$1.single.name, 'Garden screen');
    final c = HttpClient(), q = await c.getUrl(Uri.parse('http://127.0.0.1:$port/v1/care/watched')); q.headers.set('Authorization', 'Bearer $key');
    final r = await q.close(); await r.drain<void>(); expect(r.statusCode, 200);
    await care.dropKey((await care.keys()).$1.single);
    c.close();
    final heard = <String>[], s = await HttpServer.bind('127.0.0.1', 0);
    s.listen((q) async { heard.add(await utf8.decodeStream(q)); await q.response.close(); });
    final secret = await care.makeHook(name: 'Light', url: 'http://127.0.0.1:${s.port}/', form: 'plain', events: {'plays'});
    expect(secret, isNotEmpty);
    final h = (await care.hooks()).$1.single;
    expect(await care.testHook(h), isNull); expect(heard, hasLength(1));
    await care.changeHook(h, {'on': false}); expect((await care.hooks()).$1.single.on, isFalse);
    await care.dropHook(h); expect((await care.hooks()).$1, isEmpty);
    await s.close(force: true);
  });

  test('a link to a film of Home, from the page of the film', () async {
    Item? film;
    await until(() async { film = (await ada.find('Copper Gate')).movies.firstOrNull; return film != null; }, 'the films');
    final x = await ada.item(film!.id), id = sharedOf(ada, x);
    expect(id, isNotNull, reason: x.id);
    final l = await care.invite(id!, days: 3, most: 2);
    expect(l.outside, isFalse); expect(ada.home.squares(l.link), isNotEmpty);
    final c = HttpClient(), r = await (await c.getUrl(Uri.parse(l.link).replace(host: '127.0.0.1', port: port))).close(); await r.drain<void>(); expect(r.statusCode, 200); c.close();
    final g = (await care.guests()).single; expect([g.name, g.most], ['The Copper Gate', 2]);
    await care.takeBack(g); expect(await care.guests(), isEmpty);
    final show = (await ada.find('Lantern Street')).shows.first; expect(sharedOf(ada, show), isNotNull);
    await care.takeBack((await () async { await care.invite(sharedOf(ada, show)!, days: 1, most: 1); return care.guests(); }()).single);
  });

  test('who watches now is told by the app itself', () async {
    final film = (await ada.find('Copper Gate')).movies.first, e = Plays();
    deck.adopt(e, Playing('x', title: film.name, item: film));
    await until(() async => (await care.watched()).now.any((p) => p.name == film.name && p.who == ada.me.id && !p.paused), 'that it plays');
    e.on = false;
    await until(() async => (await care.watched()).now.any((p) => p.paused), 'that it stands');
    deck.close();
    await until(() async => (await care.watched()).now.isEmpty, 'that it ended');
    await care.leaveOut({lin.me.id}); expect((await care.watched()).off, {lin.me.id}); await care.leaveOut({});
  });

  test('a second admin, and the last one stays', () async {
    expect([lin.me.name, lin.me.admin, mayCare(lin, lin.home)], ['Lin', false, false]);
    await care.setAdmin(lin.me.id, true);
    await until(() async { await lin.home.sync(); return lin.me.admin && lin.home.admin; }, 'the right');
    expect([for (final p in ada.people) if (p.admin) p.name], ['Ada', 'Lin']); expect(mayCare(lin, lin.home), isTrue);
    await care.setAdmin(lin.me.id, false);
    await until(() async { await lin.home.sync(); return !lin.me.admin; }, 'that it is gone');
    await expectLater(care.setAdmin(ada.me.id, false), why('last'));
  });
}
