import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/demo_home.dart';
import 'package:lectusplay/demo_tapes.dart';
import 'package:lectusplay/home_sync.dart';
import 'package:lectusplay/main.dart';
import 'package:lectusplay/parts.dart';
import 'package:lectusplay/record.dart';
import 'package:lectusplay/screens/live_guide.dart';
import 'package:lectusplay/screens/live_more.dart';
import 'package:lectusplay/screens/recordings.dart';
import 'package:lectusplay/screens/taping.dart';
import 'package:lectusplay/shell.dart';
import 'package:lectusplay/tapes.dart';

import 'look.dart';

final at = DateTime(2026, 12, 28, 20, 59);

/// Sample channels, and a Home that records them.
class House extends Demo implements HomeHost {
  House({this.records = true}) : super(at: at) { if (records) tapes_ = DemoTapes(home, at); }
  final bool records;
  late final DemoTapes tapes_;
  @override
  final DemoHome home = DemoHome();
  @override
  dynamic noSuchMethod(Invocation i) => super.noSuchMethod(i);
}

Finder press(Pattern label) => find.byWidgetPredicate((w) => w is Press && (w.label ?? '').startsWith(label) || w is Round && (w.label).startsWith(label)).hitTestable();
Future<void> wait(WidgetTester t) async { for (var i = 0; i < 8; i++) { await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 5))); await t.pump(const Duration(milliseconds: 120)); } }
Future<void> tap(WidgetTester t, Pattern label) async {
  final f = find.byWidgetPredicate((w) => w is Press && (w.label ?? '').startsWith(label) || w is Round && w.label.startsWith(label));
  expect(f, findsWidgets, reason: '$label');
  await t.ensureVisible(f.last); await wait(t); await t.tap(f.last); await wait(t);
}
Future<void> show(WidgetTester t, Widget home, House lib, {Size size = computer}) async {
  debugDefaultTargetPlatformOverride = TargetPlatform.linux;
  t.view.physicalSize = size; t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
  await t.runAsync(fonts);
  tapes.look(lib, lib.home);
  await t.pumpWidget(LectusPlay(library: lib, home: home));
  await wait(t);
}
Future<void> shut(WidgetTester t) async { await t.pumpWidget(const SizedBox()); await t.pump(const Duration(seconds: 6)); debugDefaultTargetPlatformOverride = null; }

