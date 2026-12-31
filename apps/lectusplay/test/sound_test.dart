import 'dart:math';

import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/music.dart';
import 'package:lectusplay/sound.dart';

/// The queue, without a sound.
void main() {
  late StillSounder player;
  late List<List<String>> asked;
  late Set<String> broken;
  late Sound s;
  final songs = [for (var i = 0; i < 8; i++) Song(id: '$i', name: 'Song $i', length: const Duration(minutes: 3))];
  setUp(() {
    player = StillSounder(); asked = []; broken = {};
    Sounder.make = () => player;
    s = Sound((l) async {
      asked.add([for (final x in l) x.id]);
      if (l.any((x) => broken.contains(x.id))) throw StateError('away');
      return [for (final x in l) Ticket('http://home/${x.id}')];
    }, dice: Random(7));
  });
  tearDown(() => Sounder.make = StillSounder.new);
  String ready() => [for (final c in player.cues) c.song.id].join();
  String queue() => [for (final x in s.queue) x.id].join();
  Future<void> rest() => Future<void>.delayed(Duration.zero);

  test('the next few are ready, and it goes on by itself', () async {
    await s.play(songs, from: 2);
    expect((s.song!.id, s.playing, ready()), ('2', true, '23456'));
    player.end(); await rest();
    expect((s.song!.id, ready(), player.opened), ('3', '34567', 1), reason: 'nothing is opened anew between songs');
    expect([for (final a in asked) a.join()], ['2', '3456', '7'], reason: 'nobody is asked twice');
    for (var i = 0; i < 4; i++) { player.end(); await rest(); }
    expect((s.song!.id, ready()), ('7', '7'));
    player.end();
    expect((s.playing, s.hasNext), (false, false));
  });

  test('again', () async {
    await s.play(songs.sublist(0, 2)); s.repeat(Again.all); await rest();
    expect(ready(), '0101');
    player.end(); await rest(); player.end(); await rest();
    expect(s.song!.id, '0');
    s.repeat(Again.one); await rest(); player.end(); await rest();
    expect((s.song!.id, ready()), ('0', '00'));
    s.next(); await rest();
    expect(s.song!.id, '1', reason: 'the button still goes on');
  });

  test('mixed, and back in order, while one plays on', () async {
    await s.play(songs, from: 3); s.mix(true); await rest();
    final l = [for (final x in s.queue) x.id];
    expect((s.song!.id, s.place, player.opened), ('3', 0, 1));
    expect(l, isNot([for (final x in songs) x.id])); expect(l.toSet(), hasLength(8));
    expect(ready(), l.take(5).join());
    s.mix(false); await rest();
    expect((s.song!.id, s.place, ready()), ('3', 3, '34567'));
    expect(player.opened, 1);
  });

  test('the queue changes', () async {
    await s.play(songs.sublist(0, 4));
    await s.add([songs[6]], next: true); await s.add([songs[7]]); await rest();
    expect((queue(), ready()), ('061237', '06123'));
    s.move(0, 3); await rest();
    expect((s.song!.id, s.place, ready()), ('0', 3, '037'));
    s.remove(0); await rest(); expect((s.song!.id, s.place, player.opened), ('0', 2, 1));
    s.remove(2); await rest(); expect((s.song!.id, player.opened), ('3', 2));
    s..remove(9)..remove(-1)..move(0, 50)..goTo(-3);
    while (s.queue.isNotEmpty) { s.remove(0); }
    await rest(); expect((s.song, s.playing), (null, false));
    s..toggle()..next()..previous();
  });

  test('one that is broken is left out, and Home that is away is said once', () async {
    broken = {'1'};
    await s.play(songs, from: 1); await rest(); await rest();
    expect((s.song!.id, s.problem, s.playing), ('2', null, true));
    broken = {for (final x in songs) x.id};
    await s.play(songs, from: 0); for (var i = 0; i < 9; i++) { await rest(); }
    expect((s.playing, s.problem), (true, null), reason: 'those with a ticket still play');
    await s.stop();
    final other = [for (var i = 20; i < 28; i++) Song(id: '$i', name: 'x')]; broken = {for (final x in other) x.id};
    await s.play(other); for (var i = 0; i < 9; i++) { await rest(); }
    expect((s.playing, s.waiting, s.problem), (false, false, 'This cannot be played now.'));
    broken = {}; s.toggle(); await rest(); await rest();
    expect((s.playing, s.problem), (true, null));
  });

  test('about as loud, and never louder than it was made', () {
    const a = Song(id: 'a', name: 'a', gain: -10, albumGain: -16), quiet = Song(id: 'b', name: 'b', gain: 5), usual = Song(id: 'u', name: 'u', gain: -4), none = Song(id: 'c', name: 'c');
    expect(Sound.loudness(a, album: false), closeTo(.501, .001)); expect(Sound.loudness(a, album: true), closeTo(.251, .001));
    expect((Sound.loudness(quiet, album: false), Sound.loudness(usual, album: false), Sound.loudness(none, album: true)), (1, 1, 1));
    expect(Sound.loudness(const Song(id: 'd', name: 'd', gain: -500), album: false), greaterThan(0));
  });

  testWidgets('previous, and silence after a while', (t) async {
    await s.play(songs, from: 2);
    player.seek(const Duration(seconds: 30)); s.previous();
    expect((s.song!.id, s.position), ('2', Duration.zero));
    s.previous(); await t.pump(); expect(s.song!.id, '1');
    s.sleep(const Duration(minutes: 5)); expect(s.sleeps, true);
    await t.pump(const Duration(minutes: 6));
    expect((s.playing, s.sleeps, s.song!.id), (false, false, '1'));
  });
}
