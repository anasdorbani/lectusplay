import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/engines/media3.dart';
import 'package:lectusplay/engines/mpv.dart' show sizesOf;
import 'package:lectusplay/engines/steady.dart';
import 'package:lectusplay/main.dart';
import 'package:lectusplay/screens/player.dart';

/// A player that only writes down what it is asked.
class Dry extends Steady {
  final log = <String>[];
  int open_ = 0, most = 0;
  Duration slow = Duration.zero;
  Duration clock = Duration.zero;
  @override
  Duration get since => clock;
  void told(int position, int ahead, {int back = 0}) { at(position: Duration(seconds: position), ahead: Duration(seconds: ahead), behind: Duration(seconds: back)); }
  void first() => pictured();
  void anew() => afresh();
  Future<void> nothing(int n) async { for (var i = 0; i < n; i++) { await Future<void>.value(); } }

  @override
  Future<void> load(Duration from) async { log.add('load $url ${from.inSeconds}'); open_++; if (open_ > most) most = open_; }
  @override
  Future<void> unload() async { if (slow > Duration.zero) await Future<void>.delayed(slow); if (open_ > 0) { open_--; log.add('unload'); } }
  @override
  void run(bool on) => log.add('run $on');
  @override
  void jump(Duration to) => log.add('jump ${to.inSeconds}');
  @override
  void loudness(double v) {}
  @override
  void pace(double v) {}

  void plays(int second, {int of = 0}) { pictured(); at(position: Duration(seconds: second), length: Duration(seconds: of)); }
  void breaks([int code = 0, bool strange = false]) => lost(code: code, strange: strange);
  void ends() => finished();

  @override
  List<Track> get sounds => const [];
  @override
  List<Track> get subtitles => const [];
  @override
  Track? get sound => null;
  @override
  Track? get subtitle => null;
  @override
  void chooseSound(Track track) {}
  @override
  void chooseSubtitle(Track? track) {}
  @override
  Size? get size => null;
  @override
  double get frames => 0;
  @override
  int get bits => 0;
  @override
  String get pictureCodec => '';
  @override
  String get soundCodec => '';
  @override
  Widget view({BoxFit? fit}) => const SizedBox.expand();
}

