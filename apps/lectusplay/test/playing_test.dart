import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/demo_depth.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/screens/collection.dart';
import 'package:lectusplay/screens/player.dart';
import 'package:lectusplay/screens/player_head.dart';
import 'package:lectusplay/screens/player_line.dart';
import 'package:lectusplay/screens/player_panel.dart';
import 'package:lectusplay/screens/title.dart';
import 'package:lectusplay/timeline.dart';
import 'package:lectusplay/version_pick.dart';
import 'package:material_ui/material_ui.dart';

import 'look.dart';

final _at = DateTime(2026, 12, 28, 20, 59), metropolis = Demo.films[2];

/// A line that can be slow.
class Tube extends StillEngine {
  Tube() { last = this; }
  static late Tube last;
  static final opened = <(String, Duration)>[];
  static bool stands = false, breaks = false;
  static int comes = 11000000;
  static List<double> gave = const [11e6, 11e6, 11e6];
  static void clear() { opened.clear(); stands = breaks = false; comes = 11000000; gave = const [11e6, 11e6, 11e6]; deck = Deck(); Engine.make = Tube.new; }
  String? _bad;
  @override
  bool get waiting => stands;
  @override
  int get bits => comes;
  @override
  List<double> get speeds => gave;
  @override
  String? get failure => _bad;
  @override
  Future<void> open(String url, Duration from, {bool live = false, String poster = '', Duration about = Duration.zero, Map<String, String> headers = const {}}) async {
    opened.add((url, from)); _bad = null;
    await super.open(url, from, live: live, poster: poster, about: about);
    if (breaks && !url.contains('~')) { _bad = 'It could not be opened.'; pause(); }
  }
}

/// Its server makes any size, and says which was asked for.
class Maker extends Demo {
  Maker() : super(at: _at);
  bool can = true;
  @override
  Future<Playing> open({Item? item, Episode? episode, Channel? channel, Version? version, bool fromStart = false}) async {
    final p = await super.open(item: item, episode: episode, channel: channel, version: version, fromStart: fromStart);
    return Playing(['m:/', item!.id, ?episode?.id].join('/'), title: p.title, note: p.note, from: p.from, item: item, episode: episode, version: p.version, more: DemoDepth.more());
  }
  @override
  Future<Playing> inSize(Playing s, int bits) async => Playing('${s.url.split('~').first}${bits > 0 ? '~$bits' : ''}', title: s.title, note: s.note, from: s.from, item: s.item, episode: s.episode, version: s.version, more: DemoDepth.more(can ? bits : 0));
}

Future<void> run(WidgetTester t, double seconds) async { for (var i = 0; i < seconds * 4; i++) { await t.pump(const Duration(milliseconds: 250)); } }
Future<Demo> play(WidgetTester t, {Demo? lib, Item? item, Episode? episode, Size size = computer, String name = 'play'}) async {
  final l = lib ?? Maker();
  await look(t, name, size, library: l, home: PlayerScreen(await l.open(item: item ?? metropolis, episode: episode)));
  return l;
}
Future<void> end(WidgetTester t) async { await t.pumpWidget(const SizedBox()); for (var i = 0; i < 3; i++) { await t.pump(const Duration(seconds: 21)); } }
Finder row(String text) => find.byWidgetPredicate((w) => w is SideRow && w.text == text);
Future<void> page(WidgetTester t, String name) async {
  await t.sendKeyEvent(LogicalKeyboardKey.f5); await run(t, .5); // the controls come
  await t.tap(find.bySemanticsLabel('Settings').last); await run(t, 1);
  await t.dragUntilVisible(row(name), find.byType(ListView).last, const Offset(0, -60)); await run(t, .5);
  await t.tap(row(name)); await run(t, 1);
}

