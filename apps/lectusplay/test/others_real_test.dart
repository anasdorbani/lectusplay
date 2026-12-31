@TestOn('linux')
@Timeout(Duration(minutes: 4))
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart' show listEquals;
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/real.dart';
import 'package:lectusplay/room_play.dart';
import 'package:lectusplay/screens/devices.dart' show homeOf;
import 'package:lectusplay/screens_out.dart';
import 'package:lectusplay/thing.dart';
import 'package:lectusplay/together.dart';

import 'clean_up.dart';
import 'home_library.dart' as own;

// Two apps in one room, and a film on a TV and a Chromecast: the real app, the real core and the real Home; only the screens are stand-ins (apps/cast/examples/stand.rs).
// Home looks for screens at the stand-ins only, and it runs where there is no network but this computer's own.
// A TV is never sent to 127.0.0.1, so the computer needs an address of a home as well, here on `lo`.
//   unshare -rn sh -c 'ip link set lo up; ip addr add 10.99.0.2/24 dev lo; ip route add default dev lo; LECTUSPLAY_HOME=.../lectusplay-home LECTUSPLAY_STAND=.../stand LECTUSPLAY_ROOT=... flutter test --no-pub test/others_real_test.dart'
final program = Platform.environment['LECTUSPLAY_HOME'], stand = Platform.environment['LECTUSPLAY_STAND'];

Future<void> until(FutureOr<bool> Function() f, Object Function() what, [int seconds = 30]) async {
  for (var i = 0; i < seconds * 20; i++) { if (await f()) return; await Future<void>.delayed(const Duration(milliseconds: 50)); }
  fail('${what()}');
}

/// A device with a player.
class Seat {
  Seat(this.lib) { rooms = Rooms(homeOf(lib), () => lib.me.id)..others = () => true; engine.open('x', Duration.zero, about: const Duration(minutes: 2)); engine.pause(); play = RoomPlay(rooms, engine: () => engine, ready: () => ready); _t = Timer.periodic(const Duration(milliseconds: 250), (_) => play.tick()); }
  final Real lib;
  final engine = StillEngine();
  bool ready = true;
  late final Rooms rooms;
  late final RoomPlay play;
  late final Timer _t;
  int get at => engine.position.inMilliseconds;
  void close() { _t.cancel(); rooms.front(false); rooms.dispose(); engine.dispose(); }
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  HttpOverrides.global = null;
  final alone = NetworkInterface.list().then((l) => l.every((i) => i.name == 'lo'));
  late Directory dir;
  late int port;
  Process? home, screens;
  late StreamIterator<String> said;
  late Real mia, leo;
  Future<Map<dynamic, dynamic>> done() async { screens!.stdin.writeln(); await said.moveNext(); return jsonDecode(said.current) as Map; }

