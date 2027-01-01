import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart' hide Fake;
import 'package:lectusplay/data.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/screens/live.dart';
import 'package:lectusplay/screens/live_guide.dart';
import 'package:lectusplay/screens/live_stage.dart';
import 'package:lectusplay/screens/player.dart';
import 'package:lectusplay/shell.dart';

import 'look.dart';
import 'watch_test.dart' show Fake, Full, app, label, settle;

/// Answers a search only when it is told to.
class Late extends Full {
  final asked = <String>[];
  final names = <String, Completer<List<Channel>>>{};
  final airings = <String, Completer<List<Airing>>>{};
  @override
  Future<Found> find(String text) async => Found(const [], const [], await (names[text] = Completer()).future);
  @override
  Future<List<Airing>> programmes(String text) { asked.add(text); return text.isEmpty ? Future.value(const []) : (airings[text] = Completer()).future; }
}

/// Has many channels whose names end in numbers.
class Numbers extends Full {
  @override
  Future<List<Channel>> channels({String? group}) async {
    const l = [Channel(id: 'x1', name: 'Pitch 11', number: 1), Channel(id: 'x2', name: 'Pitch 2', number: 2), Channel(id: 'x3', name: 'Arena', number: 3), Channel(id: 'x4', name: 'Pitch 1', number: 4)];
    return byName ? [l[2], l[3], l[1], l[0]] : l;
  }
  @override
  Future<List<Programme>> guide(Channel c) async => const [];
}

class Broken extends Full {
  bool broken = true;
  @override
  Future<Playing> open({Item? item, Episode? episode, Channel? channel, Version? version, bool fromStart = false}) =>
    broken ? Future.error('This channel is not in your package.') : super.open(item: item, episode: episode, channel: channel, version: version, fromStart: fromStart);
}

final picture = find.byType(StagePicture, skipOffstage: false);
Rect place(WidgetTester t) => t.getRect(picture);
Finder get whole => label(RegExp(', full screen\$'));
Future<void> search(WidgetTester t, String words) async {
  if (find.byType(EditableText).evaluate().isEmpty) { await t.tap(label('Search channels and programmes')); await settle(t, 4); }
  await t.enterText(find.byType(EditableText), words);
  await t.pump(const Duration(milliseconds: 120));
  await t.pump();
}
Iterable<String> channels(WidgetTester t) => t.widgetList<ChannelRow>(find.byType(ChannelRow)).map((r) => r.channel.name);