void main() {
  testWidgets('another size opens the same place again, one connection at a time', (t) async {
    final e = Dry();
    await e.open('http://x/film', Duration.zero); e.first(); e.told(50, 20);
    e.log.clear();
    e.anew(); await t.pump(); await t.pump();
    expect(e.log, ['unload', 'load http://x/film 50']);
    expect((e.most, e.position.inSeconds, e.waiting), (1, 50, true));
    e.anew(); await e.stop(); await t.pump(const Duration(seconds: 1));
    expect(e.open_, 0, reason: 'stopped meanwhile: it stays closed');
    e.dispose();
  });

  test('the sizes of an HLS stream, as mpv tells them', () {
    final l = sizesOf('[{"id":0,"title":"Bitrate: 600 kbps (h264 [High] 640x360 25 fps)","metadata":{"variant_bitrate":"600000"}},{"id":1,"title":"Bitrate: 1.800 Mbps (h264 [High] 1280x720 25 fps)","metadata":{"variant_bitrate":"1800000"}}]');
    expect([for (final s in l) (s.id, sizeName(s.high, s.bits))], [('1', '720p, 1.8 Mbit'), ('0', '360p, 0.6 Mbit')]);
    expect(sizesOf('[{"id":0,"title":"Director’s cut","metadata":{}}]'), isEmpty);
    expect(sizesOf(''), isEmpty);
  });

  testWidgets('how far a channel is behind', (t) async {
    final e = Dry()..clock = const Duration(minutes: 3);
    await e.open('http://x/live', Duration.zero, live: true);
    e.first(); e.told(100, 12);
    expect(e.late, Duration.zero, reason: 'what comes at once with the start is not behind');
    e.clock += const Duration(seconds: 40); e.told(140, 2, back: 40);
    expect(e.late, Duration.zero);
    e.clock += const Duration(seconds: 30); e.told(140, 32, back: 40);
    expect(e.late.inSeconds, 30, reason: 'a pause');
    e.seek(const Duration(seconds: 110));
    e.told(110, 62, back: 10);
    expect(e.late.inSeconds, 60, reason: 'wound back');
    e.told(110, 3);
    expect(e.late.inSeconds, 3, reason: 'never more than what is loaded after it');
    await e.open('http://x/film', Duration.zero); e.first(); e.clock += const Duration(minutes: 1); e.told(5, 60);
    expect(e.late, Duration.zero, reason: 'a film is never late');
    await e.stop(); e.dispose(); await t.pump(const Duration(seconds: 1));
  });

  group('steady', () {
    late Dry e;
    // Time only passes when the test says so.
    void steady(String name, Future<void> Function(WidgetTester t) body) => testWidgets(name, (t) async { e = Dry(); await body(t); await t.pump(const Duration(seconds: 1)); e.dispose(); });

    steady('a lost film opens again at the same place, after the old connection is closed', (t) async {
      unawaited(e.open('a', const Duration(seconds: 60))); await t.pump();
      expect((e.waiting, e.position.inSeconds), (true, 60));
      e.plays(65, of: 600);
      expect((e.waiting, e.playing), (false, true));
      e.breaks();
      expect((e.waiting, e.failure), (true, null));
      await t.pump(const Duration(seconds: 1));
      expect(e.log, ['load a 60', 'unload', 'load a 65']);
      expect(e.most, 1);
      unawaited(e.stop()); await t.pump();
    });

    steady('a film that is cut before its end is not finished, one at its end is', (t) async {
      unawaited(e.open('a', Duration.zero)); await t.pump();
      e.plays(300, of: 600); e.ends();
      expect(e.ended, isFalse);
      await t.pump(const Duration(seconds: 1));
      expect(e.log.last, 'load a 300');
      e.plays(598, of: 600); e.ends();
      expect((e.ended, e.playing, e.position.inSeconds), (true, false, 600));
      e.seek(Duration.zero); e.play();
      expect((e.ended, e.log.last), (false, 'run true'));
      unawaited(e.stop()); await t.pump();
    });

    steady('when nothing helps it closes the connection and says one sentence', (t) async {
      unawaited(e.open('a', Duration.zero)); await t.pump();
      for (var i = 0; i < 5; i++) { expect(e.failure, isNull); e.breaks(503); await t.pump(const Duration(seconds: 9)); }
      expect(e.failure, 'Your TV service has a problem. Try again in a few minutes.');
      expect((e.open_, e.most, e.waiting, e.playing), (0, 1, false, false));
    });

    steady('answers that will not change are said at once', (t) async {
      for (final (code, strange, words) in [(404, false, 'Another version may work'), (410, false, 'Another version may work')]) {
        unawaited(e.open('a', Duration.zero)); await t.pump();
        e.breaks(code, strange); await t.pump();
        expect(e.failure, contains(words));
        expect(e.open_, 0);
        unawaited(e.stop()); await t.pump();
      }
    });

    steady('what never showed a picture and can’t be read is tried twice', (t) async {
      unawaited(e.open('a', Duration.zero)); await t.pump();
      e.breaks(0, true); expect(e.failure, isNull); await t.pump(const Duration(seconds: 1));
      e.breaks(0, true); await t.pump();
      expect((e.failure, e.open_), ('This can’t be played here. Another version may work.', 0));
    });

    steady('a channel that has played gets half a minute, whatever comes back', (t) async {
      unawaited(e.open('a', Duration.zero, live: true)); await t.pump();
      e.plays(3);
      for (final (code, strange) in [(0, false), (204, false), (0, true), (0, true), (204, false)]) { e.breaks(code, strange); expect(e.failure, isNull); await t.pump(const Duration(seconds: 9)); }
      expect(e.log.last, 'load a 0');
      e.plays(1); expect((e.waiting, e.playing), (false, true));
      for (var i = 0; i < 8 && e.failure == null; i++) { e.breaks(204); await t.pump(const Duration(seconds: 9)); }
      expect((e.failure, e.open_, e.most), ('This channel isn’t sending a picture.', 0, 1));
    });

    steady('a service that still counts the last screen gets a minute', (t) async {
      unawaited(e.open('a', Duration.zero)); await t.pump();
      for (var i = 0; i < 4; i++) { e.breaks(458); expect(e.waiting, isTrue); await t.pump(const Duration(seconds: 9)); }
      e.plays(1); expect((e.failure, e.waiting), (null, false));
      expect(e.most, 1);
      unawaited(e.stop()); await t.pump();
    });

    steady('a channel that stands still is opened again, a paused one is not', (t) async {
      unawaited(e.open('c', Duration.zero, live: true)); await t.pump();
      e.plays(3);
      e.pause();
      expect(e.log.last, 'run false');
      e.play(); e.ends();                       // a channel has no end
      await t.pump(const Duration(seconds: 1));
      expect(e.log.sublist(3), ['unload', 'load c 0']);
      unawaited(e.stop()); await t.pump();
      expect(e.open_, 0);
    });

    steady('stopping in the middle of a new try leaves nothing open', (t) async {
      unawaited(e.open('a', Duration.zero)); await t.pump();
      e.plays(5, of: 100); e.slow = const Duration(milliseconds: 400); e.breaks();
      await t.pump(const Duration(milliseconds: 350));       // the new try is closing the old one
      var stopped = false;
      unawaited(e.stop().then((_) => stopped = true));
      expect(stopped, isFalse);
      await t.pump(const Duration(milliseconds: 500)); await t.pump(const Duration(milliseconds: 500));
      expect((stopped, e.open_, e.log.where((l) => l.startsWith('load')).length), (true, 0, 1));
      e.slow = Duration.zero;
    });
  });

  test('names of tracks and codecs', () {
    expect(trackName('eng', '', 6, 1), 'English, 5.1');
    expect(trackName('fre', 'Commentary', 2, 2), 'French, Commentary, stereo');
    expect(trackName('fr-CA', 'French (Canada)', 0, 2), 'French (Canada)');
    expect(trackName('', '', 2, 3), 'Sound 3, stereo');
    expect(trackName('und', '', 0, 1, sound: false), 'Subtitles 1');
    expect([for (final s in ['video/hevc', 'h264', 'audio/eac3', 'audio/mp4a-latm', 'audio/vnd.dts.hd', 'truehd', 'mpeg2video', 'xyz']) codecName(s)], ['HEVC', 'H.264', 'Dolby Digital Plus', 'AAC', 'DTS', 'Dolby TrueHD', 'MPEG-2', 'XYZ']);
  });

  testWidgets('the Android player: asks, hears, and draws', (t) async {
    final asked = <MethodCall>[];
    const channel = MethodChannel('lectusplay/player');
    final m = t.binding.defaultBinaryMessenger;
    m.setMockMethodCallHandler(channel, (c) async { asked.add(c); return c.method == 'make' ? 7 : null; });
    m.setMockMethodCallHandler(const MethodChannel('lectusplay/float'), (c) async => true);
    Future<void> hear(String what, Map<String, Object?> more) => m.handlePlatformMessage('lectusplay/player', const StandardMethodCodec().encodeMethodCall(MethodCall(what, {'id': (asked.first.arguments as Map)['id'], ...more})), (_) {});
    deck = Deck();
    final before = Engine.make;
    addTearDown(() { Engine.make = before; Steady.soundLanguage = Steady.subtitleLanguage = ''; });
    Media3Engine.start();
    final p = Playing('http://a/film.mkv', title: 'Metropolis', item: Demo.films[2], from: const Duration(minutes: 3), headers: const {'User-Agent': 'x'});
    await t.pumpWidget(LectusPlay(library: Demo(), home: PlayerScreen(p)));
    await t.pump(); await t.pump(const Duration(milliseconds: 300));
    expect([for (final c in asked) c.method], ['make', 'open']);
    expect(asked[1].arguments, containsPair('from', 180000));
    expect(asked[1].arguments, containsPair('title', 'Metropolis'));
    expect(find.byType(Texture), findsNothing);
    await hear('facts', {'width': 1920.0, 'height': 800, 'frames': 24.0, 'picture': 'video/hevc', 'sound': 'audio/eac3'});
    await hear('tracks', {'mute': true, 'sounds': [{'key': '1:0', 'language': 'en', 'title': '', 'channels': 6, 'on': true}, {'key': '2:0', 'language': 'fr', 'title': '', 'channels': 2, 'on': false}], 'subtitles': <Object?>[]});
    await hear('picture', {});
    await hear('tick', {'position': 181000, 'length': 5400000, 'ahead': 9000, 'bits': 1000});
    await hear('words', {'text': 'Said aloud', 'above': 'A sign', 'pictures': <Object?>[]});
    await t.pump(const Duration(milliseconds: 300)); await t.pump(const Duration(milliseconds: 300));
    final e = deck.engine! as Media3Engine;
    expect((e.position.inSeconds, e.length.inMinutes, e.pictureCodec, e.sound?.name), (181, 90, 'HEVC', 'English, 5.1'));
    expect(find.byType(Texture), findsOneWidget);
    expect(find.text('Said aloud'), findsOneWidget);
    expect(find.textContaining('can’t play the sound'), findsOneWidget);
    e.chooseSound(e.sounds[1]);
    expect((asked.last.method, (asked.last.arguments as Map)['key'], Steady.soundLanguage), ('sound', '2:0', 'fr'));
    await hear('on', {'on': false});                          // somebody calls
    expect(e.playing, isFalse);
    // Its small window shows the picture and nothing else.
    await m.handlePlatformMessage('lectusplay/float', const StandardMethodCodec().encodeMethodCall(const MethodCall('changed', true)), (_) {});
    await t.pump(); await t.pump();
    expect(find.byType(Texture), findsNWidgets(2));
    await m.handlePlatformMessage('lectusplay/float', const StandardMethodCodec().encodeMethodCall(const MethodCall('changed', false)), (_) {});
    await t.pump(); await t.pump();
    deck.close();
    await t.pump(); await t.pump();
    expect([for (final c in asked.reversed.take(2)) c.method], ['free', 'stop']);
    await t.pumpWidget(const SizedBox());
    await t.pump(const Duration(seconds: 5));
  });

  testWidgets('a player that got a playing engine neither opens nor closes it', (t) async {
    deck = Deck();
    final e = Dry(), p = Playing('c', title: 'Harbour', live: true, channel: Demo.all.first);
    unawaited(e.open('c', Duration.zero, live: true)); await t.pump();
    e.plays(1);
    await t.pumpWidget(LectusPlay(library: Demo(), home: Builder(builder: (c) => GestureDetector(onTap: () => Navigator.of(c).push(PageRouteBuilder<void>(pageBuilder: (_, _, _) => PlayerScreen(p, playing: e)))))));
    await t.tap(find.byType(GestureDetector)); await t.pump(); await t.pump(const Duration(milliseconds: 400));
    expect(find.byType(PlayerScreen), findsOneWidget);
    await t.sendKeyEvent(LogicalKeyboardKey.escape); await t.pump(); await t.pump(const Duration(milliseconds: 400)); await t.pump(const Duration(milliseconds: 400));
    expect(find.byType(PlayerScreen), findsNothing);
    expect(e.log, ['load c 0']);
    unawaited(e.stop()); await t.pump(); deck = Deck(); e.dispose();
    await t.pump(const Duration(seconds: 5));
  });
}
