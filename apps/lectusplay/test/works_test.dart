@TestOn('linux')
@Timeout(Duration(seconds: 60))
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show ExternalLibrary;
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/browse.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/real.dart';
import 'package:lectusplay/rust/frb_generated.dart';

import 'clean_up.dart';

/// A service that lists a show once for each language, under the name it has there: one card for a work.
void main() {
  late Process tv;
  late Real lib;
  final dir = Directory.systemTemp.createTempSync('lectusplay-works');
  setUpAll(() async {
    var d = Directory(Platform.environment['LECTUSPLAY_ROOT'] ?? Directory.current.path);
    while (!File('${d.path}/tests/fake_tv.py').existsSync()) { d = d.parent; }
    await RustLib.init(externalLibrary: ExternalLibrary.open(Platform.environment['LECTUSPLAY_BRIDGE'] ?? '${d.path}/apps/lectusplay/rust/target/release/liblectusplay_bridge.so'));
    final s = await ServerSocket.bind('127.0.0.1', 0), port = s.port;
    await s.close();
    tv = await Process.start('python3', ['${d.path}/tests/fake_tv.py'], environment: {'PORT': '$port'});
    unawaited(tv.stderr.drain<void>());
    await tv.stdout.transform(utf8.decoder).firstWhere((l) => l.contains('ready'));
    lib = await Real.start(dir);
    final l = await lib.signIn(SignIn.xtream(['http://127.0.0.1:$port'], 'tongues', 'x')).toList();
    expect(l.last.any((x) => x.failed), isFalse);
  });
  tearDownAll(() { tv.kill(ProcessSignal.sigkill); cleanUp(dir); });

  Future<Set<String>> shows() async => {for (final i in (await lib.pages.page(Kind.show, const Ask(all: true), count: 99)).items) i.name};

  test('one card for a work, in the language of the person', () async {
    final l = await shows();
    expect(l, containsAll(['Harbour Lights', 'Harbour Valley', 'Night Ferry', 'Old Quay', 'Fog 1', 'Fog 2']));
    for (final n in ['Luces: gente del puerto', 'Liman Vadisi', 'Gece Vapuru', 'Vieux Quai']) { expect(l, isNot(contains(n))); }
    for (final s in await lib.pages.shelves(Kind.show)) {
      final names = [for (final i in s.items) '${i.name} ${i.year}'];
      expect(names.toSet().length, names.length, reason: s.name);
    }
    lib.choose('language', 'Spanish');
    for (var i = 0; i < 100 && !(await shows()).contains('Luces: gente del puerto'); i++) { await Future<void>.delayed(const Duration(milliseconds: 50)); }
    final es = await shows();
    expect(es, contains('Luces: gente del puerto'));
    expect(es, isNot(contains('Harbour Lights')));
    expect(es, contains('Night Ferry'), reason: 'not in Spanish: in English');
  });
}
