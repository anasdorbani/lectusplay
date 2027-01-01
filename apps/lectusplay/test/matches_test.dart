import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart' hide Fake;
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/live_data.dart';
import 'package:lectusplay/record.dart';
import 'package:lectusplay/screens/matches.dart';
import 'package:lectusplay/shell.dart';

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
  testWidgets('Sport is a door in Live TV', (t) async {
    await look(t, 'LiveSport', computer, library: Full()..follow('Harbour City', true), home: const Shell(key: ValueKey('live'), start: 1), then: () async { await t.tap(label('All channels, choose a group')); await t.pump(const Duration(milliseconds: 400)); await t.tap(label('Sport today')); });
    expect(find.byType(MatchesScreen), findsOneWidget);
    await t.pumpWidget(const SizedBox());
    plans.dispose();
  });
}
