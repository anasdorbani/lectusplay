@TestOn('linux')
library;

import 'dart:async';
import 'dart:io';
import 'dart:math';

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:lectusplay/parts.dart';

/// Pictures that Home has not fetched from outside yet.
void main() {
  late HttpServer server;
  final asked = <String, int>{};
  var from = 1 << 30; // the first question that gets the picture
  setUpAll(() async {
    HttpOverrides.global = null;
    final b = Directory('assets').listSync(recursive: true).whereType<File>().firstWhere((f) => f.path.endsWith('.png')).readAsBytesSync();
    server = await HttpServer.bind('127.0.0.1', 0);
    unawaited(server.forEach((r) async {
      final n = asked.update(r.uri.path, (n) => n + 1, ifAbsent: () => 1);
      if (n >= from) { r.response..headers.contentType = ContentType('image', 'png')..add(b); } else { r.response.statusCode = 404; }
      await r.response.close();
    }));
  });
  tearDownAll(() => server.close(force: true));
  setUp(asked.clear);

  Future<void> calm(WidgetTester t) async { for (var i = 0; i < 4; i++) { await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 60))); await t.pump(); } }
  Future<void> show(WidgetTester t, String path) async {
    await t.pumpWidget(Directionality(textDirection: TextDirection.ltr, child: Pic('http://127.0.0.1:${server.port}$path', width: 100, other: const Text('stand-in'))));
    await calm(t);
  }
  Future<void> later(WidgetTester t, int seconds) async { await t.pump(Duration(seconds: seconds)); await calm(t); await t.pump(const Duration(milliseconds: 300)); }
  bool there(WidgetTester t) => t.widgetList<RawImage>(find.byType(RawImage)).any((i) => i.image != null);

  for (final path in ['/media/Items/aa/Images/Primary', '/web/p/abcdef']) {
    testWidgets('comes when it is there, $path', (t) async {
      from = 3;
      await show(t, path);
      expect([asked[path], there(t)], [1, false]);
      expect(find.text('stand-in'), findsOneWidget);
      await later(t, 5);
      expect([asked[path], there(t)], [2, false]);
      expect(find.text('stand-in'), findsOneWidget);
      await later(t, 11);
      expect([asked[path], there(t)], [3, true]);
      await t.pumpWidget(const SizedBox());
      await t.pump(const Duration(seconds: 20));
    });
    testWidgets('is asked for a few times only, and again when it is shown again, $path', (t) async {
      from = 1 << 30;
      await show(t, '$path/no');
      for (var i = 0; i < 6; i++) { await later(t, 40); }
      expect(asked['$path/no'], 4);
      await t.pumpWidget(const SizedBox());
      from = 5;
      await show(t, '$path/no');
      expect([asked['$path/no'], there(t)], [5, true]);
      await t.pumpWidget(const SizedBox());
      await t.pump(const Duration(seconds: 20));
    });
  }
  testWidgets('one of another service is asked for once', (t) async {
    from = 1 << 30;
    await show(t, '/posters/1.jpg');
    for (var i = 0; i < 3; i++) { await later(t, 40); }
    expect(asked['/posters/1.jpg'], 1);
    await t.pumpWidget(const SizedBox());
    await t.pump(const Duration(seconds: 20));
  });

  // Fade paints on at most 100 dots, since some phones break a larger gradient off half way; what is seen has to be the same.
  testWidgets('a glow painted small looks like the large one', (t) async {
    const glow = RadialGradient(center: Alignment(.36, -1), radius: .78, colors: [Color(0xFF4C1D95), Color(0xF24A1A92), Color(0x804A1A92), Color(0x004A1A92)], stops: [0, .38, .62, 1]);
    const line = LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter, colors: [Color(0xFF4C1D95), Color(0x004A1A92)]);
    for (final size in const [Size(700, 400), Size(300, 580)]) {
      for (final g in const <Gradient>[glow, line]) {
        final seen = <List<int>>[];
        for (final w in [Fade(g), DecoratedBox(decoration: BoxDecoration(gradient: g))]) {
          final key = GlobalKey();
          await t.pumpWidget(Align(alignment: Alignment.topLeft, child: RepaintBoundary(key: key, child: SizedBox.fromSize(size: size, child: w))));
          await t.runAsync(() async { final i = await (key.currentContext!.findRenderObject()! as RenderRepaintBoundary).toImage(); seen.add((await i.toByteData())!.buffer.asUint8List()); });
        }
        var far = 0;
        for (var i = 0; i < seen[0].length; i += 97) { far = max(far, (seen[0][i] - seen[1][i]).abs()); }
        expect(far, lessThan(5), reason: '${g.runtimeType} at $size');
        expect(seen[0].any((b) => b > 100), isTrue);
      }
    }
  });
}
