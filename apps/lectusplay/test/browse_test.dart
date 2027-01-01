import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:lectusplay/browse.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/live_data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/intro.dart';
import 'package:lectusplay/loading.dart';
import 'package:lectusplay/main.dart';
import 'package:lectusplay/parts.dart';
import 'package:lectusplay/screens/front.dart';
import 'package:lectusplay/screens/history.dart';
import 'package:lectusplay/screens/search.dart';
import 'package:lectusplay/screens/title.dart';
import 'package:lectusplay/shell.dart';
import 'package:lectusplay/station.dart';
import 'package:lectusplay/strip.dart';
import 'package:lectusplay/version_pick.dart';

import 'look.dart';

/// Remembers what was asked to play and never opens the player.
class Spy extends Demo {
  Spy({super.empty}) : super(at: DateTime(2026, 12, 28, 20, 59));
  final played = <(String, String?, String?, bool)>[], asked = <(String?, int)>[];
  @override
  Future<Playing> open({Item? item, Episode? episode, Channel? channel, Version? version, bool fromStart = false}) {
    played.add((item?.id ?? channel!.id, episode?.id, version?.id, fromStart));
    return Completer<Playing>().future;
  }
}

/// Its films come later than the page.
class Late extends Spy {
  bool here = false;
  void come() { here = true; notifyListeners(); }
  @override
  Future<Found> find(String text) async => here ? super.find(text) : const Found([], [], []);
  @override
  Future<Pageful> page(Kind kind, Ask ask, {int from = 0, int count = 60}) async => here ? super.page(kind, ask, from: from, count: count) : const Pageful([], 0);
}

/// The first evening with a service that has none of the newest titles, or that has only channels.
class First extends Spy {
  First({this.films = true});
  final bool films;
  @override
  List<Latest> get latest => const [];
  @override
  List<Resume> get resume => const [];
  @override
  List<Item> get top => const [];
  @override
  List<Coming> get soon => const [];
  @override
  List<Tonight> get tonight => const [];
  @override
  List<Item> get awards => const [];
  @override
  List<Item> get short => const [];
  @override
  List<Been> get history => const [];
  @override
  List<Suggested> suggestions(String section) => const [];
  @override
  Future<List<Shelf>> shelves(Kind kind) async => const [];
  @override
  Future<Pageful> page(Kind kind, Ask ask, {int from = 0, int count = 60}) async => films ? super.page(kind, ask, from: from, count: count) : const Pageful([], 0);
}

/// Nothing at all.
class Bare extends First {
  Bare() : super(films: false);
  @override
  List<Channel> get onNow => const [];
  @override
  List<Region> get regions => const [];
  @override
  Future<List<Channel>> channels({String? group}) async => const [];
  @override
  Future<List<Channel>> recent() async => const [];
  @override
  Future<List<Game>> matches() async => const [];
}

/// A service with 20,000 films, or one that answers late.
class Many extends Spy {
  final late = <String, Completer<Found>>{};
  @override
  Future<Pageful> page(Kind kind, Ask ask, {int from = 0, int count = 60}) async {
    asked.add((ask.kind?.name, from));
    return Pageful([for (var i = from; i < from + count && i < 20000; i++) Item(id: 'm$i', kind: kind, name: 'Film $i', poster: '')], 20000);
  }

  @override
  Future<Found> find(String text) => (late[text] = Completer()).future;
}

Future<void> put(WidgetTester t, Library lib, Widget home, {Size size = phone, double scale = 1}) async {
  t.view.physicalSize = size; t.view.devicePixelRatio = 1; t.platformDispatcher.textScaleFactorTestValue = scale;
  addTearDown(t.view.reset); addTearDown(t.platformDispatcher.clearAllTestValues);
  await t.runAsync(fonts);
  // As a computer: the arrows of a keyboard, and a pointer.
  debugDefaultTargetPlatformOverride = size.width >= 1280 ? TargetPlatform.linux : TargetPlatform.iOS;
  await t.pumpWidget(LectusPlay(library: lib, home: home));
  await calm(t);
}