void main() {
  testWidgets('a swipe brings the next channel along with the finger', (t) async {
    final l = Demo(at: _at), all = await l.channels(group: 'Sports'), first = all.first, next = all[1];
    await look(t, 'PlayerZap', flat, library: l, home: PlayerScreen(await l.open(channel: first)), then: () async {
      final g = await t.startGesture(const Offset(420, 330));
      for (var i = 0; i < 8; i++) { await g.moveBy(const Offset(0, -30)); await t.pump(const Duration(milliseconds: 16)); }
      await run(t, .5);
      addTearDown(g.removePointer);
    });
    expect(find.text(next.name), findsOneWidget);
    expect(deck.playing?.channel?.id, first.id, reason: 'not before the finger lets go');
  });
  testWidgets('let go far enough it stays, and a short pull goes back', (t) async {
    final l = Demo(at: _at), all = await l.channels(group: 'Sports');
    await look(t, 'PlayerZapped', flat, library: l, home: PlayerScreen(await l.open(channel: all.first)));
    Future<void> pull(double by) async { final g = await t.startGesture(Offset(420, by < 0 ? 340 : 60)); for (var i = 0; i < 10; i++) { await g.moveBy(Offset(0, by / 10)); await t.pump(const Duration(milliseconds: 40)); } await t.pump(const Duration(milliseconds: 300)); await g.up(); await run(t, 2); }
    await pull(-50);
    expect(deck.playing?.channel?.id, all.first.id);
    await pull(-260);
    expect(deck.playing?.channel?.id, all[1].id);
    await pull(260);
    expect(deck.playing?.channel?.id, all.first.id);
    await end(t);
  });
  test('an episode stands beside the poster of its show, and beside its own picture only when there is none', () {
    const e = Episode(id: 'e', season: 1, number: 2, name: 'The Lamp', picture: 'still.jpg');
    About of(String poster) => About.of(Playing('x', title: 'The Lamp', item: Item(id: 's', kind: Kind.show, name: 'The Keeper’s Log', poster: poster), episode: e));
    expect((of('poster.jpg').picture, of('poster.jpg').wide), ('poster.jpg', false));
    expect((of('').picture, of('').wide), ('still.jpg', true));
  });

  setUp(Tube.clear);

  group('the size of the picture', () {
    testWidgets('it goes down by itself when the picture stops, at the same place', (t) async {
      await play(t); await run(t, 10);
      expect(Tube.opened.map((x) => x.$1), ['m://film-1']);
      final at = Tube.last.position;
      Tube.stands = true; await run(t, 4); Tube.stands = false; await run(t, 1);
      expect(Tube.opened.map((x) => x.$1), ['m://film-1', 'm://film-1~8000000']);
      expect(Tube.opened.last.$2, greaterThanOrEqualTo(at));
      await end(t);
    });
    testWidgets('a small number is no slow line while nothing stops', (t) async {
      Tube.gave = const [2e6, 2e6, 2e6];
      await play(t); await run(t, 5); await page(t, 'Picture');
      expect(find.textContaining('You have'), findsNothing);
      expect([for (final r in t.widgetList<SideRow>(find.byType(SideRow))) if (r.tone != null) r.text], isEmpty);
      await end(t);
    });
    testWidgets('a pause is no stop, and a server that makes nothing smaller is not asked again', (t) async {
      await play(t, lib: Maker()..can = false); await run(t, 10);
      Tube.last.pause(); await run(t, 30);
      expect(Tube.opened, hasLength(1));
      Tube.last.play(); Tube.stands = true; await run(t, 30);
      expect(Tube.opened, hasLength(1));
      await end(t);
    });
    testWidgets('what does not open as it is comes made anew', (t) async {
      Tube.breaks = true;
      await play(t); await run(t, 2);
      expect(Tube.opened.map((x) => x.$1), ['m://film-1', 'm://film-1~8000000']);
      expect(find.text('It could not be opened.'), findsNothing);
      await end(t);
    });
    testWidgets('chosen by hand it stays, and the next episode has it too', (t) async {
      final show = Demo.showsAll[0], lib = Maker(), l = await lib.episodes(show, 1);
      await play(t, lib: lib, item: show, episode: l[0]); await run(t, 3);
      await page(t, 'Picture');
      await t.tap(row('HD')); await run(t, 1);
      expect(Tube.opened.last.$1, endsWith('~4000000'));
      await t.sendKeyEvent(LogicalKeyboardKey.escape); await run(t, 1); await t.sendKeyEvent(LogicalKeyboardKey.escape); await run(t, 1);
      Tube.stands = true; await run(t, 20); Tube.stands = false; await run(t, 1);
      expect(Tube.opened, hasLength(2), reason: 'nobody changes what was chosen');
      await t.sendKeyEvent(LogicalKeyboardKey.keyN); await run(t, 2);
      expect(Tube.opened.last.$1, 'm://show-500/${l[1].id}~4000000');
      await end(t);
    });
    for (final (n, s) in [('Desk', computer), ('Phone', phone), ('Flat', flat), ('Tablet', tablet)]) {
      testWidgets('the panel, $n', (t) async {
        await look(t, 'quality$n', s, library: Maker(), home: PlayerScreen(await Maker().open(item: metropolis)), then: () async {
          await run(t, 3); Tube.stands = true; await run(t, 4); Tube.stands = false; await run(t, 2);
          await t.tapAt(Offset(t.view.physicalSize.width / t.view.devicePixelRatio / 2, 60)); await run(t, .5);
          if (find.bySemanticsLabel('Settings').evaluate().isEmpty) { await t.tapAt(Offset(t.view.physicalSize.width / t.view.devicePixelRatio / 2, 60)); await run(t, .5); }
          await page(t, 'Picture');
        });
        expect([for (final r in t.widgetList<SideRow>(find.byType(SideRow))) (r.text, r.value, r.tone != null)], [('Automatic', 'Full HD now', false), ('As it is', '40 Mbit/s', true), ('Full HD', '8 Mbit/s', false), ('HD', '4 Mbit/s', false), ('Small', '1.5 Mbit/s', false)]);
        expect([find.text('You have 11 Mbit/s now'), find.text('The connection is slow just now, so Home makes the movie smaller.')], everyElement(findsOneWidget));
        await end(t);
      });
    }
  });

  group('moving in time', () {
    test('which small picture shows a moment', () {
      const l = Timeline(sheets: ['a', 'b'], width: 320, height: 180, across: 5, down: 5, every: 2000, count: 30);
      expect([for (final s in [0, 1, 2, 49, 50, 58, 900]) l.at(Duration(seconds: s))], [('a', 0, 0), ('a', 0, 0), ('a', 1, 0), ('a', 4, 4), ('b', 0, 0), ('b', 4, 0), ('b', 4, 0)]);
      expect([l.at(const Duration(seconds: -1)), const Timeline(sheets: [], width: 1, height: 1, every: 1, count: 9).at(Duration.zero), const Timeline(sheets: ['a'], width: 1, height: 1, every: 0, count: 9).at(Duration.zero)], everyElement(isNull));
    });
    for (final (n, s) in [('Desk', computer), ('Tablet', tablet), ('Flat', flat), ('Phone', phone)]) {
      testWidgets('picture, time and chapter above the place, $n', (t) async {
        await look(t, 'timeline$n', s, library: Maker(), home: PlayerScreen(await Maker().open(item: metropolis)), then: () async {
          final line = t.getRect(find.byType(Line).last), at = Offset(line.left + line.width * .46, line.center.dy);
          final g = await t.createGesture(kind: s == computer ? PointerDeviceKind.mouse : PointerDeviceKind.touch);
          addTearDown(() async { try { await g.removePointer(); } catch (_) {} });
          if (s == computer) { await g.addPointer(location: at - const Offset(0, 40)); await g.moveTo(at); }
          else { await g.down(Offset(line.left + line.width * .3, line.center.dy)); await t.pump(const Duration(milliseconds: 60)); await g.moveTo(at - const Offset(40, 0)); await g.moveTo(at); }
          await run(t, .5);
        });
        expect(find.text('The machine in her image'), findsOneWidget);
        expect(find.byType(Moment), findsOneWidget);
        final cuts = t.widget<Line>(find.byType(Line).last).cuts;
        expect(cuts, hasLength(6), reason: 'none at the very beginning');
        await end(t);
      });
    }
    testWidgets('a film skips its intro and its credits when more comes after them', (t) async {
      final m = Demo.films[2], known = Item(id: m.id, kind: m.kind, name: m.name, poster: m.poster, minutes: 149, versions: m.versions, times: 'introstartms=20000\nintroendms=80000\ncreditsstartms=8400000\ncreditsendms=8800000');
      await play(t, item: known); await run(t, 1);
      for (final (at, words, to) in [(30, 'Skip intro', 80), (8450, 'Skip credits', 8800)]) {
        Tube.last.seek(Duration(seconds: at)); await run(t, 1.5);
        await t.tap(find.text(words)); await run(t, 1);
        expect(Tube.last.position.inSeconds, inInclusiveRange(to, to + 3));
        expect(find.text(words), findsNothing);
      }
      await end(t);
    });
    testWidgets('keys show the place for a moment', (t) async {
      await play(t); await run(t, 1);
      await t.sendKeyEvent(LogicalKeyboardKey.arrowRight); await run(t, .25);
      expect(find.byType(Moment), findsOneWidget);
      await run(t, 3);
      expect(find.byType(Moment), findsNothing);
      await end(t);
    });
    for (final (n, s) in [('Desk', computer), ('Phone', phone)]) {
      testWidgets('the list of the chapters, $n', (t) async {
        await look(t, 'chapters$n', s, library: Maker(), home: PlayerScreen(await Maker().open(item: metropolis)), then: () => page(t, 'Chapters'));
        expect([for (final r in t.widgetList<SideRow>(find.byType(SideRow))) if (r.on == true) r.text], ['The machine']);
        expect(row('Chapter 6'), findsOneWidget);
        await t.tap(row('The flood')); await run(t, 1);
        expect(Tube.last.position.inSeconds, inInclusiveRange(4930, 4935));
        await end(t);
      });
    }
  });

  group('what belongs together', () {
    setUp(() => Engine.make = StillEngine.new);
    for (final (n, s) in sizes) {
      testWidgets('collection, $n', (t) => look(t, 'set-$n', s, library: Demo(at: _at)..mark(Demo.films[0], true), home: CollectionScreen(DemoDepth.silent)));
      testWidgets('title with extras, $n', (t) => look(t, 'extras-$n', s, library: Demo(at: _at), home: TitleScreen(metropolis), then: () async { await t.drag(find.byType(Scrollable).first, Offset(0, -s.height * .75)); await run(t, 1); }));
    }
    testWidgets('it plays the next one that is not seen, and marks all', (t) async {
      final lib = Demo(at: _at);
      await look(t, 'set', computer, library: lib, home: CollectionScreen(DemoDepth.silent));
      expect([find.text('3 movies, 5 h 37 min'), find.text('Play Metropolis'), find.text('1926, seen')], everyElement(findsOneWidget));
      lib.mark(Demo.films[2], true); await run(t, 1);
      expect([find.textContaining(' The Phantom of the Opera'), find.text('1927, seen')], everyElement(findsOneWidget));
      await t.tap(find.bySemanticsLabel('Save all to my list')); await run(t, .5);
      expect(DemoDepth.silent.items.every((i) => lib.saved(i.id)), true);
      await t.tap(find.bySemanticsLabel('More')); await run(t, 1);
      await t.tap(find.text('Mark all as watched')); await run(t, 1);
      expect(DemoDepth.silent.items.every((i) => lib.watchedAll(i.id)), true);
      await t.tap(find.text('Play The General')); await run(t, 1);
      expect(deck.playing?.item?.name, 'The General');
      await end(t);
    });
    testWidgets('an extra plays, and its place is not kept', (t) async {
      await look(t, 'extra', computer, library: Demo(at: _at), home: TitleScreen(metropolis));
      final card = find.bySemanticsLabel('How the city was built, 14 min');
      await t.scrollUntilVisible(card, 200, scrollable: find.byType(Scrollable).first); await run(t, 1);
      await t.tap(card); await run(t, 1);
      expect([deck.playing?.title, deck.playing?.item], ['How the city was built', null]);
      await end(t);
    });
    testWidgets('its name leads to the page', (t) async {
      await look(t, 'extra', computer, library: Demo(at: _at), home: TitleScreen(metropolis));
      await t.scrollUntilVisible(find.text('Silent cities'), 200, scrollable: find.byType(Scrollable).first); await run(t, 1);
      await t.tap(find.text('Silent cities')); await run(t, 1);
      expect(find.byType(CollectionScreen), findsOneWidget);
      await end(t);
    });
  });

  group('editions', () {
    const l = [Version('1', 'English, 4K HDR, Director\'s Cut', edition: 'Director\'s Cut'), Version('2', 'English, Full HD, Director\'s Cut', edition: 'Director\'s Cut'), Version('3', 'German, Full HD, Director\'s Cut', edition: 'Director\'s Cut'), Version('4', 'English, Full HD, theatrical', edition: 'theatrical'), Version('5', 'English, HD')];
    test('words', () {
      expect([for (final v in l) VersionWords(v).short], ['Director’s cut, 4K', 'Director’s cut, Full HD', 'Director’s cut, Full HD', 'As in cinemas, Full HD', 'English, HD']);
      expect(VersionWords(l[0]).more, 'HDR');
      expect([for (final s in ['EXTENDED', 'Theatrical Cut', 'IMAX', 'Murnau Stiftung, 2010', '']) VersionWords.cut(s)], ['Extended', 'As in cinemas', 'IMAX', 'Murnau Stiftung, 2010', '']);
    });
    for (final (n, s) in [('Desk', computer), ('Phone', phone)]) {
      testWidgets('stand above the languages, $n', (t) async {
        Version? got;
        await look(t, 'editions$n', s, library: Demo(at: _at), home: Scaffold(body: Align(alignment: Alignment.topLeft, child: Padding(padding: const EdgeInsets.all(60), child: VersionPick(versions: l, chosen: l[0], onPick: (v) => got = v)))), then: () async { await t.tap(find.byType(VersionPick)); await run(t, 1); });
        expect([find.text('Director’s cut'), find.text('As in cinemas'), find.text('Other'), find.text('German')], everyElement(findsOneWidget));
        await t.sendKeyEvent(LogicalKeyboardKey.arrowRight); await run(t, .5);
        expect(find.text('German'), findsNothing);
        await t.sendKeyEvent(LogicalKeyboardKey.enter); await run(t, 1);
        expect(got?.id, '4');
        await end(t);
      });
    }
  });
}
