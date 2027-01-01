import 'package:flutter/gestures.dart' show kSecondaryButton;
import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart' hide Fake;
import 'package:lectusplay/channels.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/parts.dart';
import 'package:lectusplay/screens/channel_page.dart';
import 'package:lectusplay/screens/channel_own.dart';
import 'package:lectusplay/screens/live.dart';
import 'package:lectusplay/screens/live_groups.dart';
import 'package:lectusplay/screens/live_rows.dart';
import 'package:lectusplay/screens/own_groups.dart';
import 'package:lectusplay/screens/pin.dart';
import 'package:lectusplay/screens/player.dart';
import 'package:lectusplay/screens/service_groups.dart';
import 'package:lectusplay/screens/settings.dart';
import 'package:lectusplay/shell.dart';

import 'look.dart';
import 'watch_test.dart' show Fake, Full, app, label, settle;

/// A house with a PIN.
class Locked extends Full {
  String? pin;
  bool open_ = false;
  @override
  bool get hasPin => pin != null;
  @override
  bool get unlocked => open_;
  @override
  void setPin(String? digits) { pin = digits; open_ = true; }
  @override
  bool unlock(String digits) => open_ = digits == pin;
}

/// Two groups, a hidden channel and a hidden category, and one channel that everybody sees with another name and guide.
Full made() => Full()
  ..made.addAll([('g1', 'Sport with dad', ['c5', 'c3']), ('g2', 'Mornings', ['c1', 'c2', 'c8'])])
  ..gone.add('c9')
  ..goneGroups.add('Kids')
  ..words.addAll({'c6': (name: 'Old films', guide: 'c8', shift: 60)});

/// Scrolls the channels until this one is there: the list begins at the one that plays.
Future<void> seek(WidgetTester t, String name) async {
  final f = label(RegExp('^$name,(?! full)'));
  for (final by in const [120.0, -120.0]) { for (var i = 0; i < 8 && f.hitTestable().evaluate().isEmpty; i++) { await t.drag(find.byType(ListView).last, Offset(0, by)); await settle(t, 2); } }
}
Future<void> press(WidgetTester t, String name) async { await t.ensureVisible(label(name).last); await t.pump(); await t.tap(label(name).last); await settle(t, 8); }
Future<void> hold(WidgetTester t, String name) async { await seek(t, name); await t.longPress(label(RegExp('^$name,(?! full)'))); await settle(t, 8); }