void main() {
  tearDown(() { tapes.forget(); plans = Plans(); });

  for (final (n, s) in sizes) {
    testWidgets('the page on $n', (t) async { final h = House(); tapes.look(h, h.home); await look(t, 'tapes-$n', s, library: h, home: const RecordingsScreen()); await shut(t); });
  }
  for (final (n, s) in sizes) {
    testWidgets('several chosen, on $n', (t) async {
      final h = House(); h.tapes_.done.add(DemoTapes.tape('m7', 'A short one', at.subtract(const Duration(days: 7)), item: 'x7', bytes: 200000000)); tapes.look(h, h.home);
      await look(t, 'tapes-chosen-$n', s, library: h, home: const RecordingsScreen(), then: () async {
        await t.dragUntilVisible(find.text('Select'), find.byType(ListView).last, const Offset(0, -80)); await wait(t); await t.tap(find.text('Select')); await wait(t); await t.dragUntilVisible(find.byWidgetPredicate((w) => w is Press && (w.label ?? '').startsWith('The Tide')), find.byType(ListView).last, const Offset(0, -60)); await wait(t); await tap(t, 'The Tide Report');
      });
      await shut(t);
    });
  }
  testWidgets('its sheets', (t) async {
    for (final (n, what) in const [('clash', 'Options of The Lighthouse Keeper'), ('one', 'Options of The Tide Report'), ('settings', 'Settings, Room')]) {
      final h = House(); tapes.forget(); tapes.look(h, h.home);
      await look(t, 'tapes-sheet-$n', computer, library: h, home: const RecordingsScreen(), then: () async { final f = press(what); await t.ensureVisible(f.first); await wait(t); await t.tap(f.first); });
      await shut(t);
    }
  });

  for (final (n, s) in const [('phone', Size(390, 844)), ('computer', computer)]) {
    testWidgets('several are chosen and deleted at once, $n', (t) async {
      final h = House();
      for (final (i, name, mb) in const [(7, 'A short one', 200), (8, 'Zebra crossing', 9000)]) {
        h.tapes_.done.add(DemoTapes.tape('m$i', name, at.subtract(Duration(days: i)), item: 'x$i', bytes: mb * 1000000));
        h.home.answers['DELETE /v1/recordings/m$i'] = (_) { h.tapes_.done.removeWhere((t) => t['id'] == 'm$i'); return const <String, Object>{}; };
      }
      await show(t, const RecordingsScreen(), h, size: s);
      List<String> names() => [for (final e in find.byType(Press).evaluate()) if ((e.widget as Press).label case final l? when l.startsWith('A short') || l.startsWith('Zebra')) l.split(',').first];
      await t.dragUntilVisible(find.text('Select'), find.byType(ListView).last, const Offset(0, -80)); await wait(t);
      await t.tap(find.text('Newest first')); await wait(t);
      await t.tap(find.text('Largest first').last); await wait(t);
      expect(h.choice('tapeorder', ''), 'size');
      await t.tap(find.text('Select')); await wait(t);
      expect(find.text('None selected'), findsOneWidget);
      await tap(t, 'Zebra crossing'); await tap(t, 'A short one');
      expect(find.text('2 selected, 9.2 GB'), findsOneWidget);
      await tap(t, 'A short one'); await tap(t, 'A short one');
      await t.tap(find.text('Delete').hitTestable()); await wait(t);
      expect(find.text('Delete 2 recordings?'), findsOneWidget);
      await t.tap(find.text('Delete').last); await wait(t);
      expect(names(), isEmpty);
      expect([for (final d in h.tapes_.done) d['id']], isNot(contains('m8')));
      await shut(t);
    });
  }

  testWidgets('too much at once: another time is taken', (t) async {
    final h = House();
    await show(t, const RecordingsScreen(), h);
    expect(find.text('Not everything fits'), findsOneWidget); expect(find.textContaining('Your service allows two at a time.'), findsOneWidget); expect(find.text('Left alone'), findsNothing);
    await tap(t, 'The Lighthouse Keeper, Harbour News. Your');
    expect(find.text('Three at once'), findsOneWidget);
    await tap(t, 'Take ');
    expect(h.home.said.where((s) => s.startsWith('POST /v1/recordings/take/p1')).single, contains('"channel":"c2"'));
    expect(find.text('Not everything fits'), findsNothing);
    await shut(t);
  });

  testWidgets('one that runs, one that is there, and one of somebody else', (t) async {
    final h = House();
    await show(t, const RecordingsScreen(), h);
    await tap(t, 'Options of Harbour Life'); await tap(t, 'Stop recording');
    expect(h.home.said, contains(startsWith('POST /v1/recordings/stop/r3'))); expect(find.text('Nearly ready'), findsOneWidget);
    await tap(t, 'Options of Night Ferry'); expect(press('Delete'), findsNothing); await t.tapAt(const Offset(5, 5)); await wait(t);
    await tap(t, 'Options of The Tide Report'); await tap(t, 'Never delete it to make room'); await t.pump(const Duration(seconds: 1)); await wait(t);
    expect(h.home.said, contains(startsWith('PUT /v1/recordings/r1')));
    await tap(t, 'Delete'); expect(h.home.said, contains(startsWith('DELETE /v1/recordings/r1'))); expect(find.text('The Tide Report'), findsNothing);
    await shut(t);
  });

  testWidgets('the rules of a series, and what an admin sets', (t) async {
    final h = House();
    await show(t, const RecordingsScreen(), h);
    await tap(t, 'The Lighthouse Keeper, Harbour News, New'); await tap(t, 'Only new episodes');
    await t.tapAt(const Offset(5, 5)); await wait(t);
    expect(h.home.said.last, 'PUT /v1/recordings/rule/s1?userId=${h.me.id} {"only_new":false}'); // sent when the sheet goes, too
    await tap(t, 'Settings, Room'); await tap(t, 'Find adverts'); await t.pump(const Duration(seconds: 1)); await wait(t);
    expect(h.tapes_.settings['adverts'], false);
    await tap(t, 'Find tuners'); expect(find.text('HDHomeRun FLEX'), findsOneWidget); expect(find.text('2 channels'), findsOneWidget);
    await tap(t, 'HDHomeRun FLEX');
    await shut(t);
  });

  testWidgets('a programme is recorded by Home, the whole series too, and its page says so', (t) async {
    final h = House(), c = Demo.all.first, p = Programme('Evening concert', at.add(const Duration(hours: 1)), at.add(const Duration(hours: 2)));
    late BuildContext here;
    await show(t, Builder(builder: (c) { here = c; return const SizedBox.expand(); }), h);
    more(here, h, c, programme: p, guides: Guides(h), watch: () {}, replay: (_) {}, earlier: () {}, several: () {});
    await wait(t);
    expect(press('Record the whole series'), findsOneWidget);
    await tap(t, 'Record the whole series');
    expect(h.home.said.last, contains('"kind":"series"')); expect(h.home.said.last, contains('"channel":"c1"'));
    expect(dotOf(c, p), true); expect(tapes.series.length, 2);
    more(here, h, c, programme: p, guides: Guides(h), watch: () {}, replay: (_) {}, earlier: () {}, several: () {});
    await wait(t);
    expect([press('Don’t record'), press('The series')], everyElement(findsOneWidget));
    await shut(t);
  });

  testWidgets('a time each week on a channel', (t) async {
    final h = House();
    late BuildContext here;
    await show(t, Builder(builder: (c) { here = c; return const SizedBox.expand(); }), h);
    aTime(here, Demo.all[1]); await wait(t);
    await tap(t, 'Begins, more'); await tap(t, 'How long, more'); await tap(t, 'Every week'); await tap(t, 'Record');
    final start = DateTime(2026, 12, 28, 21, 15);
    expect(h.home.said.last, contains('"kind":"time","week":1,"sid":"1","channel":"c2","start":${start.millisecondsSinceEpoch},"stop":${start.add(const Duration(minutes: 75)).millisecondsSinceEpoch}'));
    await shut(t);
  });

  testWidgets('without such a Home nothing of it is there; while it is away it is not forgotten', (t) async {
    final h = House(records: false);
    await show(t, const RecordingsScreen(), h);
    expect(tapes.on, false); expect(tapes.can(Demo.all.first), false); expect(find.textContaining('On LectusPlay Home'), findsNothing);
    await shut(t);
    tapes.forget();
    final a = House();
    await show(t, const RecordingsScreen(), a); expect(tapes.on, true);
    a.home.wrong = const NoHome(code: 'away', words: 'LectusPlay Home does not answer.');
    await t.runAsync(() => expectLater(tapes.load(), throwsA(isA<NoHome>())));
    expect(tapes.on, true);
    await shut(t);
  });

  testWidgets('news of Home are heard, and the open page follows', (t) async {
    final h = House();
    await show(t, const Shell(), h);
    expect(tapes.done.length, 3);
    h.tapes_.done.removeLast();
    Tapes.news.add(7); await wait(t);
    expect(tapes.done.length, 2);
    await shut(t);
  });
}
