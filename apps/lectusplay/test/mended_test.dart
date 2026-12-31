import 'dart:io';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/gestures.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/parts.dart';
import 'package:lectusplay/pixels.dart';
import 'package:lectusplay/screens/depth_head.dart';
import 'package:lectusplay/screens/person.dart';
import 'package:lectusplay/screens/title.dart';
import 'package:lectusplay/shell.dart';
import 'package:material_ui/material_ui.dart';

import 'look.dart';

final at = DateTime(2026, 12, 28, 20, 59);

/// [paint] gives the colour of each dot, as 0xAARRGGBB.
Uint8List dots(int w, int h, int Function(int x, int y) paint) => Uint8List.fromList([for (var y = 0; y < h; y++) for (var x = 0; x < w; x++) ...[paint(x, y) >> 16 & 255, paint(x, y) >> 8 & 255, paint(x, y) & 255, paint(x, y) >> 24 & 255]]);
bool letters(int x, int y) => x > 10 && x < 90 && y > 10 && y < 30 && x % 12 < 5;
const clear = 0, white = 0xFFFFFFFF, black = 0xFF000000, grey = 0xFF8A8A8A;

void main() {
  test('which drawn names can stand on the black page', () {
    bool can(int Function(int, int) f) => stands(dots(100, 40, f), 100, 40);
    expect(can((x, y) => letters(x, y) ? white : clear), true, reason: 'light letters on nothing');
    expect(can((x, y) => letters(x, y) ? black : white), false, reason: 'black on a white square');
    expect(can((x, y) => letters(x, y) ? white : black), false, reason: 'white on a black square is a box too');
    expect(can((x, y) => letters(x, y) ? black : clear), false, reason: 'black letters on a black page');
    expect(can((x, y) => y < 6 || letters(x, y) ? 0xFFE0B040 : clear), true, reason: 'letters that touch the edge');
    expect(can((x, y) => (x < 4 || x > 95) && (y < 4 || y > 35) ? clear : white), false, reason: 'only round corners are clear');
    expect(can((_, _) => clear), false, reason: 'nothing at all');
    expect(stands(Uint8List(8), 100, 40), false);
  });

  test('black bars at the sides', () {
    double of(int Function(int, int) f) => bars(dots(160, 90, f), 160, 90);
    expect(of((x, y) => x < 20 || x >= 140 ? black : grey), closeTo(.125, .001), reason: 'a 4:3 picture made wide');
    expect(of((x, y) => x < 20 || x >= 140 ? 0xFF050505 : grey), closeTo(.125, .001), reason: 'nearly black after it was packed');
    expect([of((_, _) => grey), of((_, _) => black), of((x, _) => x < 20 ? black : grey), of((x, _) => x < 60 || x > 100 ? black : grey), of((x, y) => x < 20 || x >= 140 ? y == 45 ? grey : black : grey)], everyElement(0));
  });

  test('each source once', () {
    expect(once(['Wikipedia (CC BY-SA)', 'TVmaze', 'TVmaze (CC BY-SA)', 'Wikidata', 'TVmaze']), ['Wikipedia (CC BY-SA)', 'TVmaze (CC BY-SA)', 'Wikidata']);
    expect(once([]), isEmpty);
  });

  test('what two places say about an episode', () {
    const own = EpisodeFacts(season: 1, number: 2, guests: [Role('Eve Guest', id: '7')]), other = EpisodeFacts(season: 1, number: 2, about: 'The lamp.', guests: [Role('Eve guest', part: 'A Sailor', picture: 'p'), Role('Max Extra', part: 'Cook')]);
    expect([for (final g in own.and(other).guests) (g.name, g.id, g.part, g.picture)], [('Eve Guest', '7', 'A Sailor', 'p'), ('Max Extra', '', 'Cook', '')]);
    expect(own.and(other).about, 'The lamp.');
  });

  testWidgets('a logo in a white box is not shown, the name is written', (t) async {
    final dir = Directory.systemTemp.createTempSync('logos');
    addTearDown(() => dir.deleteSync(recursive: true));
    Future<String> drawn(String name, int Function(int, int) f) async {
      final b = await ui.ImmutableBuffer.fromUint8List(dots(100, 40, f)), c = await ui.ImageDescriptor.raw(b, width: 100, height: 40, pixelFormat: ui.PixelFormat.rgba8888).instantiateCodec(), i = (await c.getNextFrame()).image;
      final file = File('${dir.path}/$name.png')..writeAsBytesSync((await i.toByteData(format: ui.ImageByteFormat.png))!.buffer.asUint8List());
      return 'file:${file.path}';
    }
    for (final (name, f, good) in [('box', (int x, int y) => letters(x, y) ? black : white, false), ('clear', (int x, int y) => letters(x, y) ? white : clear, true)]) {
      final url = (await t.runAsync(() => drawn(name, f)))!;
      // Asked first: a picture that starts inside the test's own clock never comes.
      expect(await t.runAsync(() => drawnNames.of(url)), good);
      await t.pumpWidget(MaterialApp(home: Center(child: BigName('The Twilight', size: 60, logo: url))));
      expect(find.byType(Image), good ? findsOneWidget : findsNothing, reason: name);
      if (!good) expect(find.text('The Twilight'), findsOneWidget);
    }
  });

  testWidgets('words keep their place under the pointer, and the ring keeps away from them', (t) async {
    await look(t, 'mended-person', computer, home: PersonScreen(const Role('Ida Marsh', id: 'p1', part: 'The keeper'), Demo.showsAll[0]));
    await t.scrollUntilVisible(find.text('Downriver').last, 200, scrollable: find.byType(Scrollable).first);
    await t.pumpAndSettle(const Duration(milliseconds: 100), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 5));
    Rect place() => t.getRect(find.text('Downriver').last);
    final before = place(), press = t.widget<Press>(find.ancestor(of: find.text('Downriver').last, matching: find.byType(Press)).first);
    final mouse = await t.createGesture(kind: PointerDeviceKind.mouse);
    addTearDown(mouse.removePointer);
    await mouse.addPointer(location: before.center - const Offset(0, 3));
    await mouse.moveTo(before.center);
    await t.pumpAndSettle(const Duration(milliseconds: 100), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 3));
    expect(place(), before);
    expect(press.space, greaterThan(5));
  });

  for (final (name, words, home) in [('person', 'Herself', () => PersonScreen(const Role('Ida Marsh', id: 'p1', part: 'The keeper'), Demo.showsAll[0]) as Widget), ('awards', 'Memory of the World', () => TitleScreen(Demo.films[2]))]) {
    testWidgets('the ring around $name', (t) => look(t, 'mended-ring-$name', computer, home: home(), then: () async {
      final view = t.state<ScrollableState>(find.byType(Scrollable).first).position;
      for (var i = 0; i < 30 && (find.text(words).evaluate().isEmpty || t.getCenter(find.text(words).last).dy > 700); i++) { view.jumpTo(view.pixels + 150); await t.pump(); }
      final mouse = await t.createGesture(kind: PointerDeviceKind.mouse);
      addTearDown(mouse.removePointer);
      await mouse.addPointer(location: t.getCenter(find.text(words).last) - const Offset(0, 3));
      await mouse.moveTo(t.getCenter(find.text(words).last));
    }));
  }

  for (final (page, start) in [('films', 2), ('shows', 3)]) {
    testWidgets('the large poster of $page opens its page', (t) async {
      await look(t, 'mended-front-$page', computer, home: Shell(start: start));
      final wide = find.byWidgetPredicate((w) => w is Press && w.lift && w.child is ClipRRect && w.hold != null && w.space == 0 && w.lit == null);
      expect(wide, findsOneWidget);
      final mouse = await t.createGesture(kind: PointerDeviceKind.mouse);
      addTearDown(mouse.removePointer);
      await mouse.addPointer(location: t.getCenter(wide) - const Offset(0, 5));
      await mouse.moveTo(t.getCenter(wide));
      await t.pump(const Duration(milliseconds: 300));
      expect(RendererBinding.instance.mouseTracker.debugDeviceActiveCursor(1), SystemMouseCursors.click);
      await t.tap(wide); await t.pump(); await t.pump(const Duration(milliseconds: 400));
      expect(find.byType(TitleScreen), findsOneWidget);
    });
  }
}
