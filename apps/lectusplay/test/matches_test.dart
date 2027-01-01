import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart' hide Fake;
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/live_data.dart';
import 'package:lectusplay/record.dart';
import 'package:lectusplay/screens/matches.dart';
import 'package:lectusplay/screens/live.dart' show LiveScreen;
import 'package:lectusplay/shell.dart';
import 'package:lectusplay/scores.dart';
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
    final lp = Platform.environment['STUDIO'];      // the made-up badges and pictures of docs/pictures/studio.py, to look at
    String at(String x) => lp == null ? '' : 'file:$lp/$x';
    if (lp != null) sportArt.told.addAll({'Harbour City v Northgate': SportLook(home: at('badge-harbour.png'), away: at('badge-northgate.png'), back: at('pitch-wide.jpg'), one: 0xFF123A7A, two: 0xFF8A6611), 'Redmoor v Saint Alba': SportLook(home: at('badge-redmoor.png'), away: at('badge-saintalba.png'), one: 0xFF6D1020, two: 0xFF124A33), 'Lakeside v Eastferry': SportLook(home: at('badge-lakeside.png'), away: at('badge-eastferry.png'), one: 0xFF3F1D72, two: 0xFF8A3C16), 'Harbour Grand Prix': SportLook(back: at('race-wide.jpg'))});
    addTearDown(sportArt.told.clear);
    // How they stand, as the scoreboard says it.
    scores.told.addAll({'Harbour City v Northgate': const Score(state: 'in', minute: "67'", league: 'Premier Division', home: '2', away: '1'), 'Redmoor v Saint Alba': const Score(state: 'in', minute: "21'", league: 'League', home: '0', away: '0')});
    addTearDown(scores.told.clear);
    if (lp != null) await look(t, 'longLiveFront', const Size(1280, 1500), library: Demo(at: DateTime(2026, 12, 28, 20, 59))..choose('livefirst', 'true'), home: const Shell(start: 1), then: () async { for (var i = 0; i < 12; i++) { await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 150))); await t.pump(const Duration(milliseconds: 100)); } });
    for (final (n, s) in const [('phone', phone), ('computer', computer)]) {
      final lib = Demo(at: DateTime(2026, 12, 28, 20, 59))..choose('livefirst', 'true');
      await look(t, '${n}LiveFront', s, library: lib, home: const Shell(start: 1), then: () async { for (var i = 0; i < (lp == null ? 0 : 12); i++) { await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 150))); await t.pump(const Duration(milliseconds: 100)); } });
      expect(label('Watch'), findsOneWidget);
      expect(find.text('2 - 1'), findsOneWidget);
      expect(find.text("67'"), findsWidgets);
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

  test('a badge only for the team that is meant', () {
    Map<String, dynamic> o(String n, String s, [String other = '']) => {'strTeam': n, 'strSport': s, 'strTeamAlternate': other};
    final l = [o('Harbour City Ladies', 'Soccer'), o('Harbour City', 'Basketball'), o('Harbour City FC', 'Soccer', 'The Ships')];
    expect(SportArt.pick(l, 'Harbour City', 'Soccer'), l[2]);
    expect(SportArt.pick(l, 'The Ships', 'Soccer'), l[2]);
    expect(SportArt.pick(l, 'Harbour City', 'Ice Hockey'), isNull);
    expect(SportArt.pick(l, 'Harbour City', ''), l[2]);
    expect([SportArt.tone('#FFFFFF'), SportArt.tone(null), SportArt.tone('#123A7A') != null], [null, null, true]);
  });

  test('reads a scoreboard', () {
    final at = DateTime.now().subtract(const Duration(hours: 1));
    Map<String, dynamic> side(String n, String k, String where) => {'homeAway': where, 'score': k, 'team': {'displayName': n, 'shortDisplayName': n, 'color': '123a7a', 'logo': 'https://a.espncdn.com/i/teamlogos/x/1.png'}};
    final l = Scores.parse({'leagues': [{'name': 'National League', 'abbreviation': 'NL'}], 'events': [
      {'competitions': [{'date': at.toUtc().toIso8601String(), 'altGameNote': 'Premier Division, Round 3', 'status': {'type': {'state': 'in', 'shortDetail': "67'"}}, 'competitors': [side('Northgate FC', '1', 'away'), side('Harbour City', '2', 'home')]}]},
      {'name': 'Harbour Open', 'groupings': [{'competitions': [{'date': at.toUtc().toIso8601String(), 'status': {'type': {'state': 'post', 'shortDetail': 'Final'}}, 'competitors': [
        for (final (n, won) in const [('Ada Reed', true), ('Mia Vale', false)]) {'athlete': {'displayName': n, 'flag': {'href': 'https://a.espncdn.com/i/teamlogos/countries/500/x.png'}}, 'linescores': [{'value': 6, 'winner': won}, {'value': 6, 'winner': won}]}]}]}]},
    ]}, true);
    expect([for (final x in l) '${x.home} - ${x.away}, ${x.minute}, ${x.league}'], ["2 - 1, 67', Premier Division", '2 - 0, Ended, Harbour Open']);
    expect(l[0].homeSign, 'https://a.espncdn.com/combiner/i?img=/i/teamlogos/x/1.png&w=200&h=200');
    scores.by['soccer/all'] = l;
    addTearDown(scores.by.clear);
    expect(scores.of(Game('Northgate', 'Harbour City', sport: 'Football', start: at))?.home, '1');
    // The guide and the name of a channel tell of the same match.
    final both = once([const Game('Harbour City', 'Northgate FC', sport: 'Football'), Game('Northgate', 'Harbour City', sport: 'Football', start: at)]);
    expect(both.map((m) => m.name), ['Northgate v Harbour City']);
    expect(eventChannel('LIVE EVENT 2 UFC 6/8PM Hale v Brook'), 'LIVE EVENT 2');
    // A repeat at another hour does not tell how it ended.
    expect(scores.of(Game('Harbour City', 'Northgate', sport: 'Football', start: at.add(const Duration(hours: 9)))), isNull);
  });

  testWidgets('Sport is a door in Live TV', (t) async {
    await look(t, 'LiveSport', computer, library: Full()..follow('Harbour City', true), home: const Shell(key: ValueKey('live'), start: 1), then: () async { await t.tap(label('All channels, choose a group')); await t.pump(const Duration(milliseconds: 400)); await t.tap(label('Sport today')); });
    expect(find.byType(MatchesScreen), findsOneWidget);
    await t.pumpWidget(const SizedBox());
    plans.dispose();
  });
}