  setUpAll(() async {
    if (program == null || stand == null || !await alone) return;
    await own.core();
    dir = Directory.systemTemp.createTempSync('lectusplay-others');
    void film(String to, int seconds) {
      File('${dir.path}/films/$to').parent.createSync(recursive: true);
      final r = Process.runSync('ffmpeg', ['-v', 'error', '-nostdin', '-y', '-f', 'lavfi', '-i', 'testsrc=s=320x180:r=12:d=$seconds', '-f', 'lavfi', '-i', 'sine=300:d=$seconds', '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-c:a', 'aac', '${dir.path}/films/$to']);
      if (r.exitCode != 0) fail('${r.stderr}');
    }
    film('The Copper Gate (1994)/The Copper Gate (1994).mp4', 120);
    for (var n = 1; n < 4; n++) { film('Lantern Street/Season 1/Lantern Street S01E0$n.mp4', 60); }
    screens = await Process.start(stand!, ['120000']);
    said = StreamIterator(screens!.stdout.transform(utf8.decoder).transform(const LineSplitter()));
    await said.moveNext();
    final at = jsonDecode(said.current) as Map, s = await ServerSocket.bind('127.0.0.1', 0);
    port = s.port;
    await s.close();
    home = await Process.start(program!, ['--data', '${dir.path}/data', '--port', '$port', '--films', '${dir.path}/films'], environment: {'HOME_OUTSIDE': 'http://127.0.0.1:9', 'HOME_FOUND_PORT': '0', 'HOME_SCREENS': '127.0.0.1:${at['ssdp']},127.0.0.1:${at['mdns']}'});
    unawaited(home!.stdout.drain<void>()); unawaited(home!.stderr.drain<void>());
    await until(() async { try { (await Socket.connect('127.0.0.1', port)).destroy(); return true; } on SocketException { return false; } }, () => 'Home does not begin');
    mia = await Real.start(Directory('${dir.path}/a')); leo = await Real.start(Directory('${dir.path}/b'));
    mia.savePerson(mia.me.but(name: 'Mia'));
    await mia.home.join('127.0.0.1:$port'); await leo.home.join('127.0.0.1:$port', code: (await mia.home.code()).digits);
    final p = mia.savePerson(const Person(name: 'Leo'))!;
    await mia.home.sync(); await leo.home.sync();
    leo.become(p.id);
    // As when they are open: whoever joined before Home had looked through its folder hears of the films when it has.
    for (final l in [mia, leo]) { l.home.front(true); }
    for (final l in [mia, leo]) { await until(() async => (await l.find('Copper')).movies.isNotEmpty && (await l.find('Lantern')).shows.isNotEmpty, () => 'the films of Home do not come'); }
  });
  tearDownAll(() async {
    if (home == null) return;
    home!.kill(ProcessSignal.sigkill); await home!.exitCode; screens!.kill(); await screens!.exitCode;
    for (final l in [mia, leo]) { l.home.front(false); }
    await mia.settled(); await leo.settled(); cleanUp(dir);
  });
  bool skips() { if (home != null) return false; markTestSkipped('needs LECTUSPLAY_HOME and LECTUSPLAY_STAND, and no network'); return true; }

  test('two apps in one room', () async {
    if (skips()) return;
    final a = Seat(mia), b = Seat(leo);
    addTearDown(() { a.close(); b.close(); });
    final film = await own.film(mia, 'The Copper Gate'), t = Thing.of(mia, item: film, length: const Duration(minutes: 2))!;
    a.rooms.front(true); b.rooms.front(true);
    b.ready = false;
    await a.rooms.begin(t, const Duration(seconds: 10), [leo.me.id]);
    expect(a.rooms.room!.asked, [leo.me.id]);
    await until(() => b.rooms.asks.isNotEmpty, () => 'nobody asks Leo');
    expect((b.rooms.asks.first.from, b.rooms.asks.first.title.name), (mia.me.id, 'The Copper Gate'));
    // The title means the same film in the other app.
    expect((await b.rooms.asks.first.title.open(leo)).item!.name, 'The Copper Gate');
    await b.rooms.join(b.rooms.asks.first.room);
    await until(() => a.rooms.room!.people.length == 2, () => 'Mia does not see Leo');
    // Leo's device still loads: the room waits.
    await until(() => listEquals(a.rooms.room!.waits, [leo.me.id]) && !a.engine.playing, () => 'it does not wait for Leo alone: ${a.rooms.room!.waits}, ${a.engine.playing}');
    b.ready = true;
    // The engine of the test goes in steps of a quarter of a second, so half a second is as near as they can be measured.
    bool same() => a.engine.playing && b.engine.playing && (a.at - b.at).abs() <= 500;
    await until(same, () => 'they do not play together: ${a.at} ${b.at} ${a.engine.playing} ${b.engine.playing} ${a.rooms.room!.waits}');
    expect(a.at, inInclusiveRange(9500, 25000));
    for (var i = 0; i < 12; i++) { await Future<void>.delayed(const Duration(milliseconds: 250)); expect((a.at - b.at).abs(), lessThanOrEqualTo(750)); }
    // One stops it for both.
    await b.rooms.say('pause', {'at': b.at});
    await until(() => !a.engine.playing && !b.engine.playing && (a.at - b.at).abs() < 100, () => 'not both stand: ${a.at} ${b.at}');
    expect((a.rooms.room!.saidWho, a.rooms.room!.saidWhat), (leo.me.id, 'pause'));
    // Moved while it stands, then on.
    await a.rooms.say('to', {'at': 80000});
    await until(() => (a.at - 80000).abs() < 100 && (b.at - 80000).abs() < 100, () => 'not both moved: ${a.at} ${b.at}');
    await a.rooms.say('go');
    await until(same, () => 'they do not go on: ${a.at} ${b.at}');
    // An episode for both.
    final show = await mia.item((await mia.find('Lantern')).shows.single.id), eps = await mia.episodes(show, 1);
    await a.rooms.say('title', {'title': Thing.of(mia, item: show, episode: eps[1])!.json, 'at': 0, 'step': a.rooms.room!.place.step});
    await until(() => b.rooms.room!.title.number == 2, () => 'the episode does not come');
    final p = await b.rooms.room!.title.open(leo);
    expect((p.item!.name, p.episode!.season, p.episode!.number), ('Lantern Street', 1, 2));
    // Leo leaves, Mia stays.
    await b.rooms.leave();
    await until(() => a.rooms.room!.people.length == 1, () => 'Leo is still there');
    await a.rooms.leave();
  });

