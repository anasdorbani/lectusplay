import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/demo_library.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/library_admin.dart';
import 'package:lectusplay/limits.dart';
import 'package:lectusplay/moving.dart';
import 'package:lectusplay/parts.dart';
import 'package:lectusplay/screens/lib_add.dart';
import 'package:lectusplay/screens/lib_edit.dart';
import 'package:lectusplay/screens/lib_need.dart';
import 'package:lectusplay/screens/lib_picture.dart';
import 'package:lectusplay/screens/moving.dart';
import 'package:lectusplay/screens/moving_who.dart';
import 'package:lectusplay/screens/settings.dart';
import 'package:material_ui/material_ui.dart';

import 'care_test.dart' show House, field, shut, show, tap, wait;
import 'look.dart';

// Settings, Library: its folders, titles nobody is sure about, changing a title, and moving over from another server.

House house({bool calm = false, bool pin = false, List<String> names = const ['Sam', 'Noor', 'Alex', 'Kids']}) { final h = House(names: names); demoLibrary(h.home, at, h.people, calm: calm); if (pin) h.setPin(h.me.id, '1234'); return h; }
final at = DateTime(2026, 12, 28, 20, 59);
const settings = SettingsScreen(page: 'library'), sizes = [('phone', phone), ('tablet', tablet), ('computer', computer)];
Item get general => Demo.films[1];

/// Everything it was told to do, without the questions.
List<String> did(House h) => [for (final s in h.home.said) if (s.contains('/v1/library') || s.contains('/v1/moving')) s];

void main() {
  setUp(() { deck = Deck(); Engine.others.clear(); });

  group('pictures', () {
    Future<void> page(WidgetTester t, String name, Size s, Widget w, [Future<void> Function()? then]) async { await look(t, 'lib-$name', s, library: house(), home: w, then: () async { await wait(t); await then?.call(); }); await shut(t); }
    for (final (n, s) in sizes) {
      testWidgets('library on $n', (t) => page(t, 'folders-$n', s, settings));
      testWidgets('more on $n', (t) => page(t, 'more-$n', s, settings, () => tap(t, 'More')));
      testWidgets('one folder on $n', (t) => page(t, 'folder-$n', s, settings, () => tap(t, 'Shows')));
      testWidgets('kinds on $n', (t) => page(t, 'kind-$n', s, const KindScreen()));
      testWidgets('places on $n', (t) => page(t, 'place-$n', s, const PlaceScreen(FolderKind.films, from: '/media/movies')));
      testWidgets('need on $n', (t) => page(t, 'need-$n', s, const NeedScreen()));
      testWidgets('change on $n', (t) => page(t, 'change-$n', s, ChangeScreen(general, 'a1')));
      testWidgets('take apart on $n', (t) => page(t, 'part-$n', s, ChangeScreen(general, 'a1'), () => tap(t, 'Take apart')));
      testWidgets('join on $n', (t) => page(t, 'join-$n', s, ChangeScreen(general, 'a1'), () => tap(t, 'Join with')));
      testWidgets('pictures on $n', (t) => page(t, 'picture-$n', s, const PictureScreen('a1')));
      testWidgets('smaller on $n', (t) => page(t, 'smaller-$n', s, const SettingsScreen(page: 'home'), () => tap(t, 'Smaller movies')));
      testWidgets('moving from on $n', (t) => page(t, 'from-$n', s, const MovingScreen(), () async { await t.enterText(field('Address'), 'old.example:8096'); await t.pump(const Duration(seconds: 1)); await wait(t); }));
      testWidgets('who on $n', (t) => page(t, 'who-$n', s, const WhoScreen()));
      testWidgets('what on $n', (t) => page(t, 'what-$n', s, const WhoScreen(), () => tap(t, 'Go on')));
      testWidgets('on its way and over on $n', (t) async {
        final h = house();
        h.home.answers['POST /v1/moving/start']!(null);
        await look(t, 'lib-run-$n', s, library: h, home: const MovingScreen(), then: () => wait(t));
        await look(t, 'lib-end-$n', s, library: h, home: const MovingScreen(), then: () async { for (var i = 0; i < 14; i++) { await t.pump(const Duration(seconds: 1)); await wait(t); } });
        await tap(t, '31 titles'); expect(tester(t), isNull);
        await shut(t);
      }, skip: true);
      testWidgets('moving on $n', (t) async {
        final h = house();
        h.home.answers['POST /v1/moving/start']!(null);
        await look(t, 'lib-run-$n', s, library: h, home: const MovingScreen(), then: () => wait(t));
        await shut(t);
      });
      testWidgets('moved on $n', (t) async {
        final h = house();
        h.home.answers['POST /v1/moving/start']!(null);
        for (var i = 0; i < 14; i++) { h.home.answers['GET /v1/moving']!(null); }
        await look(t, 'lib-end-$n', s, library: h, home: const MovingScreen(), then: () => wait(t));
        await look(t, 'lib-left-$n', s, library: h, home: const MovingScreen(), then: () async { await wait(t); await tap(t, '4 titles'); });
        await shut(t);
      });
    }
  });
}

Object? tester(WidgetTester t) => t.takeException();
