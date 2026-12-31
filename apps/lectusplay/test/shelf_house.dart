import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/demo_home.dart';
import 'package:lectusplay/demo_shelf.dart';
import 'package:lectusplay/home_sync.dart';
import 'package:lectusplay/main.dart';
import 'package:lectusplay/parts.dart';
import 'package:material_ui/material_ui.dart';

import 'look.dart';

// What the tests of photos, books, audiobooks and podcasts have in common.

final at = DateTime(2026, 12, 28, 14, 20);

/// Sample films, and a Home with photos and books.
class House extends Demo implements HomeHost {
  House({bool long = false, bool empty = false, String on = '', DateTime? now}) : super(at: now ?? at) { demoShelf(home, now ?? at, long: long, empty: empty); if (on.isNotEmpty) choose('yours', on); }
  @override
  final DemoHome home = DemoHome();
  @override
  dynamic noSuchMethod(Invocation i) => super.noSuchMethod(i);
}

Finder press(String label) => find.byWidgetPredicate((w) => (w is Press && (w.label ?? '').startsWith(label)) || w is Round && w.label == label).hitTestable();
Future<void> wait(WidgetTester t, [int n = 8]) async { for (var i = 0; i < n; i++) { await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 5))); await t.pump(const Duration(milliseconds: 120)); } }
Future<void> tap(WidgetTester t, String label) async { final f = press(label); expect(f, findsWidgets, reason: label); await t.tap(f.last); await wait(t); }
Future<void> key(WidgetTester t, LogicalKeyboardKey k) async { await t.sendKeyEvent(k); await wait(t, 6); }

Future<void> show(WidgetTester t, Widget home, House lib, {Size size = computer, double text = 1, bool touch = false}) async {
  debugDefaultTargetPlatformOverride = touch ? TargetPlatform.iOS : TargetPlatform.linux;
  t.view.physicalSize = size; t.view.devicePixelRatio = 1; t.platformDispatcher.textScaleFactorTestValue = text;
  addTearDown(t.view.reset); addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
  await t.runAsync(fonts);
  await t.pumpWidget(LectusPlay(library: lib, home: home));
  await wait(t);
}
Future<void> shut(WidgetTester t) async { await t.pumpWidget(const SizedBox()); await t.pump(const Duration(seconds: 6)); debugDefaultTargetPlatformOverride = null; }
