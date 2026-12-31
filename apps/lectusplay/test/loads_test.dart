import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/demo_loads.dart';
import 'package:lectusplay/parts.dart';
import 'package:lectusplay/screens/down.dart';
import 'package:lectusplay/screens/down_page.dart';
import 'package:lectusplay/screens/episode.dart';
import 'package:lectusplay/screens/season.dart';
import 'package:lectusplay/screens/title.dart';
import 'package:lectusplay/shell.dart';

import 'look.dart';

/// Films to take along, on every size of screen, and what each button does.
void main() {
  final at = DateTime(2026, 12, 28, 20, 59), film = Demo.films[2], show = Demo.showsAll.first;
  Demo lib(Downs d) => Demo(at: at, downs: d);
  Finder press(String label) => find.byWidgetPredicate((w) => w is Press && w.label == label);
  Finder starts(String label) => find.byWidgetPredicate((w) => w is Press && (w.label ?? '').startsWith(label));

  for (final (name, size) in sizes) {
    testWidgets('all of them, $name', (t) => look(t, 'down-$name', size, library: lib(DemoDowns.full()), home: const DownsScreen()));
    testWidgets('of one show, $name', (t) => look(t, 'down-show-$name', size, library: lib(DemoDowns.full()), home: DownShowScreen(show)));
    testWidgets('the rules, $name', (t) => look(t, 'down-rules-$name', size, library: lib(DemoDowns.full()), home: const DownsScreen(), then: () => t.tap(press('Size and Wi-Fi'))));
    testWidgets('on a film, $name', (t) => look(t, 'down-title-$name', size, library: lib(DemoDowns.full()), home: TitleScreen(film)));
    testWidgets('on a season, $name', (t) => look(t, 'down-season-$name', size, library: lib(DemoDowns.full()), home: SeasonScreen(show, 1)));
    testWidgets('on an episode, $name', (t) => look(t, 'down-episode-$name', size, library: lib(DemoDowns.full()), home: EpisodeScreen(show, DemoDowns.full().ofShow(show).last.episode!)));
    testWidgets('without a connection, $name', (t) => look(t, 'down-alone-$name', size, library: lib(DemoDowns.full(alone: true)), home: const Shell()));
  }
  testWidgets('without a connection and nothing here', (t) => look(t, 'down-alone-empty', phone, library: lib(DemoDowns(alone: true)), home: const Shell()));
  testWidgets('nothing here yet', (t) => look(t, 'down-empty', phone, library: lib(DemoDowns()), home: const DownsScreen()));

  testWidgets('asks once how large', (t) async {
    final d = DemoDowns(asked: false);
    await look(t, 'down-ask', phone, library: lib(d), home: TitleScreen(film), then: () => t.tap(press('Download')));
    expect((find.text('18 GB').evaluate().length, find.text('4 GB').evaluate().length, find.text('1.5 GB').evaluate().length), (1, 1, 1));
    await t.tap(starts('Small'));
    await t.pump();
    await t.tap(find.widgetWithText(MainButton, 'Download'));
    await t.pumpAndSettle();
    expect((d.list.single.item.id, d.rules.size, d.asked), (film.id, 2, true));
    // Waiting: a press says why and what can be done.
    await t.tap(starts('Next in line'));
    await t.pumpAndSettle();
    await t.tap(starts('Stop'));
    await t.pumpAndSettle();
    expect(d.list, isEmpty);
    await t.tap(press('Download'));
    await t.pumpAndSettle();
    expect((find.text('How large?').evaluate().length, d.list.length), (0, 1));
  });

  testWidgets('one size only is no question', (t) async {
    final d = DemoDowns(asked: false, offers: const [DownOffer(0, 0, same: true)]);
    await look(t, 'down-one-size', phone, library: lib(d), home: TitleScreen(film), then: () => t.tap(press('Download')));
    expect((d.list.length, d.asked), (1, false));
  });

  testWidgets('one that is on its way stops with a press', (t) async {
    final d = DemoDowns.full();
    await look(t, 'down-stop', phone, library: lib(d), home: TitleScreen(film), then: () => t.tap(press('62 %, stop')));
    expect(d.of(film), null);
  });

  testWidgets('of a show the next three', (t) async {
    final d = DemoDowns();
    await look(t, 'down-next', phone, library: lib(d), home: TitleScreen(show), then: () => t.tap(press('Keep the next episodes')));
    expect((d.next(show)?.next, d.next(show)?.seenGo), (3, true));
    await t.pump(const Duration(seconds: 5));
  });

  testWidgets('a whole season', (t) async {
    final d = DemoDowns();
    await look(t, 'down-season', computer, library: lib(d), home: SeasonScreen(show, 1), then: () => t.tap(press('Download the season')));
    expect(d.ofShow(show, 1).length, 6);
  });

  testWidgets('rules', (t) async {
    final d = DemoDowns.full();
    await look(t, 'down-rules', phone, library: lib(d), home: const DownsScreen(), then: () => t.tap(press('Size and Wi-Fi')));
    await t.tap(starts('Only with Wi-Fi'));
    await t.pump();
    await t.tap(starts('Small'));
    await t.pumpAndSettle();
    expect((d.rules.wifiOnly, d.rules.size, d.rules.seenGo), (false, 2, true));
  });

  testWidgets('an iPhone says what it does when the app is closed', (t) async {
    await look(t, 'down-iphone', phone, library: lib(DemoDowns.full()), home: const DownsScreen());
    expect(find.text(IPhoneWords.words), findsOneWidget);
  });

  testWidgets('nowhere, where nothing can be kept', (t) async {
    await look(t, 'down-none', phone, library: lib(Downs.none), home: TitleScreen(film));
    expect((find.byType(DownButton).evaluate().length, press('Download').evaluate().length), (0, 0));
  });

  test('words', () {
    expect([for (final b in [0, 710000000, 999999999, 1500000000, 3800000000, 9960000000, 14000000000]) gigs(b)], ['0 MB', '710 MB', '1 GB', '1.5 GB', '3.8 GB', '10 GB', '14 GB']);
    expect((percent(0), percent(.999), percent(1.2)), ('0 %', '99 %', '99 %'));
  });
}
