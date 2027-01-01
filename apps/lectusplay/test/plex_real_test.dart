@TestOn('linux')
@Timeout(Duration(seconds: 60))
library;

import 'dart:async';
import 'dart:convert';
import 'dart:ffi';
import 'dart:io';

import 'package:ffi/ffi.dart'; // ignore: depend_on_referenced_packages
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show ExternalLibrary;
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/real.dart';
import 'package:lectusplay/rust/frb_generated.dart';

import 'clean_up.dart';

// Plex with the real library and the real core: tests/fake_plex.py is plex.tv and a server.
void main() {
  late final String at;
  late final Process fake;
  final dir = Directory.systemTemp.createTempSync('lectusplay-plex');

  Future<dynamic> get(String path, [Map<String, String> headers = const {}]) async {
    final c = HttpClient();
    try { final q = await c.getUrl(Uri.parse(path.startsWith('http') ? path : '$at/test/$path')); headers.forEach(q.headers.set); final a = await q.close(); final b = await a.fold(<int>[], (l, x) => l..addAll(x)); return path.startsWith('http') ? (a.statusCode, b.length) : jsonDecode(utf8.decode(b)); } finally { c.close(force: true); }
  }

  setUpAll(() async {
    var d = Directory(Platform.environment['LECTUSPLAY_ROOT'] ?? Directory.current.path);
    while (!File('${d.path}/tests/fake_tv.py').existsSync()) { d = d.parent; }
    await RustLib.init(externalLibrary: ExternalLibrary.open(Platform.environment['LECTUSPLAY_BRIDGE'] ?? '${d.path}/apps/lectusplay/rust/target/release/liblectusplay_bridge.so'));
    final s = await ServerSocket.bind('127.0.0.1', 0), port = s.port;
    await s.close();
    fake = await Process.start('python3', ['${d.path}/tests/fake_plex.py'], environment: {'PORT': '$port'});
    unawaited(fake.stderr.drain<void>());
    await fake.stdout.transform(utf8.decoder).firstWhere((l) => l.contains('ready'));
    at = 'http://127.0.0.1:$port';
    // The core asks this one in place of plex.tv.
    final say = DynamicLibrary.process().lookupFunction<Int32 Function(Pointer<Utf8>, Pointer<Utf8>, Int32), int Function(Pointer<Utf8>, Pointer<Utf8>, int)>('setenv');
    say('LECTUSPLAY_PLEX'.toNativeUtf8(), at.toNativeUtf8(), 1);
  });
  tearDownAll(() { fake.kill(ProcessSignal.sigkill); cleanUp(dir); });
  tearDown(() async { deck.close(); await deck.quiet(); });

  test('signs in with a code, and everything of it is there, also after a start', () async {
    final l = await Real.start(dir), d = l.door(), code = await d.plexStart(), waits = d.plexWait();
    await get('approve?code=$code');
    expect([for (final p in (await waits)!) (p.name, p.password)], [('Ada', false), ('Bo', true)]);
    await expectLater(d.plexServers(person: 1, pin: '1'), throwsA('That PIN is not right.'));
    final servers = await d.plexServers();
    expect([for (final s in servers) (s.place.name, s.there)], [('Shelf', true), ('Cabin', false)]);
    final s = servers.first, steps = await l.signIn(SignIn.other(Source.media(s.place, s.pass, ways: s.ways))).toList();
    expect(steps.last.where((x) => x.failed).map((x) => x.note), isEmpty);
    final it = l.services.single;
    expect([it.kind, it.about, it.movies, it.shows], ['plex', 'Ada', 10, 2]);

    // Its places, with the pictures that need a key.
    final end = DateTime.now().add(const Duration(seconds: 15));
    while (l.resume.length < 3 && DateTime.now().isBefore(end)) { await Future<void>.delayed(const Duration(milliseconds: 30)); }
    expect({for (final r in l.resume) r.item.name}, {'Nosferatu', "The Keeper's Log", 'First Light'}); // the last one only for what comes next
    final m = await l.item((await l.find('Metropolis')).movies.first.id);
    expect(m.versions, hasLength(2));
    expect(((await get(m.poster)) as (int, int)).$1, 200);

    // The file itself, a smaller stream, and what the server hears.
    final p = await l.open(item: m, version: m.versions.last), small = await l.inSize(p, 4000000);
    expect([p.more!.makes, p.more!.converted, small.more!.converted, small.url.contains('start.m3u8')], [true, false, true, true]);
    expect([((await get(p.url, p.headers)) as (int, int)).$1, ((await get(small.url, small.headers)) as (int, int)).$1], [200, 200]);
    l.watched(p, const Duration(minutes: 40), const Duration(minutes: 149));
    await l.settled();

    // The key is in the file of the app, which nobody else may read, and in no list.
    final key = s.pass.token;
    for (final f in dir.listSync(recursive: true).whereType<File>()) {
      if (f.path.endsWith('lectusplay.json')) { expect(f.statSync().mode & 0x3f, 0); continue; }
      expect(latin1.decode(f.readAsBytesSync()).contains(key), isFalse, reason: f.path);
    }
    final again = await Real.start(dir), n = await again.item((await again.find('Metropolis')).movies.first.id);
    expect([again.services.single.kind, ((await get(n.poster)) as (int, int)).$1], ['plex', 200]);
    expect(again.login(again.services.single.id)!.other!.kind, 'plex');
  });
}
