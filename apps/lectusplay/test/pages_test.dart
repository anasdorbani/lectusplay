import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:lectusplay/browse.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/intro.dart';
import 'package:lectusplay/loading.dart';
import 'package:lectusplay/parts.dart';
import 'package:lectusplay/screens/history.dart';
import 'package:lectusplay/screens/search.dart';
import 'package:lectusplay/screens/title.dart';
import 'package:lectusplay/shell.dart';

import 'look.dart';

/// Pictures of the main pages in every size: .toolchain/run/NAME/build/look/NAME-SIZE.png
void main() {
  for (final (n, s) in sizes) {
    for (final (name, page) in <(String, Widget)>[
      ('home', const Shell()), ('movies', const Shell(start: 2)), ('shows', const Shell(start: 3)), ('list', const Shell(start: 4)),
      ('film', TitleScreen(Demo.films[0])), ('show', TitleScreen(Demo.showsAll[0])),
      ('search', const SearchScreen()), ('full', const SearchScreen(section: 'movies', ask: Ask(all: true, sort: 3))), ('history', const HistoryScreen()),
    ]) {
      testWidgets('$name $n', (t) => look(t, '$name-$n', s, home: page, then: name == 'search' ? () => t.enterText(find.byType(TextField), 'the') : null));
    }
  }
  // Search before anybody typed: the rows of Home, with and without earlier searches.
  for (final (n, s) in sizes) {
    testWidgets('begin $n', (t) => look(t, 'begin-$n', s, home: const SearchScreen()));
    testWidgets('begin again $n', (t) => look(t, 'begin-again-$n', s, home: const SearchScreen(), library: (Demo(at: DateTime(2026, 12, 28, 20, 59))..searched('metropolis')..searched('buster keaton')..searched('news')..searched('the lighthouse keeper'))));
    testWidgets('begin live $n', (t) => look(t, 'begin-live-$n', s, home: const SearchScreen(section: 'live')));
  }
  // What opens over a page.
  Finder press(String s) => find.byWidgetPredicate((w) => w is Press && '${w.label}'.startsWith(s)).hitTestable().first;
  for (final (n, s) in sizes) {
    testWidgets('versions $n', (t) => look(t, 'versions-$n', s, home: TitleScreen(Demo.films[0]), then: () => t.tap(press('Version: '))));
    testWidgets('options $n', (t) => look(t, 'options-$n', s, home: const Shell(start: 2), then: () => t.longPress(find.byWidgetPredicate((w) => w is Poster && w.item.name == 'The 39 Steps').hitTestable().first)));
    testWidgets('filter $n', (t) => look(t, 'filter-$n', s, home: const Shell(start: 2), then: () => t.tap(find.byWidgetPredicate((w) => w is Round && w.label == 'Filter').hitTestable().first)));
  }
  testWidgets('filtered', (t) => look(t, 'filtered-phone', phone, home: const Shell(start: 2), then: () async {
    Future<void> tap(Finder f) async { await t.tap(f); for (var i = 0; i < 5; i++) { await t.pump(const Duration(milliseconds: 200)); } }
    await tap(find.byWidgetPredicate((w) => w is Round && w.label == 'Filter').hitTestable().first);
    await tap(press('Kind, '));
    await tap(press('Comedy'));
    await tap(find.byWidgetPredicate((w) => w is Round && w.label == 'Close').hitTestable().last);
  }));
  testWidgets('menu open', (t) => look(t, 'menu-computer', computer, then: () async {
    Loading.one.begin(1, 'Sample TV'); Loading.one.step(1, 2, count: 1200);
    addTearDown(() => Loading.one.runs.clear());
    final m = await t.createGesture(kind: PointerDeviceKind.mouse);
    await m.addPointer(location: const Offset(700, 400));
    addTearDown(m.removePointer);
    await m.moveTo(const Offset(30, 300));
  }));
  for (final (n, s) in [('phone', phone), ('computer', computer)]) {
    for (final ms in [250, 700, 1250, 1800, 2250]) {
      testWidgets('opening $n $ms', (t) => look(t, 'opening-$n-$ms', s, home: Stack(fit: StackFit.expand, children: [const Shell(), Intro(key: ValueKey(ms), done: () {})]), at: ms));
    }
  }

  // Home and Movies further down.
  for (final (n, s) in sizes) {
    for (final (name, start, times) in const [('lower', 0, 1), ('low', 0, 2), ('lowest', 0, 9), ('kinds', 2, 2)]) {
      testWidgets('$name $n', (t) => look(t, '$name-$n', s, home: Shell(start: start), then: () async {
        for (var i = 0; i < times; i++) {
          final down = find.byWidgetPredicate((w) => w is Scrollable && w.axisDirection == AxisDirection.down).hitTestable().first, p = t.state<ScrollableState>(down).position;
          p.jumpTo((p.pixels + s.height * .8).clamp(0, p.maxScrollExtent));
          await t.pump(const Duration(milliseconds: 300));
        }
      }));
    }
  }
}
