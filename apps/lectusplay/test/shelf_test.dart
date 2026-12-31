import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/care.dart' show CareFiles;
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/demo_home.dart';
import 'package:lectusplay/demo_shelf.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/home_sync.dart';
import 'package:lectusplay/main.dart';
import 'package:lectusplay/parts.dart';
import 'package:lectusplay/screens/book.dart';
import 'package:lectusplay/screens/photo.dart';
import 'package:lectusplay/screens/photos.dart';
import 'package:lectusplay/screens/read_look.dart';
import 'package:lectusplay/screens/read_text.dart';
import 'package:lectusplay/screens/read_turn.dart';
import 'package:lectusplay/screens/yours.dart';
import 'package:lectusplay/shelf.dart';
import 'package:lectusplay/shell.dart';
import 'package:lectusplay/yours.dart';
import 'package:material_ui/material_ui.dart';

import 'look.dart';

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

/// Which photo is large now.
String shown(WidgetTester t) => t.widget<PhotoScreen>(find.byType(PhotoScreen)).feed.all[(t.state(find.byType(PhotoScreen)) as dynamic).at as int].id;
String foot(WidgetTester t) => t.widgetList<Text>(find.byType(Text)).map((w) => w.data ?? '').where((s) => s.endsWith(' %')).last;
Map<String, Object?> kept(House h) => (h.home.media!('GET', Uri.parse('/media/Items/b4/Read'), null)! as Map)['Place'] as Map<String, Object?>;
Book wells(House h) => const Book(id: 'b4', name: 'The Time Machine', by: ['H. G. Wells'], part: .64);

