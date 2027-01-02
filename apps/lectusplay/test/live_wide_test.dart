import 'package:flutter/foundation.dart';
import 'package:flutter/gestures.dart' show kSecondaryButton;
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart' hide Fake;
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/record.dart';
import 'package:lectusplay/screens/live_card.dart';
import 'package:lectusplay/screens/live_groups.dart';
import 'package:lectusplay/screens/live_guide.dart';
import 'package:lectusplay/screens/live_rows.dart';
import 'package:lectusplay/channels.dart';
import 'package:lectusplay/screens/multi.dart';
import 'package:lectusplay/screens/player.dart';
import 'package:lectusplay/shell.dart';

import 'look.dart';
import 'watch_test.dart' show Fake, Full, app, dark, label, settle;

// The three levels of Live TV on a wide window, its keyboard, groups, languages, options, several channels, and recordings.

LiveRows rows(WidgetTester t) => t.widget(find.byType(LiveRows));
int level(WidgetTester t) => rows(t).deep ? 2 : find.byType(PlaceList).evaluate().isEmpty ? 1 : 0;
String here(WidgetTester t) => rows(t).channels[rows(t).row].name;
List<String> names(WidgetTester t) => [for (final c in rows(t).channels) c.name];
Future<void> keys(WidgetTester t, List<LogicalKeyboardKey> l) async { for (final k in l) { await t.sendKeyEvent(k); await settle(t); } }
const up = LogicalKeyboardKey.arrowUp, down = LogicalKeyboardKey.arrowDown, left = LogicalKeyboardKey.arrowLeft, right = LogicalKeyboardKey.arrowRight, enter = LogicalKeyboardKey.enter, escape = LogicalKeyboardKey.escape;

