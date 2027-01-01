import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/apple_way.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/engines/apple.dart';

// What plays here goes on over AirPlay, and comes back (lib/engines/apple.dart, lib/apple_way.dart).
class Usual extends StillEngine {
  static final all = <Usual>[];
  Usual() { all.add(this); }
  String url = '';
  Duration? from;
  bool still = false;
  @override
  Future<void> open(String url, Duration from, {bool live = false, String poster = '', Duration about = Duration.zero, Map<String, String> headers = const {}}) { this.url = url; this.from = from; still = false; return super.open(url, from, live: live, poster: poster, about: about, headers: headers); }
  @override
  void pause() { still = true; super.pause(); }
  @override
  Widget view({BoxFit? fit}) => const SizedBox();
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  const line = MethodChannel('lectusplay/apple');
  final asked = <(String, Map)>[];
  Future<void> told(String what, [Map<String, Object?> m = const {}]) => TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger.handlePlatformMessage(line.name, line.codec.encodeMethodCall(MethodCall(what, m)), (_) {});
  Future<void> beat() => Future<void>.delayed(const Duration(milliseconds: 30));

  setUp(() {
    asked.clear(); Usual.all.clear();
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    Engine.make = Usual.new;
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger.setMockMethodCallHandler(line, (c) async { asked.add((c.method, c.arguments as Map? ?? const {})); return c.method == 'can' ? {'air': true, 'float': true} : null; });
    AppleEngine.start();
  });
  tearDown(() { debugDefaultTargetPlatformOverride = null; });

  test('over AirPlay from the same second, the next title too, and back', () async {
    final d = Deck(), lib = Demo();
    addTearDown(d.dispose);
    deck.close();
    await deck.quiet();
    await beat();
    expect([AppleEngine.can, AppleEngine.floats], [true, true]);
    Playing film(String n, [int from = 0]) => Playing('https://films.example/$n', title: n, item: Demo.films.first, from: Duration(seconds: from));
    deck.play(film('a.mkv', 100));
    await beat(); await deck.quiet();
    final first = Usual.all.single;
    final at = first.position;
    expect(at.inSeconds, greaterThanOrEqualTo(99));

    Future<Way> way(Playing p) async => p.url.endsWith('b.mkv') ? throw 'no' : (url: '${p.url}.m3u8', headers: const <String, String>{});
    deck.over(AppleEngine.new, await way(deck.playing!), way);
    await beat(); await deck.quiet();
    final open = asked.lastWhere((a) => a.$1 == 'open').$2;
    expect([open['url'], (open['from'] as double) >= 99, open['on']], ['https://films.example/a.mkv.m3u8', true, true]);
    expect(deck.ready, true);

    await told('picture');
    await told('away', {'name': 'Living room'});
    await told('tick', {'position': 140.0, 'length': 5400.0, 'ahead': 20.0, 'back': 0.0, 'bits': 4000000.0});
    expect([deck.engine!.elsewhere, deck.engine!.position.inSeconds, deck.engine!.length.inMinutes], ['Living room', 140, 90]);
    await told('picked');
    await beat();
    expect(deck.engine, isA<AppleEngine>(), reason: 'it is over there, so it stays');

    // Somebody pressed pause there.
    await told('on', {'on': false});
    expect(deck.engine!.playing, false);
    await told('on', {'on': true});

    deck.play(film('c.mkv'));
    await beat(); await deck.quiet();
    expect(asked.lastWhere((a) => a.$1 == 'open').$2['url'], 'https://films.example/c.mkv.m3u8');
    // This one cannot go there.
    deck.play(film('b.mkv', 50));
    await beat(); await deck.quiet();
    expect([deck.engine, Usual.all.last.url, Usual.all.last.from!.inSeconds], [same(Usual.all.last), 'https://films.example/b.mkv', 50]);

    // The picture comes back: the usual player, from there.
    deck.over(AppleEngine.new, (url: 'https://films.example/b.mp4', headers: const {}), way);
    await beat(); await deck.quiet();
    await told('picture');
    await told('away', {'name': 'Living room'});
    await told('tick', {'position': 300.0, 'length': 5400.0, 'ahead': 20.0, 'back': 0.0, 'bits': 0.0});
    await told('on', {'on': false});
    await told('away', {'name': ''});
    await beat(); await deck.quiet();
    expect([Usual.all.last.url, Usual.all.last.from!.inSeconds, Usual.all.last.still], ['https://films.example/b.mkv', 300, true], reason: 'paused there, paused here');

    // It does not take it: back at once, with a word.
    deck.over(AppleEngine.new, (url: 'https://films.example/b.mp4', headers: const {}), way);
    await beat(); await deck.quiet();
    await told('lost', {'code': 0, 'strange': true});
    await beat(); await deck.quiet();
    expect([deck.engine is Usual, deck.word.contains('only plays here'), deck.word], [true, true, '']);
    deck.close();
    await deck.quiet();
    lib.dispose();
  });

  test('the address for it', () async {
    final lib = Demo();
    Future<String> to(String url, {bool live = false, Map<String, String> headers = const {}}) async { try { final w = await appleWay(lib, Playing(url, title: 'x', live: live, headers: headers)); return '${w.url}${w.headers.isEmpty ? '' : ' +'}'; } catch (e) { return '$e'; } }
    expect(await to('http://tv.example/movie/u/p/1.mp4'), 'http://tv.example/movie/u/p/1.mp4');
    expect(await to('http://tv.example/live/u/p/7.ts', live: true), 'http://tv.example/live/u/p/7.m3u8');
    expect(await to('http://tv.example/u/p/7', live: true), 'http://tv.example/live/u/p/7.m3u8');
    expect(await to('http://tv.example/movie/u/p/1.mkv'), contains('LectusPlay Home'));
    expect(await to('/films/a.mp4'), '/films/a.mp4');
    expect(await to('http://tv.example/a.m3u8', headers: {'User-Agent': 'x'}), 'http://tv.example/a.m3u8 +');
    final j = Uri.parse(await to('http://media.example/jf/Videos/12/stream?static=true&mediaSourceId=S&deviceId=D&playSessionId=P', headers: {'Authorization': 'MediaBrowser Client="LectusPlay", Token="T"'}));
    expect([j.path, j.queryParameters['MediaSourceId'], j.queryParameters['ApiKey'], j.queryParameters['PlaySessionId']], ['/jf/Videos/12/master.m3u8', 'S', 'T', 'P']);
    lib.dispose();
  });
}
