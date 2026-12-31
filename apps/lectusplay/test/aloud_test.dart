import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart' show Uint8List;
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/aloud.dart';
import 'package:lectusplay/care.dart' show CareFile, CareFiles;
import 'package:lectusplay/casts.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/listen.dart' show keepPlace;
import 'package:lectusplay/music.dart';
import 'package:lectusplay/screens/book.dart';
import 'package:lectusplay/screens/listen.dart';
import 'package:lectusplay/screens/podcast.dart';
import 'package:lectusplay/shelf.dart';
import 'package:lectusplay/shell.dart';
import 'package:lectusplay/sound.dart';
import 'package:lectusplay/yours.dart';
import 'package:material_ui/material_ui.dart';

import 'look.dart';
import 'shelf_house.dart';

/// The last player that was made.
late StillSounder player;
final told = <Heard>[];
const min = Duration(minutes: 1), sec = Duration(seconds: 1);

/// Three files of 10, 20 and 30 minutes, with chapters that do not begin where the files do.
const long = Tale(id: 'x', name: 'The Long Road', by: 'Ann Ode', length: Duration(minutes: 60), files: [('f1', Duration(minutes: 10)), ('f2', Duration(minutes: 20)), ('f3', Duration(minutes: 30))],
  chapters: [('One', Duration.zero), ('Two', Duration(minutes: 5)), ('Three', Duration(minutes: 30)), ('Four', Duration(minutes: 45))]);

