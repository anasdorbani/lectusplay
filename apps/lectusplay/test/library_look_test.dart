@TestOn('linux')
@Timeout(Duration(minutes: 3))
library;

import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/browse.dart';
import 'package:lectusplay/real.dart';
import 'package:lectusplay/screens/search.dart';
import 'package:lectusplay/screens/title.dart';
import 'package:lectusplay/shell.dart';

import 'home_library.dart' as own;
import 'look.dart';

/// Pictures of the pages with films from LectusPlay Home, by the real core: build/look/own-NAME-SIZE.png
void main() {
  late Real l;
  late Item film, show;
  setUpAll(() async {
    HttpOverrides.global = null; // the posters come from the stand-in
    await own.begin();
    l = await Real.start(await own.joined());
    await l.signIn(SignIn.other(Source.home(l.homeName))).toList();
    film = await own.film(l, 'Metropolis');
    show = await l.item((await l.find('Keeper')).shows.single.id);
    l.watched(await l.open(item: await own.film(l, 'Nosferatu')), const Duration(minutes: 30), const Duration(minutes: 94));
    l.watched(await l.open(item: show, episode: (await l.episodes(show, 1))[1]), const Duration(minutes: 12), const Duration(minutes: 46));
    await l.settled();
  });
  tearDownAll(own.end);

  // Connections that brought a picture close by themselves after a while.
  Future<void> page(WidgetTester t, String name, Size s, Widget home, [Future<void> Function()? then]) async {
    await look(t, name, s, library: l, home: home, then: then);
    await t.pumpWidget(const SizedBox());
    for (var i = 0; i < 8; i++) { await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 20))); await t.pump(const Duration(seconds: 15)); }
  }

  for (final (n, s) in [('phone', phone), ('tablet', tablet), ('computer', computer)]) {
    for (final (name, home) in <(String, Widget Function())>[
      ('home', () => const Shell()), ('movies', () => const Shell(start: 2)), ('shows', () => const Shell(start: 3)), ('film', () => TitleScreen(film)), ('show', () => TitleScreen(show)),
      ('all', () => const SearchScreen(section: 'movies', ask: Ask(all: true, sort: 3))),
    ]) {
      testWidgets('$name $n', (t) => page(t, 'own-$name-$n', s, home()));
    }
    testWidgets('low $n', (t) => page(t, 'own-low-$n', s, const Shell(), () async {
      final down = find.byWidgetPredicate((w) => w is Scrollable && w.axisDirection == AxisDirection.down).hitTestable().first, p = t.state<ScrollableState>(down).position;
      p.jumpTo((s.height * .8).clamp(0, p.maxScrollExtent));
    }));
  }
}
