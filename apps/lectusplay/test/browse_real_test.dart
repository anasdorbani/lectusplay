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
import 'package:lectusplay/loading.dart';
import 'package:lectusplay/real.dart';
import 'package:lectusplay/rust/frb_generated.dart';

import 'clean_up.dart';

/// Rows, filters, history and the loading mark with the real core and the pretend service.
void main() {
  late Process tv;
  late Real lib;
  final dir = Directory.systemTemp.createTempSync('lectusplay-browse');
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
    final l = await lib.signIn(SignIn.xtream(['http://127.0.0.1:$port'], 'tester', 'x')).toList();
    expect(l.last.any((x) => x.failed), isFalse);
  });
  tearDownAll(() { tv.kill(ProcessSignal.sigkill); cleanUp(dir); });

  test('every row is what its name says, and its filter finds the same', () async {
    for (final k in [Kind.movie, Kind.show]) {
      final l = await lib.pages.shelves(k);
      expect(l, isNotEmpty);
      for (final s in l) {
        expect(s.items.isNotEmpty || s.apps.isNotEmpty, isTrue, reason: s.name);
        expect(s.items.every((i) => i.kind == k), isTrue, reason: s.name);
        final a = s.ask;
        if (a == null) continue;
        final p = await lib.pages.page(k, a);
        expect(p.count, greaterThanOrEqualTo(s.items.length), reason: s.name);
        if (a.sort == 0) expect(p.items.map((i) => i.id), containsAll(s.items.take(3).map((i) => i.id)), reason: s.name);
      }
    }
  });

  test('choices count what they find, and pages follow each other', () async {
    final c = await lib.pages.choices(Kind.movie);
    expect(c.categories, isNotEmpty);
    for (final g in c.categories.take(4)) { expect((await lib.pages.page(Kind.movie, Ask(category: g))).count, g.count, reason: g.name); }
    final all = await lib.pages.page(Kind.movie, const Ask(all: true), count: 5), next = await lib.pages.page(Kind.movie, const Ask(all: true), from: 5, count: 5);
    expect({...all.items.map((i) => i.id), ...next.items.map((i) => i.id)}.length, all.items.length + next.items.length);
    final names = [for (final i in (await lib.pages.page(Kind.movie, const Ask(all: true, sort: 2))).items) i.name.toLowerCase()];
    expect(names, isNotEmpty);
  });

  test('watched, history and forgetting', () async {
    final i = (await lib.pages.page(Kind.movie, const Ask(all: true))).items.first;
    lib.pages.mark(i, true);
    expect(lib.pages.watchedAll(i.id), isTrue);
    expect(lib.pages.history.map((b) => b.item.id), contains(i.id));
    lib.pages.mark(i, false);
    expect(lib.pages.watchedAll(i.id), isFalse);
    lib.pages.mark(i, true);
    lib.pages.forgetTitle(i.id);
    expect(lib.pages.history.map((b) => b.item.id), isNot(contains(i.id)));
  });

  test('the loading mark followed the sign in', () {
    expect(Loading.one.busy, isFalse);
    expect(Loading.one.run?.over, isTrue);
    expect(Loading.one.wrong, isNull);
  });
}
