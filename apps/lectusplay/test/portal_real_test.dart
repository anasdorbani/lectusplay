@TestOn('linux')
@Timeout(Duration(seconds: 60))
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show ExternalLibrary;
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/real.dart';
import 'package:lectusplay/rust/frb_generated.dart';

import 'clean_up.dart';

/// A Stalker portal with the real core: signing in, lists, where things play, the guide and the archive.
void main() {
  late Process tv;
  late Real lib;
  late String at;
  final dir = Directory.systemTemp.createTempSync('lectusplay-portal');
  setUpAll(() async {
    var d = Directory(Platform.environment['LECTUSPLAY_ROOT'] ?? Directory.current.path);
    while (!File('${d.path}/tests/fake_tv.py').existsSync()) { d = d.parent; }
    await RustLib.init(externalLibrary: ExternalLibrary.open(Platform.environment['LECTUSPLAY_BRIDGE'] ?? '${d.path}/apps/lectusplay/rust/target/release/liblectusplay_bridge.so'));
    final s = await ServerSocket.bind('127.0.0.1', 0), port = s.port;
    await s.close();
    at = 'http://127.0.0.1:$port';
    tv = await Process.start('python3', ['${d.path}/tests/fake_tv.py', 'lists'], environment: {'PORT': '$port'});
    unawaited(tv.stderr.drain<void>());
    await tv.stdout.transform(utf8.decoder).firstWhere((l) => l.contains('ready'));
    lib = await Real.start(dir);
  });
  tearDownAll(() { tv.kill(ProcessSignal.sigkill); cleanUp(dir); });

  test('a MAC address is a login', () async {
    final no = await lib.signIn(SignIn.xtream(['$at/c/'], '00:1A:79:00:00:09', '')).toList();
    expect(no.last.last.note, contains('MAC address'));
    expect(lib.services, isEmpty);
    final l = await lib.signIn(SignIn.xtream(['$at/c/'], '00:1A:79:00:00:01', '')).toList();
    expect(l.last.any((x) => x.failed), isFalse, reason: '${[for (final x in l.last) '${x.name} ${x.note}']}');
    final s = lib.services.single;
    expect([s.kind, s.about, s.channels > 10, s.movies > 10, s.shows > 2], ['xtream', 'Stalker portal', true, true, true]);
  });

  test('everything plays', () async {
    final found = await lib.find('metropolis'), film = await lib.item(found.movies.first.id), p = await lib.open(item: film);
    expect(p.url, startsWith('$at/movie/portal/x/1'));
    expect('${p.headers}', contains('MAG200'));
    final show = await lib.item((await lib.find("keeper's log")).shows.first.id), e = await lib.episodes(show, 2);
    expect(e.length, greaterThan(3));
    expect((await lib.open(item: show, episode: e.first)).url, '$at/series/portal/x/500201.mp4');
    final tide = await lib.item((await lib.find('tidemark')).shows.first.id);
    expect((await lib.open(item: tide, episode: (await lib.episodes(tide, 1))[1])).url, '$at/movie/portal/x/7002.mp4');
  });

  test('channels, their guide, and what they keep', () async {
    final all = await lib.channels(), kept = all.firstWhere((c) => c.replayDays > 0), plain = all.firstWhere((c) => c.replayDays == 0);
    for (final c in [kept, plain]) { expect((await lib.open(channel: c)).url, '$at/live/portal/x/${c.id.split(':').last}.ts'); }
    expect((await lib.guide(plain)).any((p) => p.end.isAfter(DateTime.now())), isTrue);
    final g = await lib.guide(kept), old = g.firstWhere((p) => p.end.isBefore(DateTime.now().subtract(const Duration(hours: 20))));
    expect(g.any((p) => p.start.isAfter(DateTime.now())), isTrue);
    expect((await lib.replay(kept, old)).url, contains('/timeshift/portal/x/30/'));
  });
}
