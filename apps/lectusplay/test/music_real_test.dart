@TestOn('linux')
@Timeout(Duration(seconds: 120))
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/music.dart';
import 'package:lectusplay/real.dart';
import 'package:lectusplay/sound.dart';

import 'clean_up.dart';
import 'home_library.dart' show core;

// What music asks, with the real core and the real LectusPlay Home, and small songs made here. Needs ffmpeg.
// Build both first: apps/r.sh lectusplay/rust cargo build --release, and apps/r.sh home cargo build --release

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  HttpOverrides.global = null;
  late final Directory root, all;
  late final Process home;
  late final Real ada;
  late final Music music;

  setUpAll(() async {
    root = await core();
    all = Directory.systemTemp.createTempSync('lectusplay-music');
    final made = await Process.run('python3', ['-c', 'import sys, pathlib; sys.path.insert(0, sys.argv[1]); from library_music_test import folder; folder(pathlib.Path(sys.argv[2]))', '${root.path}/tests', '${all.path}/files']);
    expect(made.exitCode, 0, reason: '${made.stderr}');
    final s = await ServerSocket.bind('127.0.0.1', 0), port = s.port; await s.close();
    // Never the usual port, never a look around for TVs, and nobody outside is asked.
    home = await Process.start('${root.path}/apps/home/target/release/lectusplay-home', ['--data', '${all.path}/data', '--port', '$port'], environment: {'HOME_FOUND_PORT': '0', 'HOME_SCREENS': 'off', 'HOME_OUTSIDE': 'http://127.0.0.1:9'});
    unawaited(home.stderr.drain<void>());
    await home.stdout.transform(utf8.decoder).firstWhere((l) => l.contains('running'));
    ada = await Real.start(Directory('${all.path}/ada'));
    ada.savePerson(ada.me.but(name: 'Ada'));
    await ada.home.join('127.0.0.1:$port');
    await ada.home.request('POST', '/v1/library/folders', {'name': 'Music', 'path': '${all.path}/files/music', 'kind': 'music'});
    music = Music(ada.home, () => ada.me.id);
    final end = DateTime.now().add(const Duration(seconds: 40));
    while ((await music.albums()).length < 2 || (await music.artists()).length < 2 || (await music.songsBy((await music.artists()).firstWhere((a) => a.name == 'Ida Marsh').id)).length < 2) {
      if (DateTime.now().isAfter(end)) fail('the songs did not come');
      await Future<void>.delayed(const Duration(milliseconds: 200));
    }
  });
  tearDownAll(() { home.kill(ProcessSignal.sigkill); cleanUp(all); });

  /// The first bytes, asked as a player does: with nothing but the address.
  Future<(int, String, List<int>)> bytes(String url) async {
    final c = HttpClient();
    try {
      final r = await (await c.getUrl(Uri.parse(url))).close();
      return (r.statusCode, '${r.headers.contentType}', await r.expand((b) => b).toList());
    } finally { c.close(force: true); }
  }

  test('albums, artists, songs and their words', () async {
    final a = (await music.albums()).firstWhere((a) => a.name == 'Low Tide');
    expect((a.artist, a.year), ('Ida Marsh', 1999));
    expect(await bytes(a.cover).then((b) => (b.$1, b.$2)), (200, 'image/jpeg'), reason: a.cover);
    final l = await music.songs(a.id);
    expect([for (final s in l) '${s.number} ${s.name}, ${s.artist}, ${s.length.inSeconds}'], ['1 First Water, Ida Marsh, 20', '2 Second Water, Ida Marsh, Tom Reed, 20']);
    expect(lengthOf(l), '2 songs, 40 s');
    final w = await music.words(l.first);
    expect([for (final x in w) '${x.at!.inMilliseconds} ${x.text}'], ['1500 The water comes', '4000 The water goes']);
    expect(await music.words(l.last), isEmpty);
    expect((await music.newest()).map((a) => a.name), contains('Night Bus'));
    expect(await music.loved(), isEmpty);
    expect((await music.mix(l.first.id)).first.id, l.first.id);
    expect((await music.albumsBy(a.by.first.id)).map((x) => x.name), ['Low Tide']);
  });

  test('tickets play without a token, and nobody is asked between songs', () async {
    final l = await music.songs((await music.albums()).firstWhere((a) => a.name == 'Low Tide').id);
    final player = StillSounder();
    Sounder.make = () => player;
    addTearDown(() => Sounder.make = StillSounder.new);
    final sound = Sound(music.tickets);
    addTearDown(sound.dispose);
    await sound.play(l, album: true);
    expect((sound.problem, player.cues.length), (null, 2));
    for (final c in player.cues) {
      final (code, sort, b) = await bytes(c.url);
      expect((code, sort, String.fromCharCodes(b.take(4))), (200, 'audio/flac', 'fLaC'), reason: c.url);
      expect((await bytes(c.picture)).$1, 200);
    }
    await expectLater(music.tickets([const Song(id: 'ffffffffffffffffffffffffffffffff', name: 'gone')]), throwsA(isA<NoSound>().having((e) => e.why, 'why', Fault.song)));
  });

  test('playlists and hearts', () async {
    final l = await music.songs((await music.albums()).firstWhere((a) => a.name == 'Low Tide').id);
    expect(await music.lists(), isEmpty);
    final id = await music.makeList('Sunday morning', [l.first]);
    await music.addTo(id, l); // the first is in it already
    Future<List<String>> inside() async => [for (final s in (await music.lists()).single.songs) s.name];
    expect(await inside(), ['First Water', 'Second Water']);
    await music.put(id, l.last, 0); expect(await inside(), ['Second Water', 'First Water']);
    await music.takeFrom(id, l.last); expect(await inside(), ['First Water']);
    await music.nameList(id, 'Monday'); expect((await music.lists()).single.name, 'Monday');
    await music.dropList(id); expect(await music.lists(), isEmpty);
    await music.makeList('Empty'); expect((await music.lists()).single.songs, isEmpty);

    await music.love(l.first.id, true); expect((await music.loved()).map((s) => s.name), ['First Water']);
    await music.love(l.first.id, false); expect(await music.loved(), isEmpty);
    final a = (await music.albums()).firstWhere((a) => a.name == 'Low Tide');
    await music.love(a.id, true); expect((await music.albumOf(a.id))!.loved, true);
    expect((await music.these([a.id])).single.name, 'Low Tide');
    expect((await music.about(Artist(id: a.by.first.id, name: ''))).name, 'Ida Marsh');
    await music.plays(l.first, const Duration(seconds: 5), on: true, over: false); await music.plays(l.first, const Duration(seconds: 20), on: false, over: true);
  });

  test('what was heard is counted, and a genre has its songs', () async {
    expect(await music.heard(), isEmpty);
    final l = await music.songs((await music.albums()).firstWhere((a) => a.name == 'Low Tide').id);
    // Heard for a moment only, then as if somebody had listened without Home.
    await music.plays(l.last, const Duration(seconds: 2), on: true, over: false); await music.plays(l.last, const Duration(seconds: 20), on: false, over: true);
    expect(await music.heard(), isEmpty);
    for (final s in [l.first, l.first, l.first, l.last]) { await music.wasHeard(s.id); }
    expect([for (final s in await music.heard()) '${s.name} ${s.plays}'], ['First Water 3', 'Second Water 1']);
    final g = await music.genres(); expect(g, isNotEmpty);
    for (final x in g) { expect(await music.songsOf(x.id), isNotEmpty, reason: x.name); expect(await music.mix(x.id), isNotEmpty, reason: x.name); }
    expect({for (final x in g) for (final a in await music.albumsOf(x.id)) a.name}, contains('Low Tide'));
  });

  test('a ticket goes the way the device reaches Home', () {
    expect(Music.from('http://100.64.0.2:18444', 'http://192.168.1.9:18444/s/ab/play.flac?x=1'), 'http://100.64.0.2:18444/s/ab/play.flac?x=1');
    expect(Music.from('https://home.example', 'http://192.168.1.9:18444/s/ab/play.flac'), 'https://home.example/s/ab/play.flac');
    expect(Music.from('http://a:1', ''), '');
    expect(Music.from('https://home.example/play', '/play/s/ab/play.flac'), 'https://home.example/play/s/ab/play.flac');
  });
}
