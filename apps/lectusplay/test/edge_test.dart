@TestOn('linux')
library;

import 'dart:async';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/main.dart';
import 'package:lectusplay/screens/front.dart';
import 'package:lectusplay/screens/title.dart';

import 'look.dart';

/// The wide picture melts into the page. Where its edge lies between two dots it must not be seen as a line. Only the renderer of the real apps shows that one: flutter test --enable-impeller test/edge_test.dart
void main() {
  late HttpServer server;
  late String white;
  setUpAll(() async {
    HttpOverrides.global = null;
    server = await HttpServer.bind('127.0.0.1', 0);
    white = 'http://127.0.0.1:${server.port}/white.png';
    final paint = ui.PictureRecorder();
    Canvas(paint).drawColor(const Color(0xFFFFFFFF), BlendMode.src);
    final b = (await (await paint.endRecording().toImage(320, 180)).toByteData(format: ui.ImageByteFormat.png))!.buffer.asUint8List();
    unawaited(server.forEach((r) async { r.response..persistentConnection = false..headers.contentType = ContentType('image', 'png')..add(b); await r.response.close(); }));
  });
  tearDownAll(() => server.close(force: true));

  /// How bright every dot is, by row.
  Future<List<List<int>>> dots(WidgetTester t, Size size, double ratio, Widget page, {Library? library}) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.linux;
    t.view.physicalSize = size * ratio; t.view.devicePixelRatio = ratio;
    addTearDown(t.view.reset);
    await t.runAsync(fonts);
    final key = GlobalKey();
    await t.pumpWidget(RepaintBoundary(key: key, child: library == null ? Directionality(textDirection: TextDirection.ltr, child: page) : LectusPlay(library: library, home: page)));
    for (var i = 0; i < 8; i++) { await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 60))); await t.pump(const Duration(milliseconds: 250)); }
    late List<List<int>> l;
    await t.runAsync(() async {
      final image = await (key.currentContext!.findRenderObject()! as RenderRepaintBoundary).toImage(pixelRatio: ratio), w = image.width;
      final b = (await image.toByteData())!.buffer.asUint8List();
      l = [for (var y = 0; y < image.height; y++) [for (var x = 0; x < w; x++) (b[(y * w + x) * 4] + b[(y * w + x) * 4 + 1] + b[(y * w + x) * 4 + 2]) ~/ 3]];
    });
    debugDefaultTargetPlatformOverride = null;
    return l;
  }

  /// The brightest dot beside darker ones on both sides, near [x], in rows without words.
  int line(List<List<int>> l, int x) {
    var most = 0;
    for (final row in l) { for (var i = x - 4; i <= x + 4; i++) { final by = row[i] - (row[i - 2] > row[i + 2] ? row[i - 2] : row[i + 2]); if (by > most) most = by; } }
    return most;
  }

  for (final (w, ratio) in const [(1280.0, 1.0), (1280.0, 1.125), (1110.0, 1.0), (1283.0, 1.0), (1106.0, 1.0), (1366.0, 1.25), (1111.0, 1.5)]) {
    testWidgets('no line at the edge, $w by $ratio', (t) async {
      final l = await dots(t, Size(w, 800), ratio, ColoredBox(color: const Color(0xFF000000), child: Stack(children: [Positioned(right: 0, top: 0, width: w * .82, height: 520, child: Cinema(white))])));
      final x = (w * .18 * ratio).floor(), low = (520 * ratio).floor();
      expect(l[100][l[100].length - 9], greaterThan(150), reason: 'the picture is not there');
      expect(line(l, x), lessThan(4));
      // Below as well.
      for (var y = low - 3; y <= low + 2; y++) { expect(l[y][l[y].length - 9], lessThan(8), reason: 'row $y'); }
    });
  }

  testWidgets('nor on the first page and on the page of a film', (t) async {
    final film = Item(id: 'w', kind: Kind.movie, name: 'White', poster: '', wide: white, year: 1927, plot: 'Snow.');
    for (final page in [Front(wide: true, lead: [Slot(item: film)], lanes: const []), TitleScreen(film)]) {
      final l = await dots(t, const Size(1280, 800), 1.125, page, library: Demo(at: DateTime(2026, 12, 28, 20, 59)));
      expect(l[60][l[60].length - 9], greaterThan(100), reason: 'the picture is not there');
      expect(line(l.sublist(0, 60), (1280 * .18 * 1.125).floor()), lessThan(4));
      await t.pumpWidget(const SizedBox());
    }
  });
}
