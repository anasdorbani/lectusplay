import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/parts.dart';
import 'package:lectusplay/screens/depth_parts.dart';
import 'package:lectusplay/screens/episode.dart';
import 'package:lectusplay/screens/person.dart';
import 'package:lectusplay/screens/season.dart';
import 'package:lectusplay/screens/sign_in.dart';
import 'package:lectusplay/screens/title.dart';
import 'package:lectusplay/shell.dart';

import 'look.dart';

final at = DateTime(2026, 12, 28, 20, 59);
final keeper = Demo.showsAll[0], metropolis = Demo.films[2];

/// Pages in depth: how they look at every size, and what they must not tell.
void main() {
  Demo demo() => Demo(at: at);
  Future<List<Episode>> of(Demo d, int s) => d.episodes(keeper, s);
  const ida = Role('Ida Marsh', id: 'p1', part: 'The keeper');
  Future<void> down(WidgetTester t, double by) async { await t.drag(find.byType(Scrollable).first, Offset(0, -by)); await t.pump(const Duration(milliseconds: 400)); }

  group('looks', () {
    for (final (n, s) in sizes) {
      testWidgets('show $n', (t) => look(t, 'deep-show-$n', s, home: TitleScreen(keeper)));
      testWidgets('film $n', (t) => look(t, 'deep-film-$n', s, home: TitleScreen(metropolis)));
      testWidgets('season $n', (t) => look(t, 'deep-season-$n', s, home: SeasonScreen(keeper, 2)));
      testWidgets('person $n', (t) => look(t, 'deep-person-$n', s, home: PersonScreen(ida, keeper)));
      testWidgets('episode $n', (t) async { final d = demo(); await look(t, 'deep-episode-$n', s, library: d, home: EpisodeScreen(keeper, (await of(d, 1))[1])); });
      testWidgets('unseen $n', (t) async { final d = demo(); await look(t, 'deep-unseen-$n', s, library: d, home: EpisodeScreen(keeper, (await of(d, 2))[2])); });
    }
    for (final (n, s) in const [('phone', phone), ('computer', computer)]) {
      testWidgets('show below $n', (t) => look(t, 'deep-show-below-$n', s, home: TitleScreen(keeper), then: () => down(t, s.height * .82)));
      testWidgets('show end $n', (t) => look(t, 'deep-show-end-$n', s, home: TitleScreen(keeper), then: () => down(t, s.height * 1.7)));
      testWidgets('film below $n', (t) => look(t, 'deep-film-below-$n', s, home: TitleScreen(metropolis), then: () => down(t, s.height * .9)));
      testWidgets('episode below $n', (t) async { final d = demo(); await look(t, 'deep-episode-below-$n', s, library: d, home: EpisodeScreen(keeper, (await of(d, 1))[1]), then: () => down(t, s.height * .7)); });
      testWidgets('person below $n', (t) => look(t, 'deep-person-below-$n', s, home: PersonScreen(ida, keeper), then: () => down(t, s.height * .9)));
      testWidgets('nothing known $n', (t) => look(t, 'deep-nothing-$n', s, home: TitleScreen(Demo.films[4])));
      testWidgets('nobody known $n', (t) => look(t, 'deep-nobody-$n', s, home: const PersonScreen(Role('Unbekannt'), Item(id: 'x', kind: Kind.movie, name: 'X', poster: ''))));
      testWidgets('long words $n', (t) => look(t, 'deep-long-$n', s, library: Long(at: at), home: TitleScreen(long)));
      testWidgets('long words below $n', (t) => look(t, 'deep-long-below-$n', s, library: Long(at: at), home: TitleScreen(long), then: () => down(t, s.height * .9)));
      testWidgets('long season $n', (t) => look(t, 'deep-long-season-$n', s, library: Long(at: at), home: SeasonScreen(long, 1)));
      testWidgets('large words $n', (t) async { t.platformDispatcher.textScaleFactorTestValue = 1.6; addTearDown(t.platformDispatcher.clearAllTestValues); await look(t, 'deep-large-words-$n', s, home: TitleScreen(keeper), then: () => down(t, 500)); });
    }
    testWidgets('many seasons', (t) => look(t, 'deep-many-phone', phone, library: Many(at: at), home: TitleScreen(keeper), then: () => down(t, 720)));
    testWidgets('many seasons wide', (t) => look(t, 'deep-many-computer', computer, library: Many(at: at), home: TitleScreen(keeper), then: () => down(t, 800)));
  });

  group('no spoilers', () {
    Future<Demo> open(WidgetTester t, int season, int n) async {
      final d = demo();
      await look(t, 'deep-spoiler', computer, library: d, home: EpisodeScreen(keeper, (await of(d, season))[n]));
      return d;
    }
    testWidgets('before it is seen', (t) async {
      await open(t, 2, 2);
      final s = t.ensureSemantics();
      expect(find.bySemanticsLabel(RegExp('last page is missing')), findsNothing, reason: 'a screen reader must not read on either');
      expect(find.bySemanticsLabel(RegExp('Ida returns to the lamp')), findsOneWidget);
      expect([find.text('The drowned man'), find.text('Pictures'), find.textContaining('The boat scene')], everyElement(findsNothing));
      expect(find.text('Osei Bram', skipOffstage: false), findsOneWidget);
      await t.tap(find.text('Read all of it')); await t.pump(const Duration(milliseconds: 300));
      expect(find.textContaining('last page is missing'), findsOneWidget);
      await t.scrollUntilVisible(find.text('Show them now'), 200, scrollable: find.byType(Scrollable).first);
      await t.tap(find.text('Show them now')); await t.pump(const Duration(milliseconds: 300));
      expect(find.textContaining('The boat scene', skipOffstage: false), findsOneWidget);
      s.dispose();
    });
    testWidgets('after it is seen', (t) async {
      await open(t, 1, 0);
      expect(find.text('Read all of it'), findsNothing);
      expect(find.textContaining('a logbook in his own handwriting'), findsOneWidget);
      expect(find.text('The drowned man', skipOffstage: false), findsOneWidget);
    });
  });

  group('Live TV without a TV service', () {
    for (final (n, s) in sizes) { testWidgets(n, (t) => look(t, 'no-tv-$n', s, library: Films(at: at), home: const Shell(start: 1))); }
    testWidgets('leads to adding one', (t) async {
      await look(t, 'no-tv-way', computer, library: Films(at: at), home: const Shell(start: 1));
      await t.tap(find.text('Add a TV service')); for (var i = 0; i < 6; i++) { await t.pump(const Duration(milliseconds: 200)); }
      expect(find.byType(SignInScreen), findsOneWidget);
    });
  });

  group('ways', () {
    testWidgets('dots with the keyboard', (t) async {
      await look(t, 'deep-dots-keys', computer, home: TitleScreen(keeper), then: () async {
        for (var i = 0; i < 12 && FocusManager.instance.primaryFocus?.context?.findAncestorWidgetOfExactType<Dots>() == null; i++) { await t.sendKeyEvent(LogicalKeyboardKey.arrowDown); await t.pump(const Duration(milliseconds: 300)); }
        expect(FocusManager.instance.primaryFocus?.context?.findAncestorWidgetOfExactType<Dots>(), isNotNull);
        await t.sendKeyEvent(LogicalKeyboardKey.arrowRight); await t.pump();
      });
      expect(find.text('2. The inspector'), findsWidgets);
      await t.sendKeyEvent(LogicalKeyboardKey.enter); for (var i = 0; i < 6; i++) { await t.pump(const Duration(milliseconds: 200)); }
      expect(t.widget<EpisodeScreen>(find.byType(EpisodeScreen)).episode.id, 's2e2');
    });
    testWidgets('from the show to a season, an episode and the next one', (t) async {
      await look(t, 'deep-way', computer, home: TitleScreen(keeper));
      Future<void> press(Finder f) async { await t.ensureVisible(f.first); await t.pump(); await t.tap(f.first); for (var i = 0; i < 6; i++) { await t.pump(const Duration(milliseconds: 200)); } }
      await press(find.bySemanticsLabel(RegExp(r'^Season 1')));
      expect(find.byType(SeasonScreen), findsOneWidget);
      await press(find.byWidgetPredicate((w) => w is Press && w.label == 'About 2. Fog warning'));
      expect(find.byType(EpisodeScreen), findsOneWidget);
      await press(find.byWidgetPredicate((w) => w is Press && (w.label ?? '').startsWith('Next episode')));
      expect(find.text('A fair wind'), findsWidgets);
    });
    testWidgets('the order of a show is kept', (t) async {
      final d = demo();
      await look(t, 'deep-order', computer, library: d, home: SeasonScreen(keeper, 1));
      double y(String s) => t.getTopLeft(find.textContaining(s).first).dy;
      expect(y('1. The first night'), lessThan(y('2. Fog warning')));
      await t.tap(find.text('Oldest first')); for (var i = 0; i < 4; i++) { await t.pump(const Duration(milliseconds: 200)); }
      expect(newestFirst(d, keeper), isTrue);
      expect(find.text('6. The long watch', findRichText: true), findsWidgets);
    });
  });

  test('words', () {
    expect(opening('Dr. Lund wakes on the rock at last. Then he falls.'), ('Dr. Lund wakes on the rock at last.', 'Then he falls.'));
    expect(opening('One sentence only'), ('One sentence only', ''));
    expect([soon(DateTime(2027, 1, 2), at), soon(DateTime(2026, 12, 29), at), soon(DateTime(2027, 3, 4), at)], ['on Saturday', 'tomorrow', 'on 4 Mar 2027']);
    expect([ageBox('FSK 12'), ageBox('DE-16'), ageBox('PG-13'), ageBox('TV-MA')], ['12', '16', 'PG-13', 'TV-MA']);
    expect([money(12000000, 'USD'), money(1400000000, 'NOK'), money(12, 'USD')], ['\$12 million', '1.4 billion NOK', '']);
    expect(oneSource([[const Mark('TMDB', '80%', 8)], [const Mark('TMDB', '70%', 7), const Mark('TVmaze', '7', 7)]]), 'TVmaze');
    expect(sorted(const [Mark('TMDB', '80%', 8), Mark('Rotten Tomatoes', '90%', 9), Mark('Else', '1', 1), Mark('TMDB', '1%', .1)]).map((m) => '${m.from} ${m.value}'), ['Rotten Tomatoes 90%', 'TMDB 80%', 'Else 1']);
  });
  test('who made it comes after who plays, each person once', () {
    final l = cast(DemoCast.all);
    expect(l.map((r) => '${r.name}: ${r.part}'), ['Ida: Keeper', 'Jon: Writer, made the show', 'Siv: Music']);
  });
}

