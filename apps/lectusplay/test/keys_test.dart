import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/keys.dart';
import 'package:lectusplay/music.dart';
import 'package:lectusplay/screens/live.dart';
import 'package:lectusplay/screens/player.dart';
import 'package:lectusplay/shell.dart';
import 'package:lectusplay/sound.dart';

import 'look.dart';

/// What the system was told, and a headset to press on.
class Headset extends SystemKeys {
  Headset() { last = this; }
  static late Headset last;
  Now? now;
  bool? on;
  Duration at = Duration.zero;
  int said = 0;
  @override
  void shows(Now n) { now = n; said++; }
  @override
  void runs(bool on, Duration at, double pace) { this.on = on; this.at = at; said++; }
  @override
  void gone() { now = on = null; }
  void press(String what, [Object? more]) => pressed!(what, more);
}

Future<void> run(WidgetTester t, double seconds) async { for (var i = 0; i < seconds * 4; i++) { await t.pump(const Duration(milliseconds: 250)); } }
Future<void> end(WidgetTester t) async { await t.pumpWidget(const SizedBox()); for (var i = 0; i < 3; i++) { await t.pump(const Duration(seconds: 21)); } }
/// Long enough for the next press not to count as the same one, sent twice.
Future<void> rest(WidgetTester t) => t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 450)));

