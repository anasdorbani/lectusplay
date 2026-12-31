@TestOn('linux')
@Timeout(Duration(minutes: 2))
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/limits.dart';
import 'package:lectusplay/real.dart';

import 'home_library.dart' as own;

// A child on a device of the whole home, with the real LectusPlay Home and small films made here.
// LECTUSPLAY_HOME=apps/home/target/release/lectusplay-home, as a whole path; without it there is nothing to try. Needs ffmpeg.
final String? program = Platform.environment['LECTUSPLAY_HOME'];

late final Process home;
late final Directory dir;
late String token;

/// The folder a child may not see.
late final String hidden;

Future<dynamic> ask(String method, String path, [Object? body]) async {
  final c = HttpClient();
  try {
    final q = await c.openUrl(method, Uri.parse('http://${own.at}$path'));
    if (token.isNotEmpty) q.headers.set('Authorization', 'Bearer $token');
    final b = body == null ? const <int>[] : utf8.encode(jsonEncode(body));
    q..contentLength = b.length..add(b);
    final r = await q.close(), text = await r.transform(utf8.decoder).join();
    if (r.statusCode != 200) throw '$method $path: ${r.statusCode} $text';
    return jsonDecode(text);
  } finally { c.close(force: true); }
}

Future<void> until(FutureOr<bool> Function() f, String what) async {
  for (var i = 0; i < 300; i++) { if (await f()) return; await Future<void>.delayed(const Duration(milliseconds: 100)); }
  fail(what);
}

void video(String to, int n) {
  File(to).parent.createSync(recursive: true);
  final r = Process.runSync('ffmpeg', ['-v', 'error', '-nostdin', '-f', 'lavfi', '-i', 'testsrc=s=320x180:r=10:d=${3 + n}', '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', to]);
  if (r.exitCode != 0) throw '${r.stderr}';
}

void main() {
  if (program == null) return test('a child with the real Home', () {}, skip: 'LECTUSPLAY_HOME is not set');
  setUpAll(() async {
    await own.core();
    dir = Directory.systemTemp.createTempSync('lectusplay-child');
    final films = '${dir.path}/films', other = '${dir.path}/late';
    video('$films/The Copper Gate (1994)/The Copper Gate (1994).mp4', 1);
    File('$films/The Copper Gate (1994)/movie.nfo').writeAsStringSync('<movie><title>The Copper Gate</title><year>1994</year><plot>A gate.</plot><mpaa>R</mpaa></movie>');
    video('$films/Paper Kites (2001)/Paper Kites (2001).mp4', 2);
    File('$films/Paper Kites (2001)/movie.nfo').writeAsStringSync('<movie><title>Paper Kites</title><year>2001</year><plot>Kites.</plot><mpaa>G</mpaa></movie>');
    video('$films/Lantern Street/Season 1/Lantern Street S01E01.mp4', 3);
    File('$films/Lantern Street/tvshow.nfo').writeAsStringSync('<tvshow><title>Lantern Street</title><year>2011</year><plot>A street.</plot><mpaa>TV-Y</mpaa></tvshow>');
    video('$other/Lantern Street/Season 1/Lantern Street S01E02.mp4', 4);
    File('$other/Lantern Street/tvshow.nfo').writeAsStringSync('<tvshow><title>Lantern Street</title><year>2011</year><mpaa>TV-Y</mpaa></tvshow>');
    File('$other/Lantern Street/Season 1/Lantern Street S01E02.nfo').writeAsStringSync('<episodedetails><title>After midnight</title><season>1</season><episode>2</episode></episodedetails>');
    video('$other/Paper Kites (2001) - Uncut.mp4', 5);

    final s = await ServerSocket.bind('127.0.0.1', 0), port = s.port;
    await s.close();
    own.at = '127.0.0.1:$port';
    home = await Process.start(program!, ['--data', '${dir.path}/data', '--port', '$port', '--films', films], environment: {'HOME_OUTSIDE': 'http://127.0.0.1:9', 'HOME_FOUND_PORT': '0', 'HOME_SCREENS': 'off'});
    unawaited(home.stdout.drain<void>()); unawaited(home.stderr.drain<void>());
    token = '';
    await until(() async { try { return (await ask('GET', '/v1/hello') as Map)['library'] == true; } on SocketException { return false; } }, 'Home does not begin');
    token = (await ask('POST', '/v1/join', {'device': {'id': 'a1a1a1a1a1a1a1a1', 'name': 'Hall', 'kind': 'computer'}}) as Map)['token'] as String;
    await ask('POST', '/v1/library/folders', {'name': 'Late', 'path': other, 'kind': 'mixed'});
    hidden = ((await ask('GET', '/v1/library') as Map)['folders'] as List).firstWhere((f) => (f as Map)['name'] == 'Late')['id'] as String;
    await until(() async { final l = await ask('GET', '/v1/library') as Map; return (l['scan'] as Map)['on'] == false && (l['counts'] as Map)['episodes'] == 2; }, 'Home does not find the films');
  });
  tearDownAll(() async { home.kill(ProcessSignal.sigkill); await home.exitCode; own.end(); dir.deleteSync(recursive: true); });

  test('neither sees nor plays what is not for them', () async {
    final l = await Real.start(await own.joined(token));
    expect((await l.signIn(SignIn.other(Source.home(l.homeName))).toList()).last.where((x) => x.failed), isEmpty);
    Future<List<String>> names(Kind k) async => [for (final i in await l.items(k)) i.name]..sort();
    Future<bool> plays(Future<Playing> f) async { try { await f; return true; } catch (_) { return false; } }
    expect(await names(Kind.movie), ['Paper Kites', 'The Copper Gate']);
    final gate = await own.film(l, 'The Copper Gate'), kites = await own.film(l, 'Paper Kites'), show = (await l.find('Lantern')).shows.single, e = await l.episodes(show, 1);
    expect([kites.versions.length, for (final x in e) x.name], [2, isNotEmpty, 'After midnight']);
    expect(await plays(l.open(item: show, episode: e.last)), true);

    final leo = l.savePerson(const Person(name: 'Leo', kids: true))!.id, sid = l.sidOf(l.services.single.id);
    l.setLimit(leo, const Limit({'age': 12}).withRule(sid, 1, false, [hidden]));
    await l.home.sync();
    l.become(leo);
    expect([await names(Kind.movie), await names(Kind.show)], [['Paper Kites'], ['Lantern Street']]);
    expect((await l.find('Copper')).movies, isEmpty);
    expect([for (final x in await l.episodes(show, 1)) x.number], [1]);
    // Of the film in both folders there is one version left.
    final one = await own.film(l, 'Paper Kites');
    expect(one.versions.length, lessThan(2));
    expect([for (final v in kites.versions) await plays(l.open(item: kites, version: v))].where((x) => x), hasLength(1));
    expect([await plays(l.open(item: gate)), await plays(l.open(item: show, episode: e.last)), await plays(l.open(item: show, episode: e.first)), await plays(l.open(item: one))], [false, false, true, true]);

    l.become('0');
    expect([await names(Kind.movie), (await l.episodes(show, 1)).length, await plays(l.open(item: gate))], [['Paper Kites', 'The Copper Gate'], 2, true]);
  });
}