class DemoCast { static const all = [Role('Ida', part: 'Keeper'), Role('Ida', job: 'director'), Role('Jon', job: 'writer'), Role('Jon', job: 'creator'), Role('Siv', job: 'composer')]; }

const long = Item(id: 'long', kind: Kind.show, name: 'Die Donaudampfschifffahrtsgesellschaftskapitänswitwenversicherung', poster: '', year: 2025, genre: 'Gesellschaftskomödie und Verwechslungsgeschichte', seasons: 3, rating: 7.1,
  plot: 'Eine Lebensversicherungsangestellte findet im Hauptverwaltungsgebäude eine Rindfleischetikettierungsüberwachungsaufgabenübertragungsurkunde. Niemand weiß, wem sie gehört, und alle suchen.', cast: ['Annegret Schwarzenberger-Hohenlohe']);

class Long extends Demo {
  Long({super.at});
  static const names = ['Rechtsschutzversicherungsgesellschaftsangestellte im Kraftfahrzeughaftpflichtausschuss', 'Geschwindigkeitsbegrenzungsschilder', 'Kurz', 'Straßenbahnhaltestellenhäuschenreinigungskraft'];
  EpisodeFacts _e(int s, int n) => EpisodeFacts(season: s, number: n, name: names[n - 1], date: DateTime(2025, s, n), marks: [Mark('TMDB', '${60 + s * n}%', 6 + s * n / 10)]);
  @override
  Future<List<Episode>> episodes(Item show, int season) async => show.id != 'long' ? super.episodes(show, season) : [for (var n = 1; n <= 4; n++) Episode(id: 'l$season$n', season: season, number: n, name: names[n - 1], picture: '', plot: long.plot, date: DateTime(2025, season, n), minutes: 125, part: n == 1 ? 1 : 0)];
  @override
  Stream<List<SeasonFacts>> seasons(Item show) async* { yield [for (var s = 1; s <= 3; s++) SeasonFacts(s, episodes: [for (var n = 1; n <= 4; n++) _e(s, n)])]; }
  @override
  Stream<SeasonFacts> season(Item show, int number) async* { yield SeasonFacts(number, name: 'Staffel der Zusammengehörigkeitsgefühle', about: long.plot, episodes: [for (var n = 1; n <= 4; n++) _e(number, n)], from: const ['TMDB']); }
  @override
  Stream<TitleFacts> facts(Item item) async* {
    yield const TitleFacts(age: '12', roles: [Role('Annegret Schwarzenberger-Hohenlohe', part: 'Versicherungsfachangestellte im Außendienst'), Role('Maximilian-Alexander Wolfeschlegelsteinhausen', part: 'Donaudampfschifffahrtskapitän'), Role('Karl', job: 'director')],
      awards: [Award('Preis der Rundfunkgebührenbefreiungsanstalt', year: 2025, of: 'Beste Nebendarstellerin in einer Gesellschaftskomödie')], companies: ['Mitteldeutsche Rundfunkverwaltungsgemeinschaft'], languages: ['Plattdeutsch', 'Deutsch', 'Sorbisch', 'Friesisch', 'Dänisch'],
      countries: ['Deutschland', 'Österreich'], places: ['Garmisch-Partenkirchen', 'Villingen-Schwenningen', 'Clausthal-Zellerfeld', 'Wien'], cost: '€12 million', state: 'Ended', from: ['Wikidata', 'TMDB']);
  }
}

/// Only a folder of films.
class Films extends Demo {
  Films({super.at});
  @override
  List<Service> get services => const [Service(id: 1, name: 'Films', kind: 'folder', movies: 10)];
}

/// A show that has gone on for a very long time.
class Many extends Demo {
  Many({super.at});
  @override
  Stream<List<SeasonFacts>> seasons(Item show) async* { yield [for (var s = 1; s <= 14; s++) SeasonFacts(s, episodes: [for (var n = 1; n <= 24 - s % 3; n++) EpisodeFacts(season: s, number: n, name: 'Night $n', date: DateTime(2000 + s, 1, n), marks: [Mark('TVmaze', '${(60 + (s * 7 + n * 5) % 33) / 10}', (60 + (s * 7 + n * 5) % 33) / 10)])])]; }
}