Future<void> calm(WidgetTester t) async { for (var i = 0; i < 5; i++) { await t.pump(const Duration(milliseconds: 200)); } }
Finder label(String s) => find.byWidgetPredicate((w) => w is Press && w.label == s);
Finder poster(String s) => find.byWidgetPredicate((w) => w is Poster && w.item.name == s);
Future<void> tap(WidgetTester t, Finder f) async { await t.tap(f); await calm(t); }

Finder icon(String s) => find.byWidgetPredicate((w) => w is Round && w.label == s);
Future<void> key(WidgetTester t, LogicalKeyboardKey k, [int times = 1]) async { for (var i = 0; i < times; i++) { await t.sendKeyEvent(k); await t.pump(const Duration(milliseconds: 60)); await t.pump(const Duration(milliseconds: 260)); } }
const up = LogicalKeyboardKey.arrowUp, down = LogicalKeyboardKey.arrowDown, left = LogicalKeyboardKey.arrowLeft, right = LogicalKeyboardKey.arrowRight, enter = LogicalKeyboardKey.enter, escape = LogicalKeyboardKey.escape;

/// What has the highlight, in words.
String? here() {
  String? s;
  final c = FocusManager.instance.primaryFocus?.context;
  if (c?.widget case final Press p) return p.label;
  c?.visitAncestorElements((e) { if (e.widget case final Press p) { s = p.label; return false; } return true; });
  return s;
}

void page(String name, Future<void> Function(WidgetTester t) run) => testWidgets(name, (t) async {
  try { await run(t); expect(t.takeException(), isNull); } finally { debugDefaultTargetPlatformOverride = null; }
});