void main() {
  setUp(() { Fake.clear(); plans = Plans(); });
  void desk(String name, Future<void> Function(WidgetTester, Full) run, {Size size = computer}) => testWidgets(name, (t) async {
    debugDefaultTargetPlatformOverride = size == phone ? TargetPlatform.iOS : TargetPlatform.linux;
    final l = Full();
    try { await app(t, const Shell(start: 1), size: size, lib: l); await run(t, l); } finally { debugDefaultTargetPlatformOverride = null; }
  });

  desk('arrows go through groups, channels and programmes, and Enter plays', (t, l) async {
    expect((level(t), here(t)), (1, 'Pitch One'));
    await keys(t, [down]);
    expect([here(t), ...Fake.log], ['Seaside', 'open http://c3']); // looking is not watching
    await keys(t, [up, right]);
    expect(level(t), 2);
    await keys(t, [right, right]);
    final later = rows(t).time;
    expect(later.isAfter(l.now), true);
    await keys(t, [left, left, left]);
    expect(level(t), 1); // from what is on now, the way back
    await keys(t, [left]);
    expect(level(t), 0);
    await keys(t, [down, down, down, down]); // News, Sports, Movies, Kids
    expect(names(t), ['Little Kite']);
    await keys(t, [right]);
    expect((level(t), here(t)), (1, 'Little Kite'));
    await keys(t, [enter]);
    expect(Fake.log.last, 'open http://c7');
    expect(find.byType(PlayerScreen), findsNothing);
    await keys(t, [enter]);
    expect(find.byType(PlayerScreen), findsOneWidget);
    expect((Fake.log.length, Fake.most), (3, 1));
  });

  desk('Escape goes back a level, digits and page keys change the channel, Backspace the one before', (t, l) async {
    await keys(t, [right, escape]);
    expect(level(t), 1);
    await keys(t, [LogicalKeyboardKey.pageDown]);
    expect(Fake.log.last, 'open http://c10');
    await keys(t, [LogicalKeyboardKey.pageUp, LogicalKeyboardKey.pageUp]);
    expect(Fake.log.last, 'open http://c2');
    await keys(t, [LogicalKeyboardKey.digit1]);
    expect(find.text('Harbour News'), findsWidgets);
    await t.sendKeyEvent(LogicalKeyboardKey.digit0);
    await t.pump(const Duration(milliseconds: 1400));
    await settle(t);
    expect((Fake.log.last, here(t)), ('open http://c10', 'Seaside'));
    await keys(t, [LogicalKeyboardKey.backspace]);
    expect(Fake.log.last, 'open http://c2');
    await keys(t, [LogicalKeyboardKey.digit7, LogicalKeyboardKey.digit7]);
    await t.pump(const Duration(milliseconds: 1400));
    await t.pump();
    expect(find.text('No channel 77'), findsOneWidget);
    await t.pump(const Duration(seconds: 6));
    expect(Fake.most, 1);
  });

  desk('smaller groups and the service’s categories open inside the groups', (t, l) async {
    await t.tap(label('All channels, choose a group'));
    await settle(t);
    expect(level(t), 0);
    await t.tap(label('Sports'));
    await settle(t);
    expect(find.text('All sports'), findsOneWidget);
    await t.tap(label('Court, 1 channels'));
    await settle(t);
    expect([level(t), ...names(t)], [1, 'Court Two']);
    expect(label('Court, choose a group'), findsOneWidget);
    await keys(t, [left]);
    await t.tap(label('Categories'));
    await settle(t);
    await t.ensureVisible(label(RegExp('^French, Kids')));
    await settle(t);
    await t.tap(label(RegExp('^French, Kids')));
    await settle(t);
    expect(names(t), ['Little Kite']);
  });

  desk('a language leaves its channels in every group and in the search, and is remembered', (t, l) async {
    await t.tap(label('French, 2 channels'));
    await settle(t);
    expect([...names(t), l.region], ['Atlas Docs', 'Little Kite', 'French']);
    await t.tap(label('Search channels and programmes'));
    await settle(t);
    await t.enterText(find.byType(EditableText), 'a');
    await settle(t);
    expect(t.widgetList<ChannelRow>(find.byType(ChannelRow)).map((r) => r.channel.region).toSet(), {'French'});
    await t.ensureVisible(label('All languages'));
    await settle(t);
    await t.tap(label('All languages'));
    await settle(t);
    expect(t.widgetList<ChannelRow>(find.byType(ChannelRow)).length, greaterThan(2));
  });

  desk('right click: favourites, a reminder, and earlier programmes', (t, l) async {
    await t.tap(label(RegExp('^Seaside, ')), buttons: kSecondaryButton);
    await settle(t);
    await t.tap(label('Add to favourites').last);
    await settle(t);
    expect(l.saved('c10'), true);
    await keys(t, [right, right]);
    await t.sendKeyEvent(LogicalKeyboardKey.contextMenu);
    await settle(t);
    await t.tap(label('Remind me'));
    await settle(t);
    expect(plans.all.single.record, false);
    expect(label('Record'), findsNothing); // nowhere to keep it here
    await t.tap(label(RegExp('^Pitch One, (?!full)')).first, buttons: kSecondaryButton);
    await settle(t);
    await t.tap(label('Earlier programmes'));
    await settle(t);
    expect(rows(t).time.isBefore(l.now), true);
    await keys(t, [enter]);
    expect(Fake.log.last, 'open replay/c3');
    plans.all.clear(); plans.dispose(); plans = Plans();
  });

  desk('several channels are kept by name, and open again all at once', (t, l) async {
    await t.tap(label(RegExp('^Pitch One, (?!full)')).first, buttons: kSecondaryButton); await settle(t);
    await t.tap(label('Watch 2 or 4 channels')); await settle(t, 10);
    expect(label('Keep this view'), findsNothing, reason: 'one channel is no view');
    await t.tap(label('Add a channel').first); await settle(t); await t.tap(label('Kino Classics')); await settle(t);
    await t.tap(label('Keep this view')); await settle(t);
    await t.enterText(find.byType(EditableText).last, 'Saturday'); await t.tap(find.text('Save')); await settle(t, 8);
    expect(label('Keep this view'), findsNothing);
    expect(l.made.last.$3, ['c3', 'c6']); expect((l.made.last.$2, isView(l.made.last.$1)), ('Saturday', true));
    await keys(t, [escape]); await settle(t, 12);
    expect(find.byType(MultiScreen), findsNothing);
    await keys(t, [left]); await settle(t, 6);
    await t.tap(label(RegExp('^Saturday')).first); await settle(t, 12);
    expect((find.byType(MultiScreen).evaluate().length, label(RegExp('^Pitch One, with sound')).evaluate().length, label('Kino Classics').evaluate().length, label('Keep this view').evaluate().length), (1, 1, 1, 0));
    await keys(t, [escape]); await settle(t, 12);
  });

  desk('two channels where the service allows two; one connection each, all closed before the page goes on', (t, l) async {
    l.screensThere = 2;
    Fake.slow = const Duration(milliseconds: 120);
    await t.tap(label(RegExp('^Pitch One, (?!full)')).first, buttons: kSecondaryButton);
    await settle(t);
    await t.tap(label('Watch 2 channels'));
    await settle(t, 10);
    expect(find.byType(MultiScreen), findsOneWidget);
    expect(Fake.open_, 1);
    await t.tap(label('Add a channel'));
    await settle(t);
    await t.tap(label('Kino Classics'));
    await settle(t);
    expect((Fake.open_, Fake.all.reversed.take(2).where((e) => e.volume > 0).length), (2, 1));
    await keys(t, [escape]);
    await settle(t, 12);
    expect(find.byType(MultiScreen), findsNothing);
    expect((Fake.open_, deck.playing?.channel?.id, Fake.most), (1, 'c3', 2));
    l.screensThere = 1;
    await t.tap(label(RegExp('^Pitch One, (?!full)')).first, buttons: kSecondaryButton);
    await settle(t);
    expect(label(RegExp('^Watch 2')), findsNothing);
    Fake.slow = Duration.zero;
  });

  testWidgets('a reminder shows a card, and Watch goes to the channel', (t) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    await app(t, const Shell(start: 0), size: phone);
    final c = Full().samples[4];
    plans.word.value = Plan(id: 1, record: false, channel: c, title: 'The General', start: DateTime(2026, 12, 28, 21), stop: DateTime(2026, 12, 28, 22));
    await settle(t);
    expect(find.text('The General starts at 21:00'), findsOneWidget, reason: 'somebody pressed the notification, ten minutes before');
    plans.word.value = Plan(id: 1, record: false, channel: c, title: 'The General', start: DateTime(2026, 12, 28, 20, 45), stop: DateTime(2026, 12, 28, 22));
    await settle(t);
    expect(find.text('The General is starting'), findsOneWidget);
    await t.tap(find.descendant(of: find.byType(LiveCard), matching: label('Watch')));
    await settle(t);
    expect([find.byType(PlayerScreen).evaluate().length, ...Fake.log], [1, 'open http://c6']);
    await dark(t);
    debugDefaultTargetPlatformOverride = null;
  });

  desk('a window drawn smaller and larger again keeps the channel and the connection', (t, l) async {
    await keys(t, [right]);
    for (final s in const [phone, computer, upright, flat, computer]) { t.view.physicalSize = s; await settle(t); expect(t.takeException(), null); }
    expect((level(t), here(t), Fake.log.length), (2, 'Pitch One', 1));
  });
}
