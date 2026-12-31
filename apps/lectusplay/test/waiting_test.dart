import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/main.dart';
import 'package:lectusplay/parts.dart';
import 'package:lectusplay/screens/player.dart';
import 'package:lectusplay/screens/season.dart';
import 'package:lectusplay/screens/title.dart';

import 'look.dart';

/// Play is pressed before the episodes are there: the press counts.
void main() {
  final keeper = Demo.showsAll[0];
  Future<Late> open(WidgetTester t, Widget page) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.linux;
    t.view.physicalSize = computer; t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    final lib = Late();
    await t.pumpWidget(LectusPlay(library: lib, home: page));
    await t.pump(const Duration(milliseconds: 400));
    return lib;
  }
  MainButton button(WidgetTester t) => t.widget<MainButton>(find.byType(MainButton).first);
  Future<void> on(WidgetTester t) async { for (var i = 0; i < 4; i++) { await t.pump(const Duration(milliseconds: 200)); } }
  Future<void> close(WidgetTester t) async { await t.pumpWidget(const SizedBox()); await t.pump(const Duration(seconds: 5)); debugDefaultTargetPlatformOverride = null; }

  for (final (name, page) in [('show', TitleScreen(keeper)), ('season', SeasonScreen(keeper, 1))]) {
    testWidgets('a $name begins as soon as its episodes are there', (t) async {
      final lib = await open(t, page);
      expect(button(t).busy, isFalse);
      await t.tap(find.byType(MainButton).first); await t.pump(const Duration(milliseconds: 700));
      expect(button(t).busy, isTrue, reason: 'nothing says that it is waiting');
      expect([lib.opened, find.byType(PlayerScreen).evaluate().length], [0, 0]);
      lib.come(); await on(t);
      expect(find.byType(PlayerScreen), findsOneWidget);
      expect(lib.opened, 1);
      await close(t);
    });
    testWidgets('a $name without a press begins nothing', (t) async {
      final lib = await open(t, page);
      lib.come(); await on(t);
      expect(lib.opened, 0);
      await close(t);
    });
    testWidgets('a $name whose episodes do not come says so', (t) async {
      final lib = await open(t, page);
      await t.tap(find.byType(MainButton).first); await t.pump();
      lib.fail(); await on(t);
      expect(find.text('The episodes could not be loaded.'), findsOneWidget);
      expect([lib.opened, button(t).busy], [0, false]);
      await close(t);
    });
  }

  testWidgets('who went away meanwhile gets no player', (t) async {
    final lib = await open(t, Builder(builder: (c) => Center(child: TextButton(onPressed: () => Navigator.of(c).push(MaterialPageRoute<void>(builder: (_) => TitleScreen(keeper))), child: const Text('go')))));
    await t.tap(find.text('go')); await on(t); await on(t);
    await t.tap(find.byType(MainButton).first); await t.pump();
    t.state<NavigatorState>(find.byType(Navigator).first).pop(); await on(t); await on(t);
    lib.come(); await on(t);
    expect([lib.opened, find.byType(PlayerScreen).evaluate().length], [0, 0]);
    await close(t);
  });
}

class Late extends Demo {
  Late() : super(at: DateTime(2026, 12, 28, 20, 59));
  final _come = Completer<void>();
  int opened = 0;
  void come() => _come.complete();
  void fail() => _come.completeError('away');
  /// Nothing was begun yet, so that Play needs the episodes.
  @override
  List<Resume> get resume => const [];
  @override
  Future<List<Episode>> episodes(Item show, int season) async { await _come.future; return super.episodes(show, season); }
  @override
  Future<Playing> open({Item? item, Episode? episode, Channel? channel, Version? version, bool fromStart = false}) { opened++; return super.open(item: item, episode: episode, channel: channel, version: version, fromStart: fromStart); }
}
