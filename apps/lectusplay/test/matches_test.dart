import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart' hide Fake;
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/icons.dart';
import 'package:lectusplay/live_data.dart';
import 'package:lectusplay/record.dart';
import 'package:lectusplay/screens/matches.dart';
import 'package:lectusplay/screens/live.dart' show LiveScreen;
import 'package:lectusplay/shell.dart';
import 'package:lectusplay/sport_art.dart';

import 'look.dart';
import 'watch_test.dart' show Fake, Full, label;

void main() {
  setUp(() { Fake.clear(); plans = Plans(); });
  tearDown(() => plans = Plans());

  test('a team is the same with and without FC', () {
    expect(teamKey('Harbour City FC'), teamKey('harbour city'));
    expect(teamKey('The United'), isNot(teamKey('The Club')));
    expect(const Game('Harbour City FC', 'Vale').has(['harbour city']), isTrue);
    expect(teamLetters('Saint-Alba'), 'SA');
    expect(teamLetters('Vale'), 'VA');
  });

  test('a reminder for each match of a followed team, once', () async {
    final lib = Demo(at: DateTime(2026, 12, 28, 20, 59))..follow('Harbour City', true);
    plans = Plans(lib: lib);
    await tellTeams(lib);
    expect([for (final p in plans.all) p.title], ['Calder v Harbour City']);
    plans.all.clear();
    await tellTeams(lib);
    expect(plans.all, isEmpty, reason: 'whoever took it back does not get it again');
  });

  for (final (n, s) in sizes) {
    testWidgets('sport, $n', (t) => look(t, '${n}Sport', s, home: const MatchesScreen()));
    testWidgets('teams, $n', (t) => look(t, '${n}Teams', s, home: const TeamsScreen()));
    testWidgets('a match, $n', (t) => look(t, '${n}Match', s, home: const MatchesScreen(), then: () async { await t.tap(label(RegExp('^Harbour City v Northgate')).first); }));
  }

  testWidgets('a kind, and a team that is followed', (t) async {
    final lib = Demo(at: DateTime(2026, 12, 28, 20, 59))..follow('Harbour City', true);
    await look(t, 'SportKind', computer, library: lib, home: const MatchesScreen(), then: () async { await t.tap(label('Basketball')); });
    expect(label(RegExp('^Lakeside v Eastferry')), findsOneWidget);
    expect(label(RegExp('^Harbour City v')), findsNothing);
    await t.tap(label(RegExp('^Lakeside v Eastferry')));
    await t.pumpAndSettle();
    await t.tap(label('Follow Lakeside'));
    await t.pumpAndSettle();
    expect(lib.teams, ['Harbour City', 'Lakeside']);
    expect(label('Don’t follow Lakeside'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
    plans.dispose();
  });

  testWidgets('a team is typed', (t) async {
    final lib = Demo(at: DateTime(2026, 12, 28, 20, 59))..follow('Harbour City', true);
    await look(t, 'TeamsTyped', phone, library: lib, home: const TeamsScreen(), then: () async { await t.enterText(find.byType(EditableText), 'val'); });
    await t.tap(label('Follow Vale'));
    await t.pump();
    expect(lib.teams, contains('Vale'));
    await t.pumpWidget(const SizedBox());
    plans.dispose();
  });

  testWidgets('Sport is on Home', (t) async {
    await look(t, 'HomeSport', computer, library: Full()..follow('Harbour City', true), home: const Shell(), then: () async { for (var i = 0; i < 16 && label(RegExp('^Harbour City v Northgate')).evaluate().isEmpty; i++) { await t.sendKeyEvent(LogicalKeyboardKey.arrowDown); for (var n = 0; n < 4; n++) { await t.pump(const Duration(milliseconds: 200)); } } });
    expect(label(RegExp('^Harbour City v Northgate')), findsWidgets);
    await t.pumpWidget(const SizedBox());
    plans.dispose();
  });
  testWidgets('Live TV opens with what is live', (t) async {
    final lp = Platform.environment['STUDIO'];      // to look at the pictures
    if (lp != null) sportArt.told.addAll({'Harbour City v Northgate': SportLook(one: 0xFF123A7A, two: 0xFF8A6611), 'Redmoor v Saint Alba': SportLook(one: 0xFF6D1020, two: 0xFF124A33), 'Lakeside v Eastferry': SportLook(one: 0xFF3F1D72, two: 0xFF8A3C16)});
    addTearDown(sportArt.told.clear);
    if (lp != null) await look(t, 'longLiveFront', const Size(1280, 1500), library: Demo(at: DateTime(2026, 12, 28, 20, 59))..choose('livefirst', 'true'), home: const Shell(start: 1), then: () async { for (var i = 0; i < 12; i++) { await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 150))); await t.pump(const Duration(milliseconds: 100)); } });
    for (final (n, s) in const [('phone', phone), ('computer', computer)]) {
      final lib = Demo(at: DateTime(2026, 12, 28, 20, 59))..choose('livefirst', 'true');
      await look(t, '${n}LiveFront', s, library: lib, home: const Shell(start: 1), then: () async { for (var i = 0; i < (lp == null ? 0 : 12); i++) { await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 150))); await t.pump(const Duration(milliseconds: 100)); } });
      expect(label('Watch'), findsOneWidget);
      expect(find.text('LIVE'), findsWidgets);
      expect(label(RegExp('^Harbour City v Northgate')), findsWidgets);
      await t.tap(label('All channels'));
      await t.pumpAndSettle();
      expect(find.byType(MatchesScreen), findsNothing);
      expect(find.byType(LiveScreen), findsOneWidget);
      // And back, by the arrow.
      await t.tap(label('Live events'));
      await t.pump(const Duration(milliseconds: 500));
      expect(find.byType(MatchesScreen), findsOneWidget);
      for (var i = 0; i < 5; i++) { await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 20))); await t.pump(const Duration(milliseconds: 100)); }
      await t.tap(label('Football').first);
      await t.pump(const Duration(milliseconds: 300));
      expect(label(RegExp('^Lakeside v Eastferry')), findsNothing);
      expect(label(RegExp('^Redmoor v Saint Alba')), findsWidgets);
      await t.pumpWidget(const SizedBox());
    }
  });

  test('a colour that white words stand on, and a symbol for every sport', () {
    expect([SportArt.tone('#FFFFFF'), SportArt.tone(null), SportArt.tone('#123A7A') != null], [null, null, true]);
    for (final m in const ['Racing', 'Fighting', 'Tennis', 'Golf', 'Cycling', 'Something new', '']) { expect(icons[SportArt.symbol(m)], isNotNull); }
  });
  test('what the apps carry names no badge and no photo', () {
    expect(File('assets/sport/teams.json').readAsStringSync(), isNot(matches(RegExp(r'http|\.png|\.jpg|logo'))));
  });

  test('the guide and the name of a channel tell of the same match', () {
    final at = DateTime(2026, 12, 28, 20), later = at.add(const Duration(days: 1));
    final l = once([const Game('Harbour City', 'Northgate FC'), Game('Northgate', 'Harbour City', sport: 'Football', start: at), Game('Northgate', 'Harbour City', start: later), Game('Northgate', 'Redmoor', start: at), Game('Harbour Grand Prix', '', start: at)], at);
    expect([for (final m in l) (m.name, m.start)], [('Northgate v Harbour City', at), ('Northgate v Harbour City', later), ('Northgate v Redmoor', at), ('Harbour Grand Prix', at)]);
  });
  test('a channel that is there for one event has a short name', () => expect(eventChannel('LIVE EVENT 2 UFC 6/8PM Hale v Brook'), 'LIVE EVENT 2'));

  testWidgets('Sport is a door in Live TV', (t) async {
    await look(t, 'LiveSport', computer, library: Full()..follow('Harbour City', true), home: const Shell(key: ValueKey('live'), start: 1), then: () async { await t.tap(label('All channels, choose a group')); await t.pump(const Duration(milliseconds: 400)); await t.tap(label('Sport today')); });
    expect(find.byType(MatchesScreen), findsOneWidget);
    await t.pumpWidget(const SizedBox());
    plans.dispose();
  });
}