void main() {
  setUp(() { Buttons.stop(); Keys.reset(); deck = Deck(); Engine.make = StillEngine.new; Keys.make = Headset.new; Buttons.start(); Keys.line; });
  tearDown(() { Buttons.stop(); Keys.make = SystemKeys.new; Keys.reset(); });
  final time = DateTime(2026, 12, 28, 20, 59);

  testWidgets('a film: the system shows it, and a headset pauses, plays and goes back and on', (t) async {
    final l = Demo(at: time), film = Demo.films[2], open = await l.open(item: film);
    await look(t, 'KeysFilm', computer, library: l, home: PlayerScreen(open)); await run(t, 2);
    final h = Headset.last, e = deck.engine!;
    expect((h.now?.title, h.now?.film, h.now?.live, h.on), (film.name, true, false, true));
    expect(h.now!.length, greaterThan(const Duration(minutes: 30)));
    h.press('run', false); await run(t, .5); expect((e.playing, h.on), (false, false));
    h.press('run', false); await run(t, .5); expect(e.playing, isFalse, reason: 'pause is never play');
    h.press('run'); await run(t, .5); expect((e.playing, h.on), (true, true));
    h.press('run', true); await run(t, .5); expect(e.playing, isTrue);
    h.press('seek', const Duration(minutes: 20)); await run(t, .5);
    expect(e.position.inMinutes, 20); expect(h.at.inMinutes, 20, reason: 'the line on the lock screen jumps too');
    h.press('next'); await run(t, 1); expect(e.position, greaterThanOrEqualTo(const Duration(minutes: 20, seconds: 10)));
    h.press('previous'); await run(t, 1); expect(e.position, lessThan(const Duration(minutes: 20, seconds: 10)));
    final said = h.said; await run(t, 20); expect(h.said - said, lessThan(15), reason: 'not with each of the 80 ticks: it counts by itself (and here by the real clock)');
    await end(t);
    expect(h.now, isNull, reason: 'the buttons are for others again');
  });

  testWidgets('a show: next and back are the episodes', (t) async {
    final l = Demo(at: time), show = Demo.showsAll[0], all = await l.episodes(show, 1);
    await look(t, 'KeysShow', computer, library: l, home: PlayerScreen(await l.open(item: show, episode: all[0]))); await run(t, 1);
    final h = Headset.last;
    expect((h.now?.title, h.now?.by), (all[0].name, 'S1 E1, ${show.name}'));
    h.press('next'); await run(t, 2); expect((deck.playing?.episode?.number, h.now?.title, h.on), (2, all[1].name, true));
    h.press('previous'); await run(t, 2); expect(deck.playing?.episode?.number, 1);
    await end(t);
  });

  testWidgets('a channel: next and back are the channels, and there is nothing to wind to', (t) async {
    final l = Demo(at: time), all = await l.channels(group: 'Sports');
    await look(t, 'KeysChannel', computer, library: l, home: PlayerScreen(await l.open(channel: all.first))); await run(t, 1);
    final h = Headset.last;
    expect((h.now?.title, h.now?.live, h.now?.length), (all.first.name, true, Duration.zero));
    h.press('next'); await run(t, 2); expect((deck.playing?.channel?.id, h.now?.title), (all[1].id, all[1].name));
    h.press('previous'); await run(t, 2); expect(deck.playing?.channel?.id, all.first.id);
    final at = deck.engine!.position; h.press('seek', Duration.zero); await t.pump(); expect(deck.engine!.position, at);
    await end(t);
  });

  testWidgets('a press that comes to the window too counts once', (t) async {
    final l = Demo(at: time);
    await look(t, 'KeysTwice', computer, library: l, home: PlayerScreen(await l.open(item: Demo.films[2]))); await run(t, 1);
    final h = Headset.last, e = deck.engine!;
    h.press('run'); await t.sendKeyEvent(LogicalKeyboardKey.mediaPlayPause); await run(t, .5); expect(e.playing, isFalse);
    await rest(t);
    await t.sendKeyEvent(LogicalKeyboardKey.mediaPlayPause); h.press('run'); await run(t, .5); expect(e.playing, isTrue);
    await rest(t);
    await t.sendKeyEvent(LogicalKeyboardKey.mediaPlayPause); await run(t, .5); expect(e.playing, isFalse);
    await end(t);
  });

  for (final (n, size) in const [('phone', phone), ('computer', computer)]) {
    testWidgets('on the Live page the buttons go through the list, $n', (t) async {
      final l = Demo(at: time);
      await look(t, 'KeysLive-$n', size, library: l, home: const Shell(start: 1)); await run(t, 2);
      expect(find.byType(LiveScreen), findsOneWidget);
      final h = Headset.last, first = deck.playing!.channel!.id;
      h.press('next'); await run(t, 2); expect(deck.playing!.channel!.id, isNot(first));
      h.press('previous'); await run(t, 2); expect(deck.playing!.channel!.id, first);
      h.press('run'); await run(t, 1); expect((deck.engine!.playing, h.on), (false, false));
      await end(t);
    });
  }

  testWidgets('an iPhone that is locked rests, and has its buttons again afterwards', (t) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    Buttons.stop(); Buttons.start();
    final l = Demo(at: time);
    await look(t, 'KeysLocked', phone, library: l, home: PlayerScreen(await l.open(item: Demo.films[2]))); await run(t, 1);
    final h = Headset.last; expect(h.on, isTrue);
    for (final s in [AppLifecycleState.inactive, AppLifecycleState.hidden, AppLifecycleState.paused]) { t.binding.handleAppLifecycleStateChanged(s); }
    await t.pump(); expect((h.now, deck.engine!.playing), (null, false));
    for (final s in [AppLifecycleState.hidden, AppLifecycleState.inactive, AppLifecycleState.resumed]) { t.binding.handleAppLifecycleStateChanged(s); }
    await run(t, 1); expect(h.on, isFalse);
    h.press('run'); await run(t, 1); expect(deck.engine!.playing, isTrue);
    await end(t);
  });

  test('music and a film share the buttons: whoever began last has them, and they go back', () {
    final done = <String>[], music = Keys(onRun: (on) => done.add('music $on'), onNext: () => done.add('music next')), film = Keys(onRun: (on) => done.add('film $on'), onNext: () => done.add('film next')), h = Headset.last;
    final song = Now.song(const Cue(Song(id: 's', name: 'Tide'), 'x', picture: 'p.jpg'), const Duration(minutes: 3));
    music..shows(song)..runs(true, Duration.zero, 1);
    h.press('next'); expect(done.removeLast(), 'music next');
    film..shows(const Now('Metropolis', film: true))..runs(true, Duration.zero, 1);
    music.runs(false, const Duration(seconds: 40), 1);
    expect((h.now?.title, h.on), ('Metropolis', true));
    h.press('run', false); expect(done.removeLast(), 'film false');
    film.gone();
    expect((h.now?.title, h.on, h.at), ('Tide', false, const Duration(seconds: 40)));
    h.press('run'); expect(done.removeLast(), 'music null');
    music.gone(); expect(h.now, isNull);
    h.press('next'); expect(done, isEmpty);
  });
}