void main() {
  setUp(Fake.clear);

  group('pictures', () {
    setUp(() => Engine.make = StillEngine.new);
    for (final (n, s) in sizes) {
      testWidgets('groups, $n', (t) => look(t, 'OwnPlaces-$n', s, library: made(), home: const Shell(start: 1), then: () async { await t.tap(label(RegExp('choose a group'))); }));
      testWidgets('a channel held, $n', (t) => look(t, 'OwnHold-$n', s, library: made(), home: const Shell(start: 1), then: () async { await hold(t, 'Court Two'); }));
      testWidgets('just hidden, $n', (t) => look(t, 'OwnGone-$n', s, library: made(), home: const Shell(start: 1), then: () async {
        await hold(t, 'Court Two'); await press(t, 'Hide'); }));
      testWidgets('your groups, $n', (t) => look(t, 'OwnGroups-$n', s, library: made(), home: const OwnGroupsScreen()));
      testWidgets('a group, $n', (t) => look(t, 'OwnGroup-$n', s, library: made(), home: const OwnGroupScreen('g1')));
      testWidgets('hidden, $n', (t) => look(t, 'OwnHidden-$n', s, library: made(), home: const HiddenScreen()));
      testWidgets('guide, $n', (t) => look(t, 'OwnGuide-$n', s, library: made(), home: const Shell(start: 1), then: () async {
        await hold(t, 'Pitch One'); await press(t, 'Guide'); }));
      testWidgets('times, $n', (t) => look(t, 'OwnTimes-$n', s, library: made(), home: const Shell(start: 1), then: () async {
        await hold(t, 'Pitch One'); await press(t, 'Times of the guide'); await t.tap(label('Half an hour later')); await settle(t, 8); }));
      testWidgets('settings, $n', (t) => look(t, 'OwnSettings-$n', s, library: made(), home: const SettingsScreen(page: 'channels')));
    }
    testWidgets('in a group, phone', (t) => look(t, 'OwnInGroup', phone, library: made(), home: const Shell(start: 1), then: () async {
      await hold(t, 'Court Two'); await press(t, 'In a group'); }));
    for (final (n, s) in [('phone', phone), ('computer', computer)]) { testWidgets('louder, $n', (t) => look(t, 'OwnLoud-$n', s, library: made(), home: const Shell(start: 1), then: () async {
      await hold(t, 'Pitch One'); await press(t, 'Louder or quieter'); for (var i = 0; i < 3; i++) { await t.tap(label('Sound, more')); await settle(t, 2); } })); }
    for (final (n, s) in [('phone', phone), ('computer', computer)]) { testWidgets('groups of the service, $n', (t) => look(t, 'OwnService-$n', s, library: made()..choose('groupsnames', '{"Sports":"Games"}')..choose('groupsoff', 'News'), home: const GroupsScreen())); }
    testWidgets('another name, phone', (t) => look(t, 'OwnName', phone, library: made(), home: const Shell(start: 1), then: () async {
      await hold(t, 'Court Two'); await press(t, 'Another name'); }));
    testWidgets('the order of a group, phone', (t) => look(t, 'OwnOrder', phone, library: made(), home: const OwnGroupScreen('g2'), then: () async => t.tap(label('Order of the channels'))));
  });

  testWidgets('hiding is done at once, its row brings it back until one moves on', (t) async {
    final l = await app(t, const Shell(start: 1), size: phone);
    await hold(t, 'Court Two');
    await press(t, 'Hide');
    expect(l.gone, {'c5'});
    expect(label('Court Two is hidden, undo'), findsOneWidget);
    await t.tap(label('Court Two is hidden, undo')); await settle(t);
    expect([l.gone.isEmpty, label('Court Two is hidden, undo').evaluate().isEmpty, label(RegExp('^Court Two,')).evaluate().length], [true, true, 1]);
    await hold(t, 'Court Two');
    await press(t, 'Hide');
    await seek(t, 'Northline'); await t.tap(label(RegExp('^Northline,'))); await settle(t);
    expect([label(RegExp('^Court Two')).evaluate().isEmpty, l.gone], [true, {'c5'}]);
    // It waits at the end of the groups.
    await t.tap(label(RegExp('choose a group'))); await settle(t, 8);
    await t.dragUntilVisible(label('Hidden, 1'), find.byType(PlaceList), const Offset(0, -80)); await settle(t);
    await t.tap(label('Hidden, 1')); await settle(t, 8);
    await t.tap(label('Show Court Two again')); await settle(t);
    expect([l.gone.isEmpty, find.text('You see all channels.').evaluate().length], [true, 1]);
  });

  testWidgets('groups of one’s own: made from a channel, ticked, named, ordered and removed', (t) async {
    final l = await app(t, const Shell(start: 1), size: phone);
    await hold(t, 'Court Two');
    await press(t, 'In a group');
    await t.tap(label('New group')); await settle(t, 8);
    await t.tap(find.text('Save')); await settle(t);
    expect(find.text('Give it a name.'), findsOneWidget);
    await t.enterText(find.byType(EditableText), 'Sport with dad'); await t.tap(find.text('Save')); await settle(t, 8);
    expect([for (final g in l.made) (g.$2, g.$3)].toString(), [('Sport with dad', ['c5'])].toString());
    await t.tap(label('Sport with dad')); await settle(t);
    expect(l.made.single.$3, isEmpty);
    await t.tapAt(const Offset(200, 60)); await settle(t, 8);
    await t.tap(label(RegExp('choose a group'))); await settle(t, 8);
    await t.longPress(label('Sport with dad')); await settle(t, 10);
    for (final n in ['Pitch One', 'Northline', 'Harbour News']) { await t.tap(label(RegExp('^$n')).last); await settle(t, 2); }
    expect(l.made.single.$3, ['c3', 'c2', 'c1']);
    await t.enterText(find.byType(EditableText), 'pitch'); await settle(t);
    expect(find.byType(ChannelLine), findsOneWidget);
    await t.tap(label('Order of the channels')); await settle(t);
    // With the keyboard: picked up, moved, put down.
    final grip = label('Move Harbour News');
    await t.tap(grip); await settle(t, 2);
    expect(label('Put Harbour News down'), findsOneWidget);
    Focus.of(t.element(find.descendant(of: grip.evaluate().isEmpty ? label('Put Harbour News down') : grip, matching: find.byType(SizedBox)).first)).requestFocus(); await t.pump();
    await t.sendKeyEvent(LogicalKeyboardKey.arrowUp); await settle(t, 2);
    await t.sendKeyEvent(LogicalKeyboardKey.arrowUp); await settle(t, 2);
    expect(l.made.single.$3, ['c1', 'c3', 'c2']);
    await t.sendKeyEvent(LogicalKeyboardKey.escape); await settle(t, 2);
    expect(label('Move Harbour News'), findsOneWidget);
    // And with a screen reader.
    t.semantics.customAction(find.semantics.byLabel('Move Northline'), const CustomSemanticsAction(label: 'Move up'));
    await settle(t);
    expect(l.made.single.$3, ['c1', 'c2', 'c3']);
    await t.tap(label('Another name for Sport with dad')); await settle(t, 8);
    await t.enterText(find.byType(EditableText).last, 'Sundays'); await t.tap(find.text('Save')); await settle(t, 8);
    expect((l.made.single.$2, l.made.single.$3.length), ('Sundays', 3));
    await t.tap(label('Remove Sundays')); await settle(t, 8);
    await t.tap(find.text('Remove')); await settle(t, 10);
    expect([l.made.isEmpty, find.byType(OwnGroupScreen).evaluate().isEmpty], [true, true]);
  });

  testWidgets('a group is opened like the others, and is gone when somebody removes it', (t) async {
    final l = await app(t, const Shell(start: 1), size: phone, lib: made());
    await t.tap(label(RegExp('choose a group'))); await settle(t, 8);
    await t.tap(label('Sport with dad')); await settle(t, 8);
    expect(label(RegExp('^Court Two,|^Pitch One,')).evaluate().length, greaterThanOrEqualTo(2));
    await l.putGroup('g1', 'Sport', ['c5']); await settle(t);
    expect([label('Sport, choose a group').evaluate().length, label(RegExp('^Pitch One,(?! full)')).evaluate().length], [1, 0]);
    await l.removeGroup('g1'); await settle(t);
    expect(label('All channels, choose a group'), findsOneWidget);
  });

  testWidgets('louder is heard at once and kept, and so is when earlier programmes start', (t) async {
    final l = await app(t, const Shell(start: 1), size: phone), c = l.samples.firstWhere((c) => c.name == 'Pitch One');
    await hold(t, 'Pitch One');
    await press(t, 'Louder or quieter');
    for (var i = 0; i < 9; i++) { await t.tap(label('Sound, more')); await t.pump(); }
    expect((deck.engine?.gain, find.text('+12 dB').evaluate().length, l.tuned[c.id]), (12, 1, null), reason: 'no further than 12');
    await settle(t, 8);
    expect(l.tuned[c.id], (12, 0));
    await press(t, 'As it comes');
    expect((deck.engine?.gain, find.text('As it comes').evaluate().length), (0, 1));
    await t.tap(label('Sound, less')); await t.pump();
    await t.tapAt(const Offset(200, 40)); await settle(t, 8);
    expect(l.tuned[c.id], (-2, 0), reason: 'what was on its way when the panel was left');
    await hold(t, 'Pitch One');
    await press(t, 'When earlier programmes start');
    await t.tap(label('Start, more')); await t.pump(); await t.tap(label('Start, more')); await settle(t, 8);
    expect((find.text('2 minutes later').evaluate().length, l.tuned[c.id]), (1, (-2, 2)));
    expect((await l.open(channel: c)).gain, -2);
  });

  testWidgets('the groups of the service stand as this person puts them', (t) async {
    final l = await app(t, const Shell(start: 1), size: phone);
    expect(groupsInOrder(l), l.groups('live'));
    l.choose('groups', 'Kids\nSports\nGone\nNews');
    expect(groupsInOrder(l).take(3), ['Favourites', 'All channels', 'Kids']);
    expect({...groupsInOrder(l)}, {...l.groups('live')}, reason: 'none gets lost, and one that is gone is not shown');
  });
  testWidgets('the page of it: moved, hidden, and back as it was', (t) async {
    final l = await app(t, const GroupsScreen());
    t.semantics.customAction(find.semantics.byLabel('Move Sports'), const CustomSemanticsAction(label: 'Move up')); await settle(t, 4);
    expect(groupsInOrder(l)[2], 'Sports');
    await press(t, 'Hide Kids');
    expect(groupsInOrder(l), isNot(contains('Kids')));
    await press(t, 'Show Kids');
    expect(groupsInOrder(l), contains('Kids'));
    await press(t, 'Name of Kids');
    await t.enterText(find.byType(EditableText), 'Sports'); await t.tap(find.text('Save')); await settle(t, 8);
    expect(groupsInOrder(l).where((g) => g == 'Kids' || g == 'Sports'), ['Sports'], reason: 'two with one name are one');
    final both = {for (final g in const ['Kids', 'Sports']) for (final c in await l.channels(group: g)) c.id};
    expect({for (final c in await channelsIn(l, 'Sports')) c.id}, both);
    final places = Places(l); addTearDown(places.dispose); await places.load();
    expect({for (final c in await places.all.firstWhere((p) => p.name == 'Sports').channels(l)) c.id}, both);
    await press(t, 'As the service has them');
    expect(groupsInOrder(l), l.groups('live'));
  });
  testWidgets('the categories of the service: another name, two in one, moved and hidden', (t) async {
    final l = await app(t, const GroupsScreen(inside: true)), all = [for (final c in await l.categories()) c.name];
    Future<List<String>> shown() async { final p = Places(l); await p.load(); p.turn(Place.categories); final r = [for (final x in p.all) if (x.inside != null) x.name]; p.dispose(); return r; }
    expect(await shown(), all);
    for (final g in all.take(2)) { await press(t, 'Name of $g'); await t.enterText(find.byType(EditableText), 'Mine'); await t.tap(find.text('Save')); await settle(t, 8); }
    expect(await shown(), ['Mine', ...all.skip(2)]);
    final p = Places(l); addTearDown(p.dispose); await p.load(); p.turn(Place.categories);
    final mine = p.all.firstWhere((x) => x.name == 'Mine'), n = {for (final c in await l.categories()) c.name: c.count};
    expect([(await mine.channels(l)).length, mine.count], [n[all[0]]! + n[all[1]]!, n[all[0]]! + n[all[1]]!]);
    await press(t, 'Hide ${all[2]}');
    expect(l.goneGroups, contains(all[2]));
    await press(t, 'As the service has them');
    expect((await shown()).first, all.first);
  });

  testWidgets('another name and the times are for everybody, and only an admin has them', (t) async {
    final l = await app(t, const Shell(start: 1), size: phone);
    await hold(t, 'Court Two');
    await press(t, 'Another name');
    expect(find.text('The service says UK: COURT TWO HD'), findsOneWidget);
    await t.enterText(find.byType(EditableText), 'Tennis'); await t.tap(find.text('Save')); await settle(t, 8);
    await seek(t, 'Tennis');
    expect(label(RegExp('^Tennis,')), findsOneWidget);
    await hold(t, 'Tennis');
    await press(t, 'Times of the guide');
    await t.tap(label('Half an hour later')); await t.pump(); await t.tap(label('Half an hour later')); await settle(t, 10);
    expect((find.text('1 hour later').evaluate().length, l.words['c5']), (1, (name: 'Tennis', guide: null, shift: 60)));
    await t.tap(label('Half an hour earlier')); await t.pump();
    await t.tap(label('Back')); await settle(t, 10);
    expect(l.words['c5']!.shift, 30, reason: 'what was on its way when the page was left');
    // Somebody without these rights has only their own.
    l.become(l.savePerson(const Person(id: '', name: 'Mia'))!.id); await settle(t, 8);
    await hold(t, 'Northline');
    expect([label('Hide').evaluate().length, label('Another name').evaluate().length], [1, 0]);
  });

  testWidgets('the guide is chosen by what is on, found by its name, or taken away', (t) async {
    final l = await app(t, const Shell(start: 1), size: computer);
    await t.tap(label(RegExp('^Court Two,')).first, buttons: kSecondaryButton); await settle(t, 8);
    await t.tap(label('Guide').last); await settle(t, 12);
    expect(find.byType(ChannelPage), findsOneWidget);
    await t.tap(label(RegExp('^Northline,')).last); await settle(t, 8);
    expect(l.words['c5']!.guide, 'c2');
    await t.tap(label('Search a guide').first); await settle(t);
    await t.enterText(find.byType(EditableText), 'atlas'); await settle(t, 8);
    await t.tap(label(RegExp('^Atlas Docs')).last); await settle(t, 8);
    expect(l.words['c5']!.guide, 'c8');
    await t.tap(label('Close the search')); await settle(t, 8);
    await t.tap(label('No guide')); await settle(t, 8);
    expect([l.words['c5']!.guide, find.text('This channel has no programme times.').evaluate().length], ['', 1]);
    await t.tap(label('As the service says')); await settle(t, 8);
    expect(l.words, isEmpty);
  });

  testWidgets('a hidden channel plays from its page, and the page asks for the PIN when told to', (t) async {
    final l = Locked()..gone.add('c9');
    await app(t, const HiddenScreen(), size: phone, lib: l);
    await t.tap(label(RegExp('^Ask for the PIN'))); await settle(t, 8);
    for (var i = 0; i < 2; i++) { for (final d in '2468'.split('')) { await t.tap(find.text(d).last); await settle(t, 2); } await settle(t, 6); }
    expect((l.pin, l.choice('hiddenpin', ''), hiddenLocked(l)), ('2468', '1', true));
    final row = find.byType(ChannelLine).first;
    await t.tap(find.descendant(of: row, matching: find.byType(Press)).first); await settle(t, 8);
    expect(find.byType(PlayerScreen), findsOneWidget);
    await t.pumpWidget(const SizedBox()); await settle(t, 20);
    l.open_ = false;
    await app(t, const Shell(start: 1), size: phone, lib: l);
    await t.tap(label(RegExp('choose a group'))); await settle(t, 8);
    final to = label(RegExp('^Hidden, ')); await t.dragUntilVisible(to, find.byType(ListView).last, const Offset(0, -80)); await settle(t); await t.tap(to.last); await settle(t, 8);
    expect((find.byType(HiddenScreen).evaluate().length, find.byType(PinPage).evaluate().length), (0, 1));
    for (final d in '2468'.split('')) { await t.tap(find.text(d).last); await settle(t, 2); }
    await settle(t, 10);
    expect(find.byType(HiddenScreen), findsOneWidget);
    await t.pumpWidget(const SizedBox()); await settle(t, 20);
  });

  testWidgets('the last channel plays at once when it is what the app starts with', (t) async {
    LiveScreen.begun = false;
    final l = Full()..choose('startwith', 'channel');
    l.last.add((await l.channels())[3]);
    await app(t, const Shell(start: 1), size: phone, lib: l); await settle(t, 12);
    expect((find.byType(PlayerScreen).evaluate().length, deck.playing?.channel?.id), (1, l.last.first.id));
    await t.pumpWidget(const SizedBox()); await settle(t, 20);
  });

  testWidgets('the keyboard goes through the groups and brings a hidden channel back', (t) async {
    final l = await app(t, const Shell(start: 1), size: computer, lib: made()..gone.clear());
    Future<void> key(LogicalKeyboardKey k) async { await t.sendKeyEvent(k); await settle(t, 4); }
    await key(LogicalKeyboardKey.arrowDown);
    final row = t.widget<LiveRows>(find.byType(LiveRows)), c = row.channels[row.row];
    await key(LogicalKeyboardKey.contextMenu); await settle(t, 6);
    await t.tap(label('Hide')); await settle(t, 8);
    expect(l.gone, {c.id});
    await key(LogicalKeyboardKey.enter);
    expect(l.gone, isEmpty);
    await key(LogicalKeyboardKey.arrowLeft);
    final list = t.widget<PlaceList>(find.byType(PlaceList));
    expect([for (final p in list.places.all.take(5)) p.name], ['Favourites', 'Sport with dad', 'Mornings', 'New group', 'All channels']);
    for (var i = 0; i < 3; i++) { await key(LogicalKeyboardKey.arrowUp); }
    await key(LogicalKeyboardKey.enter); await settle(t, 8);
    expect(t.widget<LiveRows>(find.byType(LiveRows)).channels.length, 2);
  });

  test('how far the times are moved, in words', () => expect([shiftWords(60), shiftWords(-30), shiftWords(150), shiftWords(0)], ['1 hour later', '30 minutes earlier', '2 hours 30 minutes later', 'As the guide says']));
}
