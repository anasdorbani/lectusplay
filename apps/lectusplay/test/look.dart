import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/faces.dart';
import 'package:lectusplay/main.dart';

const phone = Size(390, 844), flat = Size(844, 390), tablet = Size(1180, 820), upright = Size(820, 1180), computer = Size(1440, 900), small = Size(1280, 800), large = Size(2560, 1440);

/// Every size a page is looked at in.
const sizes = [('phone', phone), ('flat', flat), ('tablet', tablet), ('upright', upright), ('computer', computer), ('small', small), ('large', large)];

Future<void> fonts() async {
  final f = FontLoader('Schibsted');
  for (final w in ['500', '600', '700']) { f.addFont(File('assets/fonts/$w.ttf').readAsBytes().then((b) => ByteData.sublistView(b))); }
  await f.load();
  await Faces.one.load(); // the profile pictures
}

/// With [still] the picture is taken in the middle of what [then] began.
/// Opens [home] at [size], lets pictures load, and saves what it looks like to build/look/[name].png. Fails on any overflow or error.
Future<void> look(WidgetTester t, String name, Size size, {Widget? home, Library? library, Future<void> Function()? then, bool still = false, int? at, double? sharp}) async {
  debugDefaultTargetPlatformOverride = size == computer || size == small || size == large ? TargetPlatform.linux : TargetPlatform.iOS;
  t.view.physicalSize = size * (sharp ?? 1.5); t.view.devicePixelRatio = sharp ?? 1.5;
  if (size == phone) t.view.padding = t.view.viewPadding = const FakeViewPadding(top: 54 * 1.5, bottom: 26 * 1.5);
  addTearDown(t.view.reset);
  final key = GlobalKey();
  await t.runAsync(fonts);
  await t.pumpWidget(RepaintBoundary(key: key, child: LectusPlay(library: library ?? Demo(at: DateTime(2026, 12, 28, 20, 59)), home: home)));
  Future<void> settle() async { for (var i = 0; i < 6; i++) { await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 60))); await t.pump(const Duration(milliseconds: 250)); } }
  // Something that moves from the start: at this many milliseconds.
  if (at != null) { await t.pump(); await t.pump(Duration(milliseconds: at)); await t.pump(const Duration(microseconds: 1)); } else { await settle(); }
  if (then != null) { await then(); if (!still) await settle(); }
  await t.runAsync(() async {
    final image = await (key.currentContext!.findRenderObject()! as RenderRepaintBoundary).toImage(pixelRatio: sharp ?? (size.width > 1000 ? 1 : 1.5));
    final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
    await (await File('build/look/$name.png').create(recursive: true)).writeAsBytes(bytes!.buffer.asUint8List());
  });
  debugDefaultTargetPlatformOverride = null;
}