void main() {
  final general = Demo.films[0], keeper = Demo.showsAll[0];

  group('keyboard', () {
    page('left reaches the menu, right comes back, and the highlight is never lost', (t) async {
      await put(t, Spy(), const Shell(), size: computer);
      await key(t, down);
      final first = here();
      expect(first, isNotNull);
      for (var i = 0; i < 14; i++) { await key(t, down); expect(here(), isNotNull, reason: 'down $i'); }
      for (var i = 0; i < 20; i++) { await key(t, up); expect(here(), isNotNull, reason: 'up $i'); }
      await key(t, down);
      await key(t, right, 2);
      expect(here(), isNot(first));
      await key(t, left, 3);
      expect(here(), 'Home');
      await key(t, down, 2);
      expect(here(), 'Movies');
      await key(t, enter);
      await calm(t);
      await key(t, right);
      expect(here(), isNot('Movies'));
      expect(find.text('Recently watched'), findsOneWidget);
    });
    page('the menu key opens the options, Escape closes them, and the highlight is where it was', (t) async {
      final lib = Spy();
      await put(t, lib, const Shell(start: 2), size: computer);
      await key(t, down);
      final was = here();
      await key(t, LogicalKeyboardKey.contextMenu);
      await calm(t);
      expect(find.text('Remove from Continue'), findsOneWidget);
      await key(t, escape);
      await calm(t);
      expect(find.text('Remove from Continue'), findsNothing);
      expect(here(), was);
    });
    page('a title page: play first, then the rows', (t) async {
      final lib = Spy();
      await put(t, lib, TitleScreen(keeper), size: computer);
      await key(t, down);
      for (var i = 0; i < 6 && find.byType(TitleScreen).evaluate().isNotEmpty && !(here() ?? '').startsWith('3.'); i++) { await key(t, down); }
      expect(here(), startsWith('3. A fair wind'));
      await key(t, right);
      expect(find.textContaining('episode 4, Northeaster'), findsOneWidget);
      await key(t, enter);
      expect(lib.played.last.$2, 'e4');
    });
  });

  group('Home', () {
    page('the picture moves on by itself, and rests while a row is used', (t) async {
      await put(t, Spy(), const Shell(), size: computer);
      expect(find.text('Metropolis'), findsWidgets);
      await t.pump(const Duration(seconds: 8)); await calm(t);
      expect(find.text('Charade'), findsWidgets);
      await key(t, down); await calm(t);
      final was = here();
      final words = t.widgetList<Text>(find.byType(Text)).map((w) => w.data).toList();
      await t.pump(const Duration(seconds: 20)); await calm(t);
      expect(here(), was);
      expect(t.widgetList<Text>(find.byType(Text)).map((w) => w.data).toList(), words);
    });
    page('with less motion nothing moves by itself', (t) async {
      t.platformDispatcher.accessibilityFeaturesTestValue = const FakeAccessibilityFeatures(disableAnimations: true);
      await put(t, Spy(), const Shell(), size: computer);
      final words = t.widgetList<Text>(find.byType(Text)).map((w) => w.data).toList();
      await t.pump(const Duration(seconds: 20)); await calm(t);
      expect(t.widgetList<Text>(find.byType(Text)).map((w) => w.data).toList(), words);
    });
    for (final (n, s) in [('upright', phone), ('sideways', flat)]) {
      page('a phone held $n reaches Search and Settings', (t) async {
        await put(t, Spy(), const Shell(), size: s);
        expect(icon('Search').hitTestable(), findsOneWidget);
        expect(icon('Settings').hitTestable(), findsOneWidget);
      });
    }
    page('the top is never empty on the first evening', (t) async {
      await put(t, First(), const Shell());
      expect(find.text('On now'), findsOneWidget);
      expect(find.text('Play').hitTestable(), findsOneWidget);
    });
    page('a service with channels alone begins with them', (t) async {
      await put(t, First(films: false), const Shell());
      expect(find.text('Play'), findsNothing);
      expect(t.getTopLeft(find.text('Channels you watch')).dy, lessThan(110));
    });
    page('rows without anything are left out', (t) async {
      await put(t, Spy(empty: true), const Shell(), size: computer);
      for (final s in ['Continue', 'Top 10 this week', 'Soon in cinemas', 'Films on TV tonight', 'Award winners']) { expect(find.text(s), findsNothing); }
    });
    page('the bell of a film to come', (t) async {
      final lib = Spy();
      await put(t, lib, const Shell(), size: const Size(2560, 1440));
      for (var i = 0; i < 6 && find.byType(SoonCard).evaluate().isEmpty; i++) { await t.dragFrom(const Offset(1300, 1200), const Offset(0, -400), kind: PointerDeviceKind.touch); await calm(t); }
      final bell = find.descendant(of: find.byType(SoonCard).first, matching: find.byWidgetPredicate((w) => w is Round && w.icon == 'bell'));
      await t.ensureVisible(bell); await calm(t);
      expect(lib.soon.first.bell, isFalse);
      await tap(t, bell);
      expect(lib.soon.first.bell, isTrue);
      expect(find.text('Play'), findsOneWidget); // only the one of the big picture
      await t.pump(const Duration(seconds: 6));
    });
  });

  group('options', () {
    page('a long press forgets where it was', (t) async {
      final lib = Spy();
      await put(t, lib, const Shell(start: 2));
      await t.longPress(poster('The 39 Steps').hitTestable().last); await calm(t);
      await tap(t, find.text('Remove from Continue'));
      expect(lib.resume.any((r) => r.item.name == 'The 39 Steps'), isFalse);
    });
    page('right click: from the start, and watched', (t) async {
      final lib = Spy();
      await put(t, lib, const Shell(start: 2), size: computer);
      await t.tap(poster('The 39 Steps').first, buttons: kSecondaryButton); await calm(t);
      await tap(t, find.text('Play from the start'));
      expect(lib.played.single.$4, isTrue);
      await t.tap(poster('The 39 Steps').first, buttons: kSecondaryButton); await calm(t);
      await tap(t, find.text('Mark as watched'));
      expect(lib.watchedAll(Demo.films.firstWhere((i) => i.name == 'The 39 Steps').id), isTrue);
    });
    page('Surprise me opens a film that was not seen', (t) async {
      final lib = Spy();
      await put(t, lib, const Shell(start: 2), size: computer);
      await tap(t, icon('Surprise me')); await calm(t);
      expect(find.byType(TitleScreen), findsOneWidget);
      final i = t.widget<TitleScreen>(find.byType(TitleScreen)).item;
      expect(lib.watchedAll(i.id), isFalse);
      expect(i.rating, greaterThanOrEqualTo(7));
    });
  });

  group('title', () {
    page('plays the chosen version', (t) async {
      final lib = Spy();
      await put(t, lib, TitleScreen(general));
      await tap(t, label('Version: English, 4K'));
      await tap(t, find.text('Full HD').hitTestable().first);
      await tap(t, find.text('Play'));
      expect(lib.played.single, ('film-2', null, 'b', false));
      await tap(t, icon('Save to my list'));
      expect(lib.saved('film-2'), isTrue);
    });
    page('a film that was begun goes on, and the player is the one that asks', (t) async {
      final lib = Spy();
      await put(t, lib, TitleScreen(Demo.films[9]));
      await tap(t, find.text('Continue'));
      expect(find.text('Start from the beginning'), findsNothing);
      expect(lib.played.single.$4, isFalse);
    });
    page('a show: seasons, and an episode marked up to here', (t) async {
      final lib = Spy();
      await put(t, lib, TitleScreen(keeper));
      await t.longPress(find.text('4. Northeaster').hitTestable().evaluate().isEmpty ? find.bySemanticsLabel(RegExp('^4. Northeaster')) : find.bySemanticsLabel(RegExp('^4. Northeaster')).first); await calm(t);
      await tap(t, find.text('Mark everything up to here'));
      final l = await lib.episodes(keeper, 1);
      expect([for (final e in l) e.part >= 1], [true, true, true, true, false, false]);
      await tap(t, label('Season 2'));
      expect(find.text('Season 2'), findsWidgets);
    });
    page('many versions: languages at the top, letters, and only one shows no button', (t) async {
      Version? got;
      final l = [for (final g in ['English', 'French', 'Spanish', 'Italian']) for (final (i, q) in ['4K', 'Full HD', 'HD', 'SD'].indexed) Version('$g$i', '$g, $q')];
      await put(t, Spy(), Scaffold(body: Align(alignment: Alignment.topLeft, child: Padding(padding: const EdgeInsets.all(80), child: VersionPick(versions: l, chosen: l[5], onPick: (v) => got = v)))), size: computer);
      await tap(t, find.byType(VersionPick));
      expect(label('French'), findsOneWidget);
      await tap(t, label('Spanish'));
      expect(find.bySemanticsLabel(RegExp('Italian, HD')), findsNothing);
      await tap(t, label('All languages'));
      await key(t, LogicalKeyboardKey.keyI);
      await key(t, enter); await calm(t);
      expect(got?.name, startsWith('Italian'));
      await put(t, Spy(), TitleScreen(Demo.films[1], key: const ValueKey('one')), size: computer);
      if (Demo.films[1].versions.length < 2) expect(find.byWidgetPredicate((w) => w is Press && '${w.label}'.startsWith('Version: ')), findsNothing);
    });
  });

  group('search', () {
    page('channels without a TV service', (t) async {
      await t.pumpWidget(const SizedBox()); await put(t, Spy(empty: true), const SearchScreen(section: 'live')); await calm(t);
      expect(find.text('No channels yet.'), findsOneWidget);
    });
    page('films that come while it is open appear by themselves', (t) async {
      for (final words in const ['', 'metropolis']) {
        await t.pumpWidget(const SizedBox()); final lib = Late(); // a page of its own
        await put(t, lib, SearchScreen(section: words.isEmpty ? 'movies' : ''));
        if (words.isNotEmpty) { await t.enterText(find.byType(TextField), words); await t.pump(const Duration(milliseconds: 250)); }
        await calm(t);
        final none = find.text(words.isEmpty ? 'Nothing fits this filter.' : 'Nothing is called “$words”.');
        expect(none, findsOneWidget);
        lib.come(); await t.pump(const Duration(seconds: 1)); await calm(t);
        expect(none, findsNothing); expect(find.byWidgetPredicate((w) => w is Press && '${w.label}'.startsWith(words.isEmpty ? 'The General' : 'Metropolis')), findsWidgets);
      }
    });
    page('the rows of Home stand there until something is found, and again when the field is empty', (t) async {
      for (final size in const [phone, flat, tablet, upright, computer, large]) {
        await t.pumpWidget(const SizedBox()); final lib = Many();
        await put(t, lib, const SearchScreen(), size: size);
        void rows(bool yes) { for (final s in const ['Top 10 this week', 'Films for you']) { expect(find.text(s), yes ? findsOneWidget : findsNothing, reason: '$s at $size'); } }
        rows(true);
        expect(find.text('Continue'), findsNothing); expect(find.byType(Poster), findsWidgets);
        await t.enterText(find.byType(TextField), 'a'); await t.pump(const Duration(milliseconds: 250));
        rows(true); // the answer is still on its way: never an empty page
        lib.late['a']!.complete(Found([Demo.films[1]], const [], const [])); await calm(t);
        rows(false); expect(poster('Charade'), findsOneWidget);
        await tap(t, icon('Clear')); rows(true);
        // From there a film opens, as on Home.
        await t.tap(find.byType(Poster).hitTestable().first); await calm(t);
        expect(find.byType(TitleScreen), findsOneWidget);
      }
    });
    page('on a computer the arrows go from the field into the rows and back', (t) async {
      await put(t, Spy(), const SearchScreen(), size: computer);
      final field = t.widget<TextField>(find.byType(TextField)).focusNode!;
      expect(field.hasFocus, isTrue);
      await key(t, down); expect(field.hasFocus, isFalse); expect(here(), startsWith('Charade'));
      await key(t, down); expect(here(), isNot(startsWith('Charade')));
      await key(t, up, 2); expect(field.hasFocus, isTrue);
      await key(t, down); await key(t, LogicalKeyboardKey.keyM); await calm(t); // a letter goes into the field from anywhere
      expect(field.hasFocus, isTrue); expect(t.widget<TextField>(find.byType(TextField)).controller!.text, 'm');
    });
    page('channels before typing: those watched, on now and films tonight, and nothing else', (t) async {
      await put(t, Spy(), const SearchScreen(section: 'live'));
      expect(find.text('On now'), findsOneWidget); expect(find.text('Films on TV tonight'), findsOneWidget); expect(find.text('Films for you'), findsNothing);
      await tap(t, label('Everything'));
      expect(find.text('Films for you'), findsOneWidget);
    });
    page('without any service it says what will be there', (t) async {
      await put(t, Bare(), const SearchScreen());
      expect(find.text('Films, shows and channels appear here once your service has loaded.'), findsOneWidget);
    });
    page('looking through the rows with a finger puts the keys away', (t) async {
      await put(t, Spy(), const SearchScreen());
      final field = t.widget<TextField>(find.byType(TextField)).focusNode!..requestFocus(); await t.pump();
      expect(field.hasFocus, isTrue);
      await t.drag(find.text('Films for you'), const Offset(0, -200)); await calm(t);
      expect(field.hasFocus, isFalse);
    });
    page('a late answer is dropped', (t) async {
      final lib = Many();
      await put(t, lib, const SearchScreen());
      await t.enterText(find.byType(TextField), 'a'); await t.pump(const Duration(milliseconds: 250));
      await t.enterText(find.byType(TextField), 'ab'); await t.pump(const Duration(milliseconds: 250));
      lib.late['ab']!.complete(Found([Demo.films[1]], const [], const [])); await t.pump();
      lib.late['a']?.complete(Found([Demo.films[0]], const [], const []));
      await calm(t);
      expect(find.text('Charade'), findsOneWidget);
      expect(find.text('The General'), findsNothing);
    });
    page('the section stays, and what was searched is remembered until it is cleared', (t) async {
      final lib = Spy();
      await put(t, lib, const SearchScreen(section: 'live'));
      await t.enterText(find.byType(TextField), 'zzz'); await calm(t);
      expect(find.textContaining('Nothing is called'), findsOneWidget);
      await t.enterText(find.byType(TextField), 'kino'); await calm(t);
      await tap(t, find.byType(StationCard).first);
      expect(lib.played.single.$1, 'c6');
      await tap(t, icon('Clear'));
      expect(find.text('Searched before'), findsOneWidget);
      expect(label('kino'), findsOneWidget);
      await tap(t, icon('Clear searches'));
      expect(find.text('Searched before'), findsNothing);
    });
    page('the filter narrows, and its words can be taken away', (t) async {
      await put(t, Spy(), const Shell(start: 2));
      await tap(t, icon('Filter')); await calm(t);
      await tap(t, find.byWidgetPredicate((w) => w is Press && '${w.label}'.startsWith('Kind, ')));
      await tap(t, find.byWidgetPredicate((w) => w is Press && '${w.label}'.startsWith('Comedy')).hitTestable().first);
      await tap(t, icon('Close').hitTestable().last); await calm(t);
      expect(label('The General'), findsOneWidget);
      expect(label('Charade'), findsNothing);
      await tap(t, label('Remove Comedy'));
      expect(label('Charade'), findsOneWidget);
    });
    page('20,000 films stay light', (t) async {
      final lib = Many();
      await put(t, lib, const SearchScreen(section: 'movies', ask: Ask(all: true)), size: computer);
      Finder films() => find.byWidgetPredicate((w) => w is Press && (w.label ?? '').startsWith('Film '));
      final w = Stopwatch()..start();
      for (var i = 0; i < 40; i++) { await t.drag(find.byType(CustomScrollView).evaluate().isEmpty ? find.byType(GridView).last : find.byType(CustomScrollView).last, const Offset(0, -900), kind: PointerDeviceKind.touch, warnIfMissed: false); await t.pump(const Duration(milliseconds: 100)); }
      await calm(t);
      debugPrint('40 pages in ${w.elapsedMilliseconds} ms, ${films().evaluate().length} posters, ${lib.asked.length} questions');
      expect(films().evaluate().length, inInclusiveRange(10, 120));
      expect(films().evaluate().map((e) => int.parse((e.widget as Press).label!.split(' ').last)).reduce((a, b) => a > b ? a : b), greaterThan(400));
      expect(find.text('20,000 movies'), findsOneWidget);
    });
  });

  page('history: search, take away one, clear all', (t) async {
    final lib = Spy();
    await put(t, lib, const HistoryScreen());
    expect(find.text('Charade'), findsNothing);
    await t.enterText(find.byType(TextField), 'keeper'); await calm(t);
    expect(find.text('Safety Last!'), findsNothing);
    await tap(t, icon('Clear'));
    await tap(t, icon('Remove from history').first);
    expect(find.text('The Keeper’s Log'), findsNothing);
    await tap(t, icon('Clear history'));
    await tap(t, find.textContaining('everything').evaluate().isEmpty ? find.textContaining('Clear').last : find.textContaining('everything').last);
    expect(lib.pages.history, isEmpty);
  });

  page('my list follows the heart', (t) async {
    final lib = Spy();
    await put(t, lib, const Shell(start: 4));
    expect(poster('Metropolis'), findsWidgets);
    for (final i in [...lib.list]) { lib.save(i.id, false); }
    await calm(t);
    expect(find.byType(Poster), findsNothing);
  });

  group('parts', () {
    page('a name comes after a moment beside the pointer, never for what everybody knows', (t) async {
      await put(t, Spy(), Scaffold(body: Center(child: Row(mainAxisSize: MainAxisSize.min, children: [Round('dice', 'Surprise me', () {}), Round('search', 'Search', () {})]))), size: computer);
      final m = await t.createGesture(kind: PointerDeviceKind.mouse);
      await m.addPointer(location: Offset.zero);
      addTearDown(m.removePointer);
      await m.moveTo(t.getCenter(icon('Surprise me'))); await t.pump(const Duration(milliseconds: 200));
      expect(find.text('Surprise me'), findsNothing);
      await t.pump(const Duration(milliseconds: 200)); await calm(t);
      expect(find.text('Surprise me'), findsOneWidget);
      await m.moveTo(t.getCenter(icon('Search'))); await calm(t);
      expect(find.text('Surprise me'), findsNothing);
      expect(find.text('Search'), findsNothing);
    });
    page('the menu opens with names under the pointer', (t) async {
      await put(t, Spy(), const Shell(), size: computer);
      double wide() => t.getSize(find.descendant(of: find.byType(Strip), matching: find.byType(AnimatedContainer)).first).width;
      final narrow = wide(), m = await t.createGesture(kind: PointerDeviceKind.mouse);
      await m.addPointer(location: const Offset(700, 400));
      addTearDown(m.removePointer);
      await m.moveTo(const Offset(30, 300)); await calm(t);
      expect(wide(), greaterThan(narrow + 80));
      await m.moveTo(const Offset(900, 400)); await calm(t);
      expect(wide(), narrow);
    });
    page('the loading mark counts, warns, and shows its steps', (t) async {
      addTearDown(() => Loading.one.runs.clear());
      await put(t, Spy(), const Shell(), size: computer);
      Loading.one.begin(1, 'Sample TV'); Loading.one.step(1, 2, count: 1200); await calm(t);
      expect(find.descendant(of: find.byType(LoadMark), matching: find.byWidgetPredicate((w) => w is Text && int.tryParse(w.data ?? '') != null)), findsWidgets);
      await tap(t, find.byType(LoadMark).first);
      expect(find.textContaining('1,200'), findsWidgets);
      Loading.one.step(1, 4, failed: true, why: 'No guide'); Loading.one.end(1); await calm(t);
      expect(Loading.one.wrong, isNotNull);
      expect(find.textContaining('No guide'), findsWidgets);
    });
    test('the ground of a channel comes from its logo', () {
      Uint8List dots(List<int> Function(int i) f) => Uint8List.fromList([for (var i = 0; i < 400; i++) ...f(i)]);
      final red = Ground.of(dots((i) => i % 3 == 0 ? [220, 20, 30, 255] : [0, 0, 0, 0]), 20);
      expect(red.top.r, greaterThan(red.top.b));
      final white = Ground.of(dots((i) => i % 3 == 0 ? [255, 255, 255, 255] : [0, 0, 0, 0]), 20);
      expect(white.light, isFalse);
      final black = Ground.of(dots((i) => i % 3 == 0 ? [5, 5, 5, 255] : [0, 0, 0, 0]), 20);
      expect(black.light, isTrue);
      expect(Ground.of(Uint8List(1600), 20).light, isFalse);
    });
  });

  group('opening', () {
    Future<void> begin(WidgetTester t, Spy lib) async {
      t.view.physicalSize = computer; t.view.devicePixelRatio = 1; addTearDown(t.view.reset);
      debugDefaultTargetPlatformOverride = TargetPlatform.linux;
      await t.runAsync(fonts);
      await t.pumpWidget(LectusPlay(library: lib, start: true)); await t.pump();
    }
    page('it is over by itself after 2.5 seconds, on the logo of the menu', (t) async {
      await begin(t, Spy());
      expect(find.byType(Intro), findsOneWidget);
      await t.pump(const Duration(milliseconds: 2000)); await t.pump(const Duration(milliseconds: 100));
      expect(Nest.find(computer)!.left, lessThan(60));
      await t.pump(const Duration(milliseconds: 500)); await t.pump();
      expect(find.byType(Intro), findsNothing);
    });
    page('any key ends it', (t) async {
      await begin(t, Spy());
      await t.pump(const Duration(milliseconds: 300));
      await t.sendKeyEvent(LogicalKeyboardKey.space); await t.pump(const Duration(milliseconds: 20)); await t.pump(const Duration(milliseconds: 200)); await t.pump();
      expect(find.byType(Intro), findsNothing);
    });
    page('Settings turn it off', (t) async {
      final lib = Spy()..choose('intro', 'off');
      await begin(t, lib);
      expect(find.byType(Intro), findsNothing);
    });
  });

  for (final (size, scale) in [(const Size(360, 640), 1.3), (const Size(640, 360), 1.3), (const Size(900, 700), 1.3), (const Size(1920, 1080), 1.0)]) {
    page('nothing overflows at ${size.width} x ${size.height}, text $scale', (t) async {
      for (final (i, s) in [const Shell(), const Shell(start: 2), const Shell(start: 4), TitleScreen(general), TitleScreen(keeper), TitleScreen(Demo.films[7]), const SearchScreen(), const SearchScreen(section: 'movies', ask: Ask(all: true)), const HistoryScreen()].indexed) {
        await put(t, Spy(), KeyedSubtree(key: ValueKey(i), child: s), size: size, scale: scale);
        if (i == 6) { await t.enterText(find.byType(TextField), 'the'); await calm(t); }
        await t.drag(find.byType(Scrollable).last, const Offset(0, -300), warnIfMissed: false); await calm(t);
        expect(t.takeException(), isNull, reason: 'page $i');
      }
    });
  }
}
