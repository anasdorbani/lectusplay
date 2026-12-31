@TestOn('linux')
library;

import 'dart:async';
import 'dart:io';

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
}