  test('a film goes to a screen and comes back', () async {
    if (skips()) return;
    final film = await own.film(mia, 'The Copper Gate'), t = Thing.of(mia, item: film)!;
    for (final way in const ['dlna', 'chromecast']) {
      final s = Screens(homeOf(mia), () => mia.me.id)..front(true), other = Screens(homeOf(leo), () => leo.me.id)..front(true);
      addTearDown(() { s..front(false)..dispose(); other..front(false)..dispose(); });
      s.look();
      await until(() => !s.looking && s.all.isNotEmpty, () => 'no screens: ${s.problem}');
      s.rest();
      final to = s.all.where((x) => x.way == way).firstOrNull;
      // Both stand-ins stand on one computer, and Home shows only the better way of it.
      if (to == null) { expect(s.all, hasLength(1)); continue; }
      await s.play(to, [t.onScreen(mia)!], from: const Duration(seconds: 20), things: [t]);
      await until(() => s.now?.state == 'playing', () => 'it does not play: ${s.now?.state} ${s.now?.why}');
      var d = await done();
      final url = (way == 'dlna' ? (d['tv'] as Map)['url'] : (d['stick'] as Map)['url']) as String;
      expect((await own.get(url)).$1, 200, reason: url);
      expect(s.now!.at.inSeconds, inInclusiveRange(19, 26));
      // Another device sees it too, and may take the remote.
      other.look();
      await until(() => other.all.any((x) => x.now?.on ?? false), () => 'the other one does not see it');
      other.rest();
      await s.tell('pause'); await until(() => s.now!.state == 'paused', () => 'it does not stop');
      await s.tell('to', 60000); await until(() => (s.now!.at.inSeconds - 60).abs() < 3, () => 'it does not move: ${s.now!.at}');
      await s.tell('volume', .3); await until(() => ((s.now!.volume ?? 0) - .3).abs() < .02, () => 'the volume stays: ${s.now!.volume}');
      final at = s.now!.at;
      await s.tell('stop'); await until(() => !(s.now?.on ?? false), () => 'it is still on');
      d = await done();
      // Home wrote the place down for Mia, and her app has it as its own.
      await mia.home.sync();
      await until(() async { await mia.home.sync(); return ((await mia.open(item: film)).from - at).inSeconds.abs() < 4; }, () => 'the place did not come home', 10);
    }
  });

  test('the episodes that follow go along', () async {
    if (skips()) return;
    final s = Screens(homeOf(mia), () => mia.me.id)..front(true);
    addTearDown(() => s..front(false)..dispose());
    final show = await mia.item((await mia.find('Lantern')).shows.single.id), l = [for (final e in await mia.episodes(show, 1)) Thing.of(mia, item: show, episode: e)!];
    s.look(); await until(() => !s.looking && s.all.isNotEmpty, () => 'no screens'); s.rest();
    await s.play(s.all.first, [for (final t in l) t.onScreen(mia)!], things: l);
    await until(() => s.now?.state == 'playing', () => 'it does not play: ${s.now?.state} ${s.now?.why}');
    expect((s.now!.items.length, s.thing!.number), (3, 1));
    await s.tell('item', 1); await until(() => s.now!.item == 1 && s.now!.state == 'playing', () => 'the next one does not come');
    expect(s.thing!.number, 2);
    await s.tell('stop');
  });
}