void main() {
  setUp(() {
    deck = Deck(); Engine.others.clear(); yours.forget(); told.clear(); Aloud.often = const Duration(milliseconds: 10);
    Sounder.make = () => player = StillSounder();
    sound = Sound((l) async => [for (final s in l) Ticket('http://home/${s.id}/${s.file}')])..tell = (h) { told.add(h); keepPlace?.call(h); };
    aloud..leave()..tale = null;
  });
  void runs(Duration at) => player.seek(at);
  AtHome home() { final h = House(); return AtHome(h.home, ''); }

  test('a book in several files is one: places, chapters and jumps go through all of it', () async {
    await aloud.play(home(), long, from: min * 12, pace: 1.3);
    expect((sound.song!.file, sound.position, sound.long, player.pace), ('f2', min * 2, true, 1.3)); expect(sound.queue.map((s) => s.file), ['f1', 'f2', 'f3']);
    runs(min * 4); expect((aloud.at, aloud.chapter, aloud.end(aloud.chapter)), (min * 14, 1, min * 30));
    aloud.skip(-15); expect(aloud.at, min * 14 - sec * 15); expect(sound.place, 1);
    aloud.skip(-300); await pumpEventQueue(); expect((sound.place, sound.song!.file, sound.position), (0, 'f1', min * 9 - sec * 15)); expect(player.pace, 1.3);
    aloud.next(); await pumpEventQueue(); expect((sound.place, aloud.at), (2, min * 30)); runs(sec);
    aloud.previous(); await pumpEventQueue(); expect(aloud.at, min * 5);
    aloud.seek(min * 40); await pumpEventQueue(); aloud.previous(); expect(aloud.at, min * 30);
    expect(told.map((h) => h.song.id).toSet(), {'x'});
  });

  test('a jump into another file while it rests goes on resting', () async {
    await aloud.play(home(), long, from: sec); runs(sec); sound.run(false);
    aloud.seek(min * 31); await pumpEventQueue(); expect((aloud.at, aloud.playing), (min * 31, false));
    aloud.toggle(); expect(aloud.playing, isTrue);
  });

  test('silence at the end of the chapter, and the end of all', () async {
    await aloud.play(home(), long, from: min * 6);
    aloud.sleepAtEnd(); player.end(); expect(sound.place, 1); expect(aloud.playing, isTrue, reason: 'the chapter goes on in the next file'); await pumpEventQueue(); expect(aloud.sleeps, isTrue);
    runs(min * 20); expect(aloud.playing, isFalse);
    aloud.seek(min * 50); await pumpEventQueue(); runs(min * 30 - sec); player.end(); expect((aloud.at, aloud.playing, told.last.over), (min * 60, false, true));
    aloud.toggle(); await pumpEventQueue(); expect((aloud.at, aloud.playing), (Duration.zero, true));
  });

  test('strange lengths break nothing', () async {
    const odd = Tale(id: 'y', name: 'y', chapters: [('Late', Duration(minutes: 9))], files: [('a', Duration.zero), ('b', Duration.zero)]);
    await aloud.play(home(), odd); aloud..skip(-30)..skip(30)..next()..previous()..sleepAtEnd(); await pumpEventQueue(); expect((aloud.chapter, aloud.length >= Duration.zero), (0, true));
    await aloud.play(home(), const Tale(id: 'z', name: 'z', at: Duration(hours: 1), length: Duration(hours: 1))); expect(aloud.at, Duration.zero, reason: 'nobody begins at the end');
  });

  test('an episode is fetched first, and why it does not come is said', () async {
    final h = House(), at = AtHome(h.home, ''), parts = <double?>[];
    void look() => parts.add(aloud.fetching ? aloud.part : 9);
    aloud.addListener(look); addTearDown(() => aloud.removeListener(look));
    await aloud.play(at, Tale.cast(await at.theEpisode('e1')));
    expect(parts, containsAllInOrder([null, .42, .84, 9])); expect((sound.song!.id, aloud.playing, aloud.chapters.length), ('e1', true, 4));
    final was = h.home.media!;
    h.home.media = (m, u, b) => u.path.endsWith('/Fetch') ? const {'State': 'failed', 'Why': 'The disk of Home is full.'} : was(m, u, b);
    await aloud.play(at, Tale.cast(await at.theEpisode('e3'))); expect((aloud.wrong, aloud.fetching, aloud.playing), ('The disk of Home is full.', false, false));
    h.home.media = was; aloud.toggle(); await Future<void>.delayed(const Duration(milliseconds: 150)); expect((aloud.wrong, sound.song!.id, aloud.playing), (null, 'e3', true));
    // Somebody chose another one meanwhile.
    final first = aloud.play(at, Tale.cast(await at.theEpisode('e4'))); await aloud.play(at, long); await first; expect(sound.song!.id, 'x');
  });

  group('pictures', () {
    for (final (n, s) in const [('phone', phone), ('tablet', tablet), ('computer', computer), ('flat', flat), ('upright', upright), ('large', large)]) {
      for (final wide in const [false, true]) {
        final w = wide ? '-long' : '';
        testWidgets('a podcast on $n$w', (t) async { await look(t, 'podcast-$n$w', s, library: House(long: wide), home: const PodcastScreen(Podcast(id: 'c1', name: ''))); await shut(t); });
        testWidgets('an episode on $n$w', (t) async { await look(t, 'episode-$n$w', s, library: House(long: wide), home: const EpisodeScreen(CastEpisode(id: 'e1', name: ''))); await shut(t); });
        testWidgets('listening on $n$w', (t) async { await look(t, 'listen-$n$w', s, library: House(long: wide)..choose('pace', '1.2'), home: const BookScreen(Book(id: 'b2', name: 'Treasure Island')), then: () => tap(t, 'Go on')); await shut(t); });
      }
      testWidgets('an episode that sounds on $n', (t) async { await look(t, 'listen-cast-$n', s, library: House(long: true), home: const EpisodeScreen(CastEpisode(id: 'e2', name: '')), then: () => tap(t, 'Play')); await shut(t); });
    }
    testWidgets('one on its way', (t) async { await look(t, 'listen-comes', phone, library: House(), home: const EpisodeScreen(CastEpisode(id: 'e1', name: '')), then: () async { Aloud.often = const Duration(hours: 1); await tap(t, 'Play'); aloud.part = .42; aloud.notifyListeners(); await t.pump(); }); aloud.leave(); await t.pump(const Duration(hours: 1)); await shut(t); });
  });

  testWidgets('a book read aloud: from its place, speed, a time to stop, chapters', (t) async {
    final h = House();
    await show(t, const BookScreen(Book(id: 'b2', name: 'Treasure Island', heard: true)), h, size: phone, touch: true);
    await tap(t, 'Go on'); expect(find.byType(ListenScreen), findsOneWidget);
    expect((aloud.at, aloud.playing), (const Duration(seconds: 9540), true)); expect(find.text('The Sea Chest'), findsOneWidget); expect(find.text('Treasure Island, chapter 4 of 9'), findsOneWidget);
    await tap(t, 'Speed, '); await tap(t, '1.5 ×'); expect((player.pace, h.choice('pace', '')), (1.5, '1.5'));
    await tap(t, 'Stop by itself'); await tap(t, 'At the end of this chapter'); expect(sound.sleeps, isTrue);
    await tap(t, '30 seconds on'); expect(aloud.at, const Duration(seconds: 9570)); await tap(t, '15 seconds back'); expect(aloud.at, const Duration(seconds: 9555));
    await tap(t, 'Chapters'); await tap(t, 'The Captain’s Papers'); expect((aloud.chapter, aloud.playing, aloud.sleeps), (5, true, true)); await tap(t, 'The cover');
    await tap(t, 'Pause'); expect(aloud.playing, isFalse); await tap(t, 'Smaller'); expect(find.byType(BookScreen), findsOneWidget);
    // Another one begins as fast.
    await tap(t, 'Go on'); expect(aloud.playing, isTrue); expect(player.opened, 1, reason: 'it was only resting');
    await tap(t, 'Smaller'); await shut(t);
  });

  testWidgets('a book that is there both ways has Read and Listen', (t) async {
    await show(t, const BookScreen(Book(id: 'b1', name: 'Moby-Dick')), House());
    expect(press('Go on'), findsWidgets); await tap(t, 'Listen'); expect((aloud.tale!.id, aloud.tale!.chapters.length), ('b8', 9)); await shut(t);
  });

  testWidgets('podcasts: go on, a new one is fetched, kept, heard, and the oldest first', (t) async {
    final h = House(on: 'podcasts');
    await show(t, const Shell(start: 4), h);
    for (final s in ['Continue', 'New episodes', 'Kept', 'Podcasts']) { expect(find.text(s), findsWidgets, reason: s); }
    await tap(t, 'The lock opens again'); expect(find.byType(EpisodeScreen), findsOneWidget);
    await tap(t, 'Keep it at home'); expect((await AtHome(h.home, '').keptEpisodes()).map((e) => e.id), ['e1', 'e2']);
    await tap(t, 'Play'); await wait(t, 20); expect((sound.song!.id, aloud.playing), ('e1', true)); expect(find.text('Hello'), findsWidgets);
    await tap(t, 'Smaller'); await tap(t, 'More'); await tap(t, 'Harbour Talk'); expect(find.byType(PodcastScreen), findsOneWidget); expect(find.text('6 episodes'), findsOneWidget);
    Finder name(String s) => find.descendant(of: find.byType(PodcastScreen), matching: find.text(s));
    double y(String s) => t.getTopLeft(name(s)).dy;
    expect(y('The lock opens again'), lessThan(y('What the tide brings')));
    await tap(t, 'More'); await tap(t, 'Oldest first'); expect(y('How it began'), lessThan(y('Ropes and knots'))); expect(h.choice('casts', ''), 'c1');
    await shut(t);
  });

  testWidgets('an admin follows by address and by a file, and leaves again; nobody else sees that', (t) async {
    final h = House(on: 'podcasts'), asked = <String>[];
    for (final e in {...h.home.answers}.entries) { if (e.key.contains('/library/podcasts')) h.home.answers[e.key] = (b) { asked.add('${e.key} $b'); return e.value(b); }; }
    await show(t, const Shell(start: 4), h);
    await tap(t, 'Follow a podcast'); await tap(t, 'By its address'); await t.enterText(find.byType(TextField).last, 'example.com/garden.xml'); await tap(t, 'Follow it');
    expect(asked, ['POST /v1/library/podcasts {url: https://example.com/garden.xml}']); expect((await AtHome(h.home, '').podcasts()).last.name, 'Notes from the Garden');
    final open = CareFiles.open; addTearDown(() => CareFiles.open = open);
    CareFiles.open = () async { final b = Uint8List.fromList('<opml><outline xmlUrl="a"/><outline xmlUrl="b"/></opml>'.codeUnits); return CareFile('x.opml', b.length, (from, to) async => b); };
    await tap(t, 'Follow a podcast'); await tap(t, 'From a file'); expect(find.textContaining('2 new podcasts'), findsOneWidget); expect(asked.last, contains('xmlUrl'));
    await shut(t);

    await show(t, const PodcastScreen(Podcast(id: 'c1', name: 'Harbour Talk')), h); await tap(t, 'More'); await tap(t, 'Its address'); expect(find.text('https://example.com/c1.xml'), findsOneWidget);
    await shut(t); await show(t, const PodcastScreen(Podcast(id: 'c1', name: 'Harbour Talk')), h); await tap(t, 'More'); await tap(t, 'Do not follow'); await tap(t, 'Do not follow it'); expect(asked.last, startsWith('DELETE /v1/library/podcasts/c1'));
    await shut(t);
  });

  testWidgets('large letters and a narrow window break nothing', (t) async {
    const small = Size(320, 640);
    await show(t, const PodcastScreen(Podcast(id: 'c1', name: '')), House(long: true), size: small, text: 2, touch: true); expect(t.takeException(), isNull); await shut(t);
    await show(t, const EpisodeScreen(CastEpisode(id: 'e2', name: '')), House(long: true), size: small, text: 2, touch: true); await t.drag(find.byType(EpisodeScreen), const Offset(0, -260)); await wait(t); await tap(t, 'Play'); expect(t.takeException(), isNull); await shut(t);
  });
}
