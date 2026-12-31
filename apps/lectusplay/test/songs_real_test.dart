@TestOn('linux')
@Timeout(Duration(minutes: 4))
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/listen.dart';
import 'package:lectusplay/loads.dart';
import 'package:lectusplay/loads_net.dart';
import 'package:lectusplay/music.dart';
import 'package:lectusplay/real.dart';
import 'package:lectusplay/sound.dart';

import 'clean_up.dart';
import 'home_library.dart' show core;
import 'loads_real_test.dart' show until;

// Songs to take along with the real app, the real core and the real Home. It takes Home away, so it only runs where there is no network but this computer's own, like loads_real_test.dart.
final program = Platform.environment['LECTUSPLAY_HOME'];

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  HttpOverrides.global = null;
  test('an album and a playlist along, without Home, and back', () async {
    if (program == null || (await NetworkInterface.list()).isNotEmpty) return markTestSkipped('needs LECTUSPLAY_HOME, and no network');
    final root = await core(), dir = Directory.systemTemp.createTempSync('lectusplay-songs'), data = Directory('${dir.path}/app');
    addTearDown(() => cleanUp(dir));
    final made = await Process.run('python3', ['-c', 'import sys, pathlib; sys.path.insert(0, sys.argv[1]); from library_music_test import folder; folder(pathlib.Path(sys.argv[2]))', '${root.path}/tests', '${dir.path}/files']);
    expect(made.exitCode, 0, reason: '${made.stderr}');
    final s = await ServerSocket.bind('127.0.0.1', 0), port = s.port; await s.close();
    Process? home;
    Future<void> start() async {
      home = await Process.start(program!, ['--data', '${dir.path}/data', '--port', '$port'], environment: {'HOME_FOUND_PORT': '0', 'HOME_SCREENS': 'off', 'HOME_OUTSIDE': 'http://127.0.0.1:9'});
      unawaited(home!.stderr.drain<void>());
      await home!.stdout.transform(utf8.decoder).firstWhere((l) => l.contains('running'));
    }
    Future<void> stop() async { home?.kill(ProcessSignal.sigkill); await home?.exitCode; home = null; }
    addTearDown(stop);
    await start();

    var l = await Real.start(data);
    await l.takeAlong(data, net: StillNet());
    await l.home.join('127.0.0.1:$port');
    await l.home.request('POST', '/v1/library/folders', {'name': 'Music', 'path': '${dir.path}/files/music', 'kind': 'music'});
    late StillSounder player;
    Sounder.make = () => player = StillSounder();
    addTearDown(() => Sounder.make = StillSounder.new);
    l.home.front(true); // as the open app does
    listen(l);
    await until(() async => (await music.albums()).length >= 2 && (await music.songsBy((await music.artists()).firstWhere((a) => a.name == 'Ida Marsh').id)).length >= 2, 'the songs do not come');
    final tide = (await music.albums()).firstWhere((a) => a.name == 'Low Tide'), bus = (await music.albums()).firstWhere((a) => a.name == 'Night Bus');
    final songs = await music.songs(tide.id), other = (await music.songs(bus.id)).first;
    final list = await music.makeList('Rain', [songs.last, other]);
    await until(() => l.services.any((s) => s.on), 'Home is no service yet');

    String all() => '${[for (final k in music.kept.all) '${k.song.name} ${k.state} ${k.waits} ${k.words}']}';
    await music.kept.take(songs, album: tide);
    await music.kept.take(await music.inList(list), list: (list, 'Rain'));
    await until(() => music.kept.all.length == 3 && music.kept.all.every((k) => k.here), 'the songs do not come along: ${all()}');
    expect(l.downs.list, isEmpty); expect([for (final k in music.kept.ofList(list)) k.song.name], [songs.last.name, other.name]);
    expect(File.fromUri(Uri.parse(music.kept.at(songs.first.id)!.song.cover)).existsSync(), true);
    expect(await music.heard(), isEmpty);
    // The words of the first song are fetched beside it.
    await until(() async => (await music.kept.words(songs.first)).length == 2, 'its words do not come');

    // Home is gone, and the app is opened anew.
    l.home.front(false); (l.downs as RealDowns).close(); await l.settled(); await stop();
    l = await Real.start(data);
    await l.takeAlong(data, net: StillNet());
    l.home.front(true); // as the open app does
    listen(l);
    await until(() => l.home.away, 'it does not see that Home is gone', 40);
    expect(music.away, true);
    expect([for (final a in await music.albums()) (a.name, a.artist, a.year)], [('Low Tide', 'Ida Marsh', 1999)]); expect([for (final a in await music.artists()) a.name], contains('Ida Marsh'));
    expect([for (final x in await music.lists()) (x.name, x.songs.length)], [('Rain', 2)]);
    final here = await music.songs(tide.id);
    expect([for (final x in here) (x.name, x.number, x.length.inSeconds)], [('First Water', 1, 20), ('Second Water', 2, 20)]);
    expect([for (final w in await music.words(here.first)) w.text], ['The water comes', 'The water goes']);
    await sound.play(here, album: true);
    expect((sound.problem, player.cues.length), (null, 2));
    for (final c in player.cues) { expect(String.fromCharCodes(File.fromUri(Uri.parse(c.url)).readAsBytesSync().take(4)), 'fLaC'); expect(c.url, endsWith('.flac')); }
    // Heard to its end. A second of the test is a second of listening, so the whole of it is said by hand.
    music.kept.heard(here.first); music.kept.heard(here.first);
    await sound.stop();

    // Home comes back, with another playlist: it hears what was played, and the songs follow the list.
    await start();
    await until(() async => !l.home.away, 'Home does not come back', 60);
    await until(() async => [for (final x in await music.heard()) (x.name, x.plays)].toString() == '[(First Water, 2)]', 'Home does not hear of it', 30);
    await music.takeFrom(list, other); await music.addTo(list, [here.first]);
    await (l.downs as RealDowns).songs.meet(now: true);
    expect([for (final k in music.kept.ofList(list)) k.song.name], [songs.last.name, songs.first.name], reason: all());
    expect(music.kept.at(other.id), null);

    // Away with the album: the playlist keeps its two songs. Without the playlist nothing is left, and no file either.
    await music.kept.drop(music.kept.ofAlbum(tide.id));
    expect(music.kept.all.length, 2);
    await music.dropList(list);
    await (l.downs as RealDowns).songs.meet(now: true);
    expect(music.kept.all, isEmpty);
    expect([for (final f in Directory('${data.path}/downloads').listSync(recursive: true)) if (f.path.endsWith('.flac')) f.path], isEmpty);
    expect(l.downs.list, isEmpty);
    // One song by itself, which Home does not have any more later.
    await music.kept.take([other]);
    await until(() => music.kept.at(other.id)?.state == DownState.here, 'one song: ${all()}');
    l.home.front(false); (l.downs as RealDowns).close(); await l.settled();
  });
}