void main() {
  setUpAll(() async { TestWidgetsFlutterBinding.ensureInitialized(); await bookLetters(); });
  setUp(() { deck = Deck(); Engine.others.clear(); yours.forget(); });

  group('pictures', () {
    for (final (n, s) in const [('phone', phone), ('tablet', tablet), ('computer', computer)]) {
      for (final long in const [false, true]) {
        final w = long ? '-long' : '';
        for (final on in const ['photos', 'books', 'list']) {
          testWidgets('$on on $n$w', (t) async { await look(t, 'yours-$on-$n$w', s, library: House(long: long, on: on), home: const Shell(start: 4)); await shut(t); });
        }
        testWidgets('a book on $n$w', (t) async { await look(t, 'book-$n$w', s, library: House(long: long), home: BookScreen(Book(id: long ? 'b3' : 'b1', name: ''))); await shut(t); });
        testWidgets('reading on $n$w', (t) async { await look(t, 'read-$n$w', s, library: House(long: long), home: const BookScreen(Book(id: 'b1', name: 'Moby-Dick')), then: () => tap(t, 'Go on')); await shut(t); });
        testWidgets('its look on $n$w', (t) async { await look(t, 'read-look-$n$w', s, library: House(long: long)..choose('read', '20 2 0 0'), home: const BookScreen(Book(id: 'b1', name: 'Moby-Dick')), then: () async { await tap(t, 'Go on'); if (press('Letters and paper').evaluate().isEmpty) await middle(t); await tap(t, 'Letters and paper'); }); await shut(t); });
      }
      testWidgets('a photo on $n', (t) async { await look(t, 'photo-$n', s, library: House(on: 'photos'), home: const Shell(start: 4), then: () => tap(t, 'Photo, ')); await shut(t); });
      testWidgets('an album on $n', (t) async { await look(t, 'album-$n', s, library: House(long: true), home: const AlbumPhotos(PhotoAlbum(id: 'a1', name: 'Sommerferien an der Ostseeküste, Fischereihafen Warnemünde', count: 214))); await shut(t); });
      testWidgets('a comic on $n', (t) async { await look(t, 'comic-$n', s, library: House(), home: const BookScreen(Book(id: 'b5', name: 'Alice')), then: () async { await tap(t, 'Read'); await key(t, LogicalKeyboardKey.pageDown); }); await shut(t); });
      testWidgets('a PDF on $n', (t) async { await look(t, 'pdf-$n', s, library: House(), home: const BookScreen(Book(id: 'b9', name: 'Harbour plans')), then: () => tap(t, 'Read')); await shut(t); });
    }
    for (final (n, s) in const [('flat', flat), ('upright', upright), ('large', large)]) {
      for (final on in const ['photos', 'books', 'list']) { testWidgets('$on on $n', (t) async { await look(t, 'yours-$on-$n', s, library: House(on: on, long: true), home: const Shell(start: 4)); await shut(t); }); }
      testWidgets('reading on $n', (t) async { await look(t, 'read-$n', s, library: House(), home: const BookScreen(Book(id: 'b1', name: 'Moby-Dick')), then: () => tap(t, 'Go on')); await shut(t); });
      testWidgets('a book on $n', (t) async { await look(t, 'book-$n', s, library: House(long: true), home: const BookScreen(Book(id: 'b3', name: ''))); await shut(t); });
    }
  });

  testWidgets('without anything at Home it is only My list', (t) async {
    await show(t, const Shell(start: 4), House(empty: true));
    expect(find.byType(YoursWords), findsNothing); expect(yours.name, 'My list');
    await shut(t);
  });

  testWidgets('large letters and a narrow window break nothing', (t) async {
    for (final on in const ['photos', 'books', 'list']) { yours.forget(); await show(t, const Shell(start: 4), House(long: true, on: on), size: const Size(320, 640), text: 2, touch: true); expect(t.takeException(), isNull, reason: on); await shut(t); }
    await show(t, const BookScreen(Book(id: 'b3', name: '')), House(long: true), size: const Size(320, 640), text: 2, touch: true);
    await t.drag(find.byType(BookScreen), const Offset(0, -500)); await wait(t); await tap(t, 'Read'); await middle(t); await tap(t, 'Letters and paper'); expect(t.takeException(), isNull);
    await shut(t);
  });

  testWidgets('a wide window has a place for each in the menu, a low one only words', (t) async {
    final h = House();
    await show(t, const Shell(start: 4), h);
    expect(t.widget<YoursWords>(find.byType(YoursWords)).all, ['list']); expect(yours.kinds, ['music', 'photos', 'books']);
    await tap(t, 'Books'); expect(find.text('Continue').hitTestable(), findsOneWidget); expect(h.choice('yours', ''), 'books'); expect(press('Photos'), findsOneWidget);
    await t.tap(press('Moby-Dick').first); await wait(t); expect(find.byType(BookScreen), findsOneWidget);
    // From the page of a book to the photos, and with the heart to the list.
    await tap(t, 'Photos'); expect(find.byType(BookScreen), findsNothing); expect(find.text('Albums').hitTestable(), findsOneWidget);
    await tap(t, 'My list'); expect(h.choice('yours', ''), 'list');
    await tap(t, 'Home'); await tap(t, 'Books'); expect(find.text('All books').hitTestable(), findsOneWidget);
    await shut(t);
    yours.forget(); await show(t, const Shell(start: 4), House(), size: const Size(1280, 600)); expect(t.widget<YoursWords>(find.byType(YoursWords)).all, ['list', 'music', 'photos', 'books']);
    await shut(t);
  });

  testWidgets('the words: each opens its own, and it stays where it was left', (t) async {
    final h = House(); const tall = Size(820, 1180);
    await show(t, const Shell(start: 4), h, size: tall);
    expect([for (final n in Yours.names.values) press(n).evaluate().isNotEmpty], [true, true, true, true, false]);
    await tap(t, 'Books'); expect(find.text('Continue').hitTestable(), findsOneWidget); expect(h.choice('yours', ''), 'books');
    await tap(t, 'Photos'); expect(find.text('Albums').hitTestable(), findsOneWidget);
    await t.pumpWidget(const SizedBox()); await show(t, const Shell(start: 4), h, size: tall);
    expect(find.text('Albums').hitTestable(), findsOneWidget);
    await shut(t);
  });

  test('photos fill their lines, no line is too high, and days are not mixed', () {
    final l = [for (var i = 0; i < 400; i++) Photo(id: '$i', name: '', taken: at.subtract(Duration(hours: i * 5)), wide: [400, 1600, 300, 4000][i % 4], high: [600, 900, 900, 900][i % 4])];
    for (final w in const [320.0, 350.0, 1200.0, 2300.0]) {
      final lines = photoLines(l, w, 200, 8), all = [for (final x in lines) for (final c in x.cells) c.$1];
      expect(all, [for (var i = 0; i < 400; i++) i]);
      DateTime? day;
      for (final x in lines) {
        if (x.cells.isEmpty) { day = x.day; continue; }
        expect(x.high, inInclusiveRange(40, 320)); expect(x.cells.fold(-8.0, (a, c) => a + c.$2 + 8), lessThan(w + 1));
        expect(x.cells.every((c) => l[c.$1].taken!.day == day!.day), isTrue);
      }
    }
    expect(photoLines(const [], 300, 200, 8), isEmpty);
    expect(photoLines(const [Photo(id: 'a', name: '')], 300, 200, 8).first.day, isNull);
  });

  testWidgets('one photo large: keys, a heart, a slide show, saving', (t) async {
    final h = House(on: 'photos'), saved = <String>[], was = CareFiles.save;
    CareFiles.save = (url, name) async { saved.add('$url $name'); return true; };
    addTearDown(() => CareFiles.save = was);
    await show(t, const Shell(start: 4), h);
    await tap(t, 'Photo, ');
    final first = shown(t);
    await key(t, LogicalKeyboardKey.arrowRight); expect(shown(t), isNot(first));
    await key(t, LogicalKeyboardKey.arrowLeft); expect(shown(t), first);
    await tap(t, 'Favourite'); expect(h.home.said.any((s) => s.startsWith('POST /media/UserFavoriteItems/$first')), isTrue);
    await tap(t, 'Save on this device'); expect(saved.single, contains('/media/Items/$first/Save/')); 
    await tap(t, 'Slide show');
    await t.pump(PhotoScreen.every); await wait(t); expect(shown(t), isNot(first)); expect(press('Slide show'), findsNothing);
    await t.tapAt(const Offset(700, 450)); await wait(t); expect(press('Slide show'), findsWidgets);
    await tap(t, 'More'); await tap(t, 'About it'); expect(find.text('Linden 7'), findsOneWidget); expect(find.text('1/250 s, f/2.8, ISO 100, 35 mm'), findsOneWidget);
    await shut(t);
  });

  testWidgets('one photo by hand: a swipe, two presses, down to close', (t) async {
    await show(t, const Shell(start: 4), House(on: 'photos'), size: phone, touch: true);
    await t.tap(press('Photo, ').first); await wait(t);
    final first = shown(t);
    await t.fling(find.byType(PhotoScreen), const Offset(-300, 0), 1000); await wait(t); final second = shown(t); expect(second, isNot(first));
    await t.tapAt(const Offset(195, 420)); await t.pump(const Duration(milliseconds: 60)); await t.tapAt(const Offset(195, 420)); await wait(t);
    // Large now: a swipe moves the picture and does not turn.
    await t.drag(find.byType(PhotoScreen), const Offset(-120, 0)); await wait(t); expect(shown(t), second);
    await t.tapAt(const Offset(195, 420)); await t.pump(const Duration(milliseconds: 60)); await t.tapAt(const Offset(195, 420)); await wait(t);
    await t.fling(find.byType(PhotoScreen), const Offset(0, 300), 1500); await wait(t); expect(find.byType(PhotoScreen), findsNothing);
    await shut(t);
  });

  testWidgets('reading: pages turn, the place is kept, letters grow and the words stay', (t) async {
    final h = House();
    await show(t, BookScreen(wells(h)), h);
    await tap(t, 'Go on');
    final a = foot(t);
    await key(t, LogicalKeyboardKey.arrowRight); final b = foot(t); expect(b, isNot(a));
    await wait(t, 14); expect(kept(h)['At'], greaterThan(0));
    final before = _first(t);
    await key(t, LogicalKeyboardKey.equal); expect(h.choice('read', ''), startsWith('22 '));
    expect(_letters(t), contains(before.split(' ').take(4).join(' ')));
    await key(t, LogicalKeyboardKey.arrowLeft); await key(t, LogicalKeyboardKey.arrowLeft); await key(t, LogicalKeyboardKey.arrowLeft);
    expect(find.textContaining('min left in this chapter'), findsOneWidget);
    // On to the end: every page once, and then it is read.
    var n = 0;
    while (find.text('The end').evaluate().isEmpty && n++ < 60) { await key(t, LogicalKeyboardKey.pageDown); }
    expect(n, inInclusiveRange(2, 40)); await wait(t, 14); expect((kept(h)['Share'], kept(h)['Done']), (1000, true));
    await key(t, LogicalKeyboardKey.pageDown); expect(find.text('The end'), findsOneWidget);
    await key(t, LogicalKeyboardKey.escape); expect(find.text('Read to the end'), findsOneWidget);
    await shut(t);
  });

  testWidgets('reading: chapters, a note and back, words to look for', (t) async {
    final h = House();
    await show(t, BookScreen(wells(h)), h);
    await tap(t, 'Go on'); await tap(t, 'Chapters'); await tap(t, '2. The Carpet-Bag'); expect(_letters(t), contains('I stuffed a shirt'));
    await tap(t, 'Chapters'); await tap(t, '1. Loomings'); expect(_letters(t), startsWith('1. Loomings'));
    await tap(t, 'Search in the book'); await t.enterText(find.byType(EditableText), 'CARPET-bag, tucked'); await t.pump(const Duration(milliseconds: 400)); await wait(t);
    await tap(t, 'a shirt or two'); expect(_letters(t), contains('tucked it under my arm'));
    await tap(t, 'Search in the book'); await t.enterText(find.byType(EditableText), 'nowhere at all'); await t.pump(const Duration(milliseconds: 400)); await wait(t); expect(find.text('That is not in this book.'), findsOneWidget);
    await shut(t);
  });

  testWidgets('reading by hand: a press at the side, a swipe, a little pull that stays', (t) async {
    final h = House();
    await show(t, BookScreen(wells(h)), h, size: phone, touch: true);
    await tap(t, 'Go on');
    final a = _first(t);
    await t.tapAt(const Offset(370, 420)); await wait(t); final b = _first(t); expect(b, isNot(a));
    await t.tapAt(const Offset(20, 420)); await wait(t); expect(_first(t), a);
    await t.fling(find.byType(Turner), const Offset(-250, 0), 900); await wait(t); expect(_first(t), b);
    await t.drag(find.byType(Turner), const Offset(-60, 0)); await wait(t); expect(_first(t), b);
    // Before the first page there is nothing.
    await t.tapAt(const Offset(20, 420)); await wait(t); await t.fling(find.byType(Turner), const Offset(250, 0), 900); await wait(t); expect(_first(t), a);
    expect(press('Chapters'), findsNothing); await middle(t); expect(press('Chapters'), findsWidgets);
    await shut(t);
  });

  testWidgets('a comic from right to left, two pages on a wide window, and a page by its number', (t) async {
    final h = House();
    await show(t, const BookScreen(Book(id: 'b5', name: 'Alice')), h);
    await tap(t, 'Read'); expect(find.text('1 of 24'), findsOneWidget);
    await key(t, LogicalKeyboardKey.arrowLeft); expect(find.text('2 and 3 of 24'), findsOneWidget);
    await key(t, LogicalKeyboardKey.arrowRight); expect(find.text('1 of 24'), findsOneWidget);
    await tap(t, 'Page 1 of 24'); await t.enterText(find.byType(EditableText), '99'); await tap(t, 'Go'); expect(find.text('The book has 24 pages.'), findsOneWidget);
    await t.enterText(find.byType(EditableText), '24'); await tap(t, 'Go'); expect(find.text('24 of 24'), findsOneWidget);
    await wait(t, 14); expect(h.home.said.last, contains('"Share":1000'));
    await shut(t);
  });

  test('cutting into pages loses no letter, whatever is in the part', () async {
    TestWidgetsFlutterBinding.ensureInitialized();
    final l = [const Piece('h2', runs: [Run('Heading')]), for (var i = 0; i < 40; i++) ...[Piece('p', runs: [Run('One 😀 two three four five six seven eight nine ten. ' * (i % 5 + 1)), const Run('slanted', Run.slanted)]), if (i % 9 == 0) const Piece('img', src: 'x', wide: 3000, high: 9000)], const Piece('hr'), const Piece('li', mark: '3.', deep: 9, runs: [Run('שלום עולם')])];
    for (final s in const [Sheet(300, 500, 20), Sheet(600, 700, 18), Sheet(260, 80, 43)]) {
      final p = (await cut(l, s, () => false))!, high = <int, double>{};
      expect(p.first.at, 0);
      for (var i = 1; i < p.length; i++) { expect(p[i].at, greaterThanOrEqualTo(p[i - 1].at)); }
      for (final x in p) { for (final c in x.slices) { high[c.piece] = (high[c.piece] ?? 0) + c.high; if (x.slices.length > 1) expect(c.top + c.high, lessThanOrEqualTo(s.height + .5)); } }
      for (final (i, x) in l.indexed) { if (x.letters > 0) { final t = s.painter(x); expect(high[i], closeTo(t.height, 1), reason: '$i'); t.dispose(); } }
      expect(leafAt(p, 0), 0); expect(leafAt(p, 1 << 30), p.length - 1);
    }
  });

  test('in the evening the page is dark, and a strange choice breaks nothing', () {
    const l = ReadLook(paper: 2);
    expect((l.at(DateTime(2026, 1, 1, 12)).light, l.at(DateTime(2026, 1, 1, 21)).light, l.but(evening: false).at(DateTime(2026, 1, 1, 21)).light), (true, false, true));
    final h = House()..choose('read', 'x 9 -4'); expect((ReadLook.of(h).size, ReadLook.of(h).paper, ReadLook.of(h).evening), (20, 2, false));
    expect(larger(const ReadLook(size: 43), 1).size, 43);
  });
}

Future<void> middle(WidgetTester t) async { final s = t.view.physicalSize / t.view.devicePixelRatio; await t.tapAt(Offset(s.width / 2, s.height / 2)); await wait(t, 4); }
String _letters(WidgetTester t) => t.widgetList<Semantics>(find.ancestor(of: find.byType(Turner), matching: find.byType(Semantics))).map((s) => s.properties.label).whereType<String>().first;
String _first(WidgetTester t) => _letters(t).substring(0, 40);
