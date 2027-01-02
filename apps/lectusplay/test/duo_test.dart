import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart' hide Fake;
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/parts.dart';
import 'package:lectusplay/screens/matches.dart';
import 'package:lectusplay/screens/add.dart';
import 'package:lectusplay/screens/player.dart';
import 'package:lectusplay/screens/search.dart';
import 'package:lectusplay/screens/settings.dart';
import 'package:lectusplay/screens/title.dart';
import 'package:lectusplay/screens/welcome.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/shell.dart';

import 'look.dart';
import 'watch_test.dart' show Fake, Full, film, settle;

/// A phone that opens like a book, such as the iPhone Duo: closed and open, upright and on its side.
const closed = Size(466, 678), open = Size(669, 951);
const duo = [('Closed', closed), ('ClosedFlat', Size(678, 466)), ('Open', open), ('OpenFlat', Size(951, 669))];

void main() {
  setUp(Fake.clear);
  for (final (n, s) in duo) {
    for (final (i, (_, name)) in tabs.indexed) { testWidgets('$name, $n', (t) => look(t, 'duo$n$name', s, library: Full(), home: Shell(start: i))); }
    testWidgets('a film, $n', (t) => look(t, 'duo${n}Film', s, library: Full(), home: TitleScreen(Demo.films[0])));
    testWidgets('a show, $n', (t) => look(t, 'duo${n}Show', s, library: Full(), home: TitleScreen(Demo.showsAll[0])));
    testWidgets('the first page, $n', (t) => look(t, 'duo${n}Welcome', s, home: WelcomePage(onBegin: () {}, onJoin: () {})));
    testWidgets('sport, $n', (t) => look(t, 'duo${n}Sport', s, home: const MatchesScreen()));
    testWidgets('search, $n', (t) => look(t, 'duo${n}Search', s, library: Full(), home: const SearchScreen()));
    testWidgets('settings, $n', (t) => look(t, 'duo${n}Settings', s, library: Full(), home: const SettingsScreen()));
    testWidgets('add, $n', (t) => look(t, 'duo${n}Add', s, library: Full(), home: const AddScreen()));
    testWidgets('player, $n', (t) => look(t, 'duo${n}Player', s, library: Full(), home: PlayerScreen(film(const Duration(minutes: 38)))));
  }

  Future<void> turn(WidgetTester t, Size to) async {
    t.view.physicalSize = to * t.view.devicePixelRatio;
    await settle(t, 6);
    expect(MediaQuery.sizeOf(t.element(find.byWidgetPredicate((w) => w is Shell || w is PlayerScreen))), to, reason: 'the page knows its new size');
  }

  testWidgets('a channel goes on while it is opened and closed', (t) async {
    await look(t, 'duoTurnLive', closed, library: Full(), home: const Shell(start: 1));
    final was = deck.playing, engines = Fake.all.length;
    expect(was, isNotNull);
    for (final (_, s) in [...duo, duo.first]) {
      await turn(t, s);
      expect(t.takeException(), isNull, reason: '$s');
      expect(deck.playing, same(was), reason: 'the same connection at $s');
      expect(Fake.all.length, engines);
    }
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('a film goes on while it is opened and closed', (t) async {
    await look(t, 'duoTurnPlayer', closed, library: Full(), home: PlayerScreen(film(const Duration(minutes: 38))));
    final was = deck.playing, engines = Fake.all.length, log = Fake.log.length;
    expect(was, isNotNull);
    for (final (_, s) in [...duo, duo.first]) {
      await turn(t, s);
      expect(t.takeException(), isNull, reason: '$s');
      expect(deck.playing, same(was), reason: 'the same connection at $s');
      expect(Fake.all.length, engines);
      expect(Fake.log.skip(log).where((l) => l.startsWith('open')), isEmpty);
    }
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('the page and the place on it stay when it is opened', (t) async {
    await look(t, 'duoTurnPage', closed, library: Full(), home: const Shell(start: 2));
    ScrollPosition down() => t.stateList<ScrollableState>(find.byType(Scrollable).hitTestable()).map((s) => s.position).firstWhere((p) => p.axis == Axis.vertical);
    double row() => t.getTopLeft(find.text('Recently watched').hitTestable()).dy;
    await t.dragFrom(const Offset(233, 480), const Offset(0, -260)); await settle(t);
    final was = row();
    expect(down().pixels, greaterThan(150));
    for (final s in [open, const Size(951, 669), closed]) {
      await turn(t, s);
      expect(t.takeException(), isNull, reason: '$s');
      expect(down().pixels == down().maxScrollExtent || (row() - was).abs() < 30, isTrue, reason: 'the same row at the same place at $s: ${row()}, was $was');
    }
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('every phone is upright again after it was turned', (t) async {
    await look(t, 'duoTurnPhone', const Size(440, 956), library: Full(), home: const Shell());
    for (final s in const [Size(956, 440), Size(440, 956)]) { await turn(t, s); expect(t.takeException(), isNull); expect(t.getSize(find.byType(Shell)), s); }
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('the poster in the middle is the one that is told about, also after opening and closing', (t) async {
    await look(t, 'duoTurnReel', closed, library: Full(), home: const Shell(start: 2));
    // The name stands once as large words; the poster with the same name is in the middle.
    void right() {
      final name = t.widgetList<Text>(find.byType(Text)).firstWhere((w) => w.style?.fontSize == 36 || w.style?.fontSize == 28).data!;
      final middles = find.byWidgetPredicate((w) => w is Poster && w.item.name == name && w.width == 108).evaluate().map((e) => (e.renderObject! as RenderBox).localToGlobal((e.renderObject! as RenderBox).size.center(Offset.zero)).dx);
      expect(middles.any((x) => (x - 233).abs() < 3), isTrue, reason: '$name at $middles');
    }
    right();
    await turn(t, open); await t.pump(const Duration(seconds: 9)); await settle(t); // the next one had its turn meanwhile
    await turn(t, closed); await settle(t);
    right();
    await t.pumpWidget(const SizedBox());
  });

  for (final (n, s) in [('Open', open), ('ClosedFlat', const Size(678, 466))]) {
    testWidgets('no button lies on the large poster, $n', (t) async {
      for (final i in [2, 3, 4]) {
        await look(t, 'duoClear$n$i', s, library: Full(), home: Shell(start: i));
        final poster = t.getRect(find.byWidgetPredicate((w) => w is ClipRRect && w.borderRadius == BorderRadius.circular(14) && w.child is SizedBox).hitTestable().first);
        for (final b in find.byType(Round).evaluate()) {
          final box = b.renderObject! as RenderBox, r = box.localToGlobal(Offset.zero) & box.size;
          expect(r.overlaps(poster), isFalse, reason: '${(b.widget as Round).label} at $r, poster $poster');
          expect(r.right, lessThanOrEqualTo(s.width - 12));
        }
        await t.pumpWidget(const SizedBox());
      }
    });
  }
}