void main() {
  setUp(Fake.clear);

  group('the picture', () {
    for (final (n, s) in [('phone', phone), ('phone on its side', flat), ('tablet', tablet), ('tablet upright', upright), ('computer', computer)]) {
      testWidgets('grows and shrinks without a cut or a second connection, $n', (t) async {
        debugDefaultTargetPlatformOverride = s == computer ? TargetPlatform.linux : TargetPlatform.iOS;
        await app(t, const Shell(start: 1), size: s);
        final home = place(t), full = Rect.fromCenter(center: (Offset.zero & s).center, width: s.width / s.height > 16 / 9 ? s.height * 16 / 9 : s.width, height: s.width / s.height > 16 / 9 ? s.height : s.width * 9 / 16);
        expect((home.width / home.height - 16 / 9).abs(), lessThan(.02));
        expect(Rect.fromLTRB(0, 0, s.width + 1, s.height + 1).expandToInclude(home), Rect.fromLTRB(0, 0, s.width + 1, s.height + 1));
        await t.tapAt(home.center);
        await t.pump();
        var last = home;
        var steps = 0;
        for (var i = 0; i < 18; i++) {
          await t.pump(const Duration(milliseconds: 16));
          final now = place(t);
          // Never a jump: each step is a part of the way, always onwards.
          expect((now.center - full.center).distance, lessThanOrEqualTo((last.center - full.center).distance + .01));
          expect((now.center - last.center).distance, lessThan((home.center - full.center).distance * .45 + 1));
          if (now != last) steps++;
          last = now;
        }
        expect(steps, greaterThan(8));
        await t.pump(const Duration(milliseconds: 100));
        await settle(t, 2);
        expect(find.byType(PlayerScreen), findsOneWidget);
        await t.binding.handlePopRoute();
        await t.pump();
        await t.pump();
        final start = place(t);
        expect((start.center - full.center).distance, lessThan((home.center - full.center).distance * .3 + 1));
        await settle(t, 5);
        expect(place(t), home);
        expect(find.byType(PlayerScreen), findsNothing);
        expect(Fake.log, ['open http://c3']);
        expect((Fake.all.length, Fake.most, Fake.open_), (1, 1, 1));
        debugDefaultTargetPlatformOverride = null;
      });
    }

    for (final (n, s) in [('phone', phone), ('phone on its side', flat), ('tablet', tablet), ('tablet upright', upright), ('computer', computer)]) {
      testWidgets('subtitles stand above what covers the picture, and the chosen channel is in full sight, $n', (t) async {
        await app(t, const Shell(start: 1), size: s);
        final home = place(t), by = t.widget<Covered>(find.descendant(of: find.byType(StagePicture), matching: find.byType(Covered))).by;
        expect(by, inInclusiveRange(home.height * .15, home.height * .6));
        final words = find.text('Harbour City v Northgate');
        final title = words.evaluate().map((e) => (e.renderObject! as RenderBox).localToGlobal(Offset.zero)).where((o) => o.dx + 1 > home.left && home.contains(o)).map((o) => o.dy);
        for (final y in title) { if (s != computer) expect(home.bottom - by, lessThanOrEqualTo(y + 1)); }
        if (s == flat) expect(find.text('Full time'), findsWidgets);
        if (s == flat) expect(t.widget<ListView>(find.byType(ListView).first).controller!.offset % ChannelRow.step, closeTo(0, .01));
        // The chosen channel stands clear of the bar at the bottom.
        final row = find.byWidgetPredicate((w) => w is ChannelRow && w.on);
        if (s == phone || s == upright) expect(t.getRect(row).bottom, lessThanOrEqualTo(s.height - barSpace(t.element(find.byType(LiveScreen))).bottom + 1));
        await t.tapAt(home.center);
        await settle(t, 5);
        expect(find.byType(PlayerScreen), findsOneWidget);
      });
    }

    testWidgets('turns round in the middle of the way, from where it is', (t) async {
      await app(t, const Shell(start: 1), size: tablet);
      final home = place(t);
      await t.tapAt(home.center);
      await t.pump();
      await t.pump(const Duration(milliseconds: 60));
      final before = place(t);
      expect(before.width, greaterThan(home.width));
      await t.binding.handlePopRoute();
      await t.pump();
      expect((place(t).center - before.center).distance, lessThan(1));
      await t.pump(const Duration(milliseconds: 40));
      expect(place(t).width, lessThan(before.width));
      await settle(t);
      expect(place(t), home);
      expect(Fake.log, ['open http://c3']);
    });

    testWidgets('a swipe up on the whole screen goes to the next channel, and the page has it afterwards', (t) async {
      debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
      await app(t, const Shell(start: 1), size: phone);
      final first = deck.playing?.channel?.id;
      await t.tapAt(place(t).center);
      await settle(t);
      final g = await t.startGesture(const Offset(195, 600));
      for (var i = 0; i < 20; i++) { await g.moveBy(const Offset(0, -20)); await t.pump(const Duration(milliseconds: 16)); }
      await g.up();
      await settle(t, 20);
      final next = deck.playing?.channel?.id;
      expect((find.byType(PlayerScreen).evaluate().length, next == first), (1, false));
      await t.binding.handlePopRoute(); await settle(t, 16);
      expect((find.byType(PlayerScreen).evaluate().length, deck.playing?.channel?.id), (0, next));
      debugDefaultTargetPlatformOverride = null;
    });
    testWidgets('a swipe down brings it back, a short one does not', (t) async {
      debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
      await app(t, const Shell(start: 1), size: phone);
      final home = place(t);
      await t.tapAt(home.center);
      await settle(t);
      var g = await t.startGesture(const Offset(195, 300));
      for (var i = 0; i < 6; i++) { await g.moveBy(const Offset(0, 12)); await t.pump(const Duration(milliseconds: 16)); }
      await t.pump(const Duration(milliseconds: 300));
      expect(place(t).center.dy, greaterThan(422 + 30)); // it follows the finger
      await g.moveBy(Offset.zero);
      await t.pump(const Duration(milliseconds: 300));
      await g.up();
      await settle(t);
      expect(find.byType(PlayerScreen), findsOneWidget);
      g = await t.startGesture(const Offset(195, 300));
      for (var i = 0; i < 12; i++) { await g.moveBy(const Offset(0, 20)); await t.pump(const Duration(milliseconds: 16)); }
      final held = place(t);
      await g.up();
      await t.pump();
      await t.pump();
      expect((place(t).center - held.center).distance, lessThan(30));
      await settle(t);
      expect(find.byType(PlayerScreen), findsNothing);
      expect(place(t), home);
      expect(Fake.log, ['open http://c3']);
      debugDefaultTargetPlatformOverride = null;
    });

    testWidgets('only fades when less motion is asked for', (t) async {
      t.platformDispatcher.accessibilityFeaturesTestValue = const FakeAccessibilityFeatures(disableAnimations: true);
      addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
      await app(t, const Shell(start: 1), size: phone);
      final home = place(t);
      await t.tapAt(home.center);
      await t.pump();
      await t.pump(const Duration(milliseconds: 80));
      expect(place(t), home);
      expect(t.widget<FadeTransition>(find.ancestor(of: find.byType(PlayerScreen), matching: find.byType(FadeTransition)).first).opacity.value, inExclusiveRange(0, 1));
      await settle(t);
      await t.binding.handlePopRoute();
      await settle(t);
      expect((place(t), Fake.log.length), (home, 1));
      await t.tap(label('Search channels and programmes'));
      await t.pump();
      expect(place(t).width, 216);
    });

    testWidgets('stays while the list scrolls, and what is on takes less room', (t) async {
      await app(t, const Shell(start: 1), size: phone, lib: Full()..many = 80);
      final home = place(t), list = t.getTopLeft(find.byType(ListView)).dy;
      await t.drag(find.byType(ListView), const Offset(0, -200));
      await settle(t);
      expect(place(t), home);
      expect(t.getTopLeft(find.byType(ListView)).dy, lessThan(list));
      await t.drag(find.byType(ListView), const Offset(0, 900));
      await settle(t);
      expect(t.getTopLeft(find.byType(ListView)).dy, list);
    });

    testWidgets('says why a channel does not open, and tries again', (t) async {
      final l = Broken();
      await app(t, const Shell(start: 1), size: phone, lib: l);
      expect(find.text('This channel is not in your package.'), findsOneWidget);
      expect(Fake.log, isEmpty);
      l.broken = false;
      await t.tap(label('Try again'));
      await settle(t);
      expect(find.text('This channel is not in your package.'), findsNothing);
      expect(Fake.log, ['open http://c3']);
      Fake.all.last.fail('Your TV service closed the connection.');
      await settle(t);
      expect(find.text('Your TV service closed the connection.'), findsOneWidget);
      await t.tap(label('Try again'));
      await settle(t);
      expect(Fake.log, ['open http://c3', 'stop', 'open http://c3']);
      expect(Fake.most, 1);
    });

    testWidgets('a channel chosen in the player is the one on the page afterwards', (t) async {
      await app(t, const Shell(start: 1), size: tablet);
      await t.tapAt(place(t).center);
      await settle(t);
      await t.sendKeyEvent(LogicalKeyboardKey.keyN);
      await settle(t);
      final now = deck.playing!.channel!;
      expect(now.id, isNot('c3'));
      await t.binding.handlePopRoute();
      await settle(t);
      expect(find.descendant(of: find.byType(LiveScreen), matching: label(RegExp('^${now.name}, full screen'))), findsOneWidget);
      expect((Fake.log.length, Fake.most), (3, 1));
    });
  });

  group('the search', () {
    testWidgets('names come first, then programmes, and the picture goes on', (t) async {
      final l = Late();
      await app(t, const Shell(start: 1), size: phone, lib: l);
      await search(t, 'harb');
      expect(place(t).width, 216);
      l.names['harb']!.complete([const Channel(id: 'c1', name: 'Harbour News')]);
      await t.pump();
      await t.pump();
      expect(channels(t), ['Harbour News']);
      expect(find.byType(AiringRow), findsNothing);
      expect(l.asked.last, 'harb');
      final at = l.now;
      l.airings['harb']!.complete([
        Airing(const Channel(id: 'c3', name: 'Pitch One'), Programme('Harbour City v Northgate', at.subtract(const Duration(hours: 1)), at.add(const Duration(minutes: 9)))),
        Airing(const Channel(id: 'c5', name: 'Court Two'), Programme('Harbour circuit', DateTime(2026, 12, 29, 14), DateTime(2026, 12, 29, 15))),
        Airing(const Channel(id: 'c8', name: 'Atlas Docs'), Programme('The old harbour', DateTime(2026, 12, 30, 19, 30), DateTime(2026, 12, 30, 20))),
      ]);
      await settle(t, 2);
      expect([for (final s in ['Now', 'Tomorrow 14:00', 'Wed 19:30']) find.text(s).evaluate().length], [1, 1, 1]);
      expect(Fake.log, ['open http://c3']); // nothing was opened or closed
    });

    testWidgets('typing on ends the search before, and an old answer changes nothing', (t) async {
      final l = Late();
      await app(t, const Shell(start: 1), size: tablet, lib: l);
      await search(t, 'ha');
      l.names['ha']!.complete(const []);
      await t.pump();
      await t.pump();
      expect(l.asked, ['', 'ha']);
      await search(t, 'har');
      expect(l.asked, ['', 'ha', '']); // told to stop at once
      l.airings['ha']!.complete([Airing(const Channel(id: 'c1', name: 'Harbour News'), Programme('Hats', l.now, l.now.add(const Duration(hours: 1))))]);
      l.names['har']!.complete(const []);
      await settle(t, 2);
      expect(find.text('Hats'), findsNothing);
      l.airings['har']!.complete(const []);
      await settle(t, 2);
      expect(find.text('Nothing is called “har”.'), findsOneWidget);
    });

    testWidgets('a found channel plays in the small picture, a found programme too, and X clears, then closes', (t) async {
      await app(t, const Shell(start: 1), size: phone);
      await search(t, 'harb');
      await settle(t, 2);
      await t.tap(label(RegExp('^Harbour News, ')).first);
      await settle(t);
      expect(Fake.log.last, 'open http://c1');
      expect(find.byType(EditableText), findsOneWidget);
      await t.tap(label(RegExp('^Harbour City v Northgate, Pitch One, Now')));
      await settle(t);
      expect(Fake.log.last, 'open http://c3');
      await t.tap(label('Clear'));
      await settle(t, 2);
      expect(t.widget<EditableText>(find.byType(EditableText)).controller.text, '');
      expect(channels(t).length, greaterThan(2));
      await t.tap(label('Clear'));
      await settle(t);
      expect(find.byType(EditableText), findsNothing);
      expect(place(t).width, phone.width);
      expect(Fake.most, 1);
    });

    testWidgets('Back closes the search before the page', (t) async {
      await app(t, const Shell(start: 1), size: phone);
      await search(t, 'harb');
      await t.binding.handlePopRoute();
      await settle(t);
      expect(find.byType(EditableText), findsNothing);
      expect(find.byType(LiveScreen), findsOneWidget);
    });

    testWidgets('on a computer Enter plays the first and Escape closes', (t) async {
      debugDefaultTargetPlatformOverride = TargetPlatform.linux;
      await app(t, const Shell(start: 1), size: computer);
      await search(t, 'news');
      await settle(t, 2);
      await t.testTextInput.receiveAction(TextInputAction.search);
      await settle(t);
      expect(Fake.log.last, 'open http://c1');
      await t.sendKeyEvent(LogicalKeyboardKey.escape);
      await settle(t);
      expect(find.byType(EditableText), findsNothing);
      debugDefaultTargetPlatformOverride = null;
    });
  });

  testWidgets('the order is by name with 2 before 11, or the number of the service, and is remembered', (t) async {
    final l = Numbers();
    await app(t, const Shell(start: 1), size: phone, lib: l);
    expect(channels(t).take(4), ['Arena', 'Pitch 1', 'Pitch 2', 'Pitch 11']);
    await t.tap(label('Order: by name'));
    await settle(t);
    expect(channels(t).take(4), ['Pitch 11', 'Pitch 2', 'Arena', 'Pitch 1']);
    expect(l.choice('chorder', ''), 'number');
    expect(label('Order: by number'), findsOneWidget);
    await t.pump(const Duration(seconds: 5));
  });

  test('when something is on', () {
    final now = DateTime(2026, 12, 28, 20, 59);
    String at(DateTime d) => whenOn(Programme('', d, d.add(const Duration(hours: 1))), now);
    expect([at(DateTime(2026, 12, 28, 20, 30)), at(DateTime(2026, 12, 28, 23)), at(DateTime(2026, 12, 29, 0, 5)), at(DateTime(2027, 1, 1, 9))], ['Now', '23:00', 'Tomorrow 00:05', 'Fri 09:00']);
  });
}
