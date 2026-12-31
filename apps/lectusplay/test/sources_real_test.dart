@TestOn('linux')
@Timeout(Duration(seconds: 90))
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show ExternalLibrary;
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/real.dart';
import 'package:lectusplay/rust/frb_generated.dart';

import 'clean_up.dart';

// Media servers, folders, playlist files and links with the real library and the real core. The servers are tests/fake_jellyfin.py.
class Server {
  Server(this.port, this._p);
  final int port;
  final Process _p;
  String get at => 'http://127.0.0.1:$port';
  static Future<Server> start(String root, {bool emby = false}) async {
    final s = await ServerSocket.bind('127.0.0.1', 0), port = s.port;
    await s.close();
    final p = await Process.start('python3', ['$root/tests/fake_jellyfin.py'], environment: {'PORT': '$port', 'UDP': '0', if (emby) 'EMBY': '1'});
    unawaited(p.stderr.drain<void>());
    await p.stdout.transform(utf8.decoder).firstWhere((l) => l.contains('ready'));
    return Server(port, p);
  }

  void stop() => _p.kill(ProcessSignal.sigkill);
  Future<dynamic> tell(String path) async {
    final c = HttpClient();
    try { return jsonDecode(await (await (await c.getUrl(Uri.parse('$at/test/$path'))).close()).transform(utf8.decoder).join()); } finally { c.close(force: true); }
  }

  Future<Map> state(String user) async => ((await tell('state'))['data'] as Map)[user] as Map? ?? {};
}

late final String root;
late final Server jelly, emby;
final _dirs = <Directory>[];
Directory folder() { final d = Directory.systemTemp.createTempSync('lectusplay-src'); _dirs.add(d); return d; }

Future<SignIn> login(Real l, Server s, {String user = 'ada', String password = 'lamp'}) async {
  final d = l.door(), p = await d.look('127.0.0.1:${s.port}');
  return SignIn.other(Source.media(p, await d.signIn(p, user, password)));
}

Future<Real> joined(Server s, {Directory? dir, String user = 'ada', String password = 'lamp'}) async {
  final l = await Real.start(dir ?? folder());
  final steps = await l.signIn(await login(l, s, user: user, password: password)).toList();
  expect(steps.last.where((x) => x.failed).map((x) => x.note), isEmpty);
  return l;
}

Future<void> until(FutureOr<bool> Function() ok, [String what = '']) async {
  final end = DateTime.now().add(const Duration(seconds: 20));
  while (!await ok()) { if (DateTime.now().isAfter(end)) fail('waited too long: $what'); await Future<void>.delayed(const Duration(milliseconds: 20)); }
}

Future<int> answer(Playing p) async {
  final c = HttpClient();
  try { final q = await c.getUrl(Uri.parse(p.url)); p.headers.forEach(q.headers.set); return (await q.close()).statusCode; } finally { c.close(force: true); }
}

Future<Item> film(Real l, String name) async => l.item((await l.find(name)).movies.firstWhere((i) => i.name == name).id);

void main() {
  setUpAll(() async {
    var d = Directory(Platform.environment['LECTUSPLAY_ROOT'] ?? Directory.current.path);
    while (!File('${d.path}/tests/fake_tv.py').existsSync()) { d = d.parent; }
    root = d.path;
    await RustLib.init(externalLibrary: ExternalLibrary.open(Platform.environment['LECTUSPLAY_BRIDGE'] ?? '$root/apps/lectusplay/rust/target/release/liblectusplay_bridge.so'));
    jelly = await Server.start(root);
    emby = await Server.start(root, emby: true);
  });
  tearDownAll(() {
    jelly.stop(); emby.stop();
    for (final d in _dirs) { cleanUp(d); }
  });
  setUp(() async { await jelly.tell('reset'); await emby.tell('reset'); });
  tearDown(() async { deck.close(); await deck.quiet(); });

  for (final e in [false, true]) {
    group(e ? 'Emby' : 'Jellyfin', () {
      Server server() => e ? emby : jelly;

      test('signs in, and its titles are there with places and marks', () async {
        final dir = folder(), l = await joined(server(), dir: dir), s = l.services.single;
        expect([s.kind, s.about, s.channels, s.movies, s.shows, s.on], [e ? 'emby' : 'jellyfin', 'ada', 3, 10, 2, true]);
        await until(() => l.resume.length == 2, 'places');
        expect({for (final r in l.resume) r.item.name: (r.part * 100).round()}, {'Nosferatu': 32, "The Keeper's Log": isA<int>()});
        expect(l.resume.firstWhere((r) => r.item.kind == Kind.show).episode!.number, 2);
        expect(l.watchedAll((await film(l, 'Safety Last!')).id), true);
        expect((await l.guide((await l.channels()).first)).where((p) => p.on(DateTime.now())), hasLength(1));
        // It is all there again without asking, and the file is not to be read by others.
        await l.settled();
        final again = await Real.start(dir);
        expect([again.services.single.movies, again.resume.length], [10, 2]);
        expect(File('${dir.path}/lectusplay.json').statSync().mode & 0x3f, 0);
      });

      test('a film with versions, smaller streams, subtitles, parts and chapters', () async {
        final l = await joined(server()), m = await film(l, 'Metropolis');
        expect(m.versions, hasLength(2));
        expect(m.minutes, 149);
        final whole = await l.open(item: m, version: m.versions.last), small = await l.inSize(whole, 4000000);
        expect([whole.more!.makes, whole.more!.bits > 0, whole.more!.who], [true, true, 'your server']);
        expect([small.url.contains('.m3u8'), small.more!.converted, small.version!.id, small.item!.id], [true, true, whole.version!.id, m.id]);
        final back = await l.inSize(small, 0);
        expect([back.more!.converted, Uri.parse(back.url).path], [false, Uri.parse(whole.url).path]);
        expect(await answer(small), 200);
        final g = await l.open(item: await film(l, 'The General'));
        expect(await answer(g), 200);
        expect(g.item!.times, allOf(contains('introstartms='), contains('creditsstartms=')));
        expect(g.more!.chapters.length, greaterThan(2));
        final c = await l.open(item: await film(l, 'Charade'));
        expect(c.more!.subtitles.single.language, 'fr');
        final show = (await l.find("Keeper's Log")).shows.single, p = await l.open(item: show);
        expect([p.episode!.season, p.episode!.number, p.from.inMinutes], [1, 2, 12]);
        expect(p.episode!.times, contains('introendms=15000'));
        final live = await l.open(channel: (await l.channels()).firstWhere((c) => c.name == 'Pitch One'));
        expect([live.live, await answer(live)], [true, 200]);
      });

      test('a place that 0.3.0 kept in a smaller stream goes on in the film itself', () async {
        final dir = folder(), l = await joined(server(), dir: dir), m = await film(l, 'Metropolis'), second = m.versions.last;
        l.watched(await l.open(item: m, version: second), const Duration(minutes: 40), const Duration(minutes: 149));
        await l.settled();
        final f = File('${dir.path}/lectusplay.json'), text = f.readAsStringSync();
        expect(text, contains('"version":"${second.id}"'));
        f.writeAsStringSync(text.replaceAll('"version":"${second.id}"', '"version":"${second.id}~4000000"'));
        final again = await Real.start(dir), p = await again.open(item: await film(again, 'Metropolis'));
        expect([p.version!.id, p.from.inMinutes, p.more!.converted], [second.id, 40, false]);
      });

      test('the server hears what plays, and what is marked and forgotten', () async {
        final l = await joined(server());
        await until(() => l.resume.length == 2);
        final f = await film(l, 'Sherlock Jr.'), id = f.id.split(':').last;
        deck.play(await l.open(item: f));
        await until(() => deck.ready && deck.engine!.playing);
        deck.engine!.seek(const Duration(minutes: 20));
        await until(() async => ((await jelly2(server(), 'state'))['sessions'] as Map).isNotEmpty, 'the start');
        deck.engine!.pause();
        await until(() async { final at = ((await server().state('ada'))[id] as Map?)?['pos'] as num? ?? 0; return at >= 1200 && at < 1210; }, 'the pause');
        deck.engine!.seek(const Duration(minutes: 30));
        await Future<void>.delayed(const Duration(milliseconds: 700));
        deck.close();
        await until(() async => ((await server().state('ada'))[id] as Map?)?['pos'] == 1800, 'the end');
        l.mark(f, true);
        await until(() async => ((await server().state('ada'))[id] as Map?)?['played'] == true, 'seen');
        l.mark(f, false);
        await until(() async => ((await server().state('ada'))[id] as Map?)?['played'] != true, 'not seen');
        final n = l.resume.firstWhere((r) => r.item.name == 'Nosferatu');
        l.forget(n);
        await until(() async => ((await server().state('ada'))[n.item.id.split(':').last] as Map?)?['pos'] == 0, 'forgotten');
        final log = jsonEncode(await server().tell('log'));
        expect(log, isNot(contains('lamp')));
      });

      test('what was watched elsewhere comes at the next look; what is newer here stays', () async {
        final l = await joined(server());
        await until(() => l.resume.length == 2);
        final d = await film(l, 'Detour');
        await server().tell('set?user=ada&id=${d.id.split(':').last}&pos=900&played=0');
        await l.begin();
        expect(l.resume.first.item.name, 'Detour');
        expect((await l.open(item: d)).from.inMinutes, 15);
        // Somebody else watches: their places are their own.
        l.clearHistory();
        await l.begin();
        expect(l.resume, isEmpty);
      });
    });
  }

  test('signed out, wrong and gone servers are told in plain words, never with the token', () async {
    final l = await joined(jelly), d = l.door();
    await expectLater(d.signIn(await d.look(jelly.at), 'ada', 'nope'), throwsA(allOf(isA<String>(), contains('password'), isNot(contains('nope')))));
    await expectLater(d.look('127.0.0.1:9'), throwsA(contains('No answer from 127.0.0.1')));
    await jelly.tell('revoke');
    final f = (await l.find('Metropolis')).movies.first;
    await expectLater(l.open(item: f), throwsA(contains('Sign in again')));
    final steps = await l.update(l.services.single.id).toList();
    expect(steps.last.single.failed, true);
    expect(l.services.single.movies, 10); // what was there stays
    // Signing in again is the same service.
    await l.signIn(await login(l, jelly)).toList();
    expect(l.services, hasLength(1));
    expect(await answer(await l.open(item: f)), 200);
  });

  test('two people of one server, and a code instead of a password', () async {
    final l = await joined(jelly), d = l.door(), p = await d.look(jelly.at);
    expect(await d.quickThere(p), true);
    final code = await d.quickStart(p), pass = d.quickWait(p);
    await jelly.tell('approve?code=$code&user=bo');
    await l.signIn(SignIn.other(Source.media(p, (await pass)!))).toList();
    expect([for (final s in l.services) (s.name, s.on)], [('Living room shelf', true), ('Living room shelf, bo', true)]);
    expect((await l.find('Metropolis')).movies, hasLength(1)); // versions of one film
    final wait = d.quickWait(p);
    d.stop();
    await wait.timeout(const Duration(seconds: 5), onTimeout: () => null).catchError((_) => null);
    l.remove(l.services.last.id);
    expect(l.services, hasLength(1));
  });

  test('a folder: films, episodes, subtitles beside them, and what is new at the next look', () async {
    final d = folder();
    void put(String name) => File('${d.path}/$name')..createSync(recursive: true)..writeAsStringSync('1\n00:00:01,000 --> 00:00:02,000\nHello\n');
    for (final n in ['Nosferatu.1922.1080p.mkv', 'Nosferatu.1922.1080p.en.srt', "The Keeper's Log/Season 1/S01E01 Fog Signal.mkv", "The Keeper's Log/Season 1/S01E02 Low Water.mkv"]) { put(n); }
    final l = await Real.start(folder()), steps = await l.signIn(SignIn.other(Source.folder(d.path))).toList();
    expect([for (final s in steps.last) '${s.name} ${s.note}'.trim()], ['Folder', 'Movies 1', 'Shows 1']);
    expect([l.services.single.kind, l.services.single.about], ['folder', d.path]);
    final p = await l.open(item: await film(l, 'Nosferatu'));
    expect([p.url, p.more!.subtitles.single.language], ['${d.path}/Nosferatu.1922.1080p.mkv', 'en']);
    final show = (await l.find('Keeper')).shows.single;
    expect([for (final e in await l.episodes(show, 1)) e.name], ['Fog Signal', 'Low Water']);
    expect((await l.open(item: show, episode: (await l.episodes(show, 1)).last)).url, endsWith('S01E02 Low Water.mkv'));
    put('Detour (1945).mp4');
    await l.begin();
    expect((await l.find('Detour')).movies, hasLength(1));
    // The disk is away: what is known stays, and the reason is told.
    final away = d.renameSync('${d.path}-away');
    _dirs.add(away);
    await l.begin();
    expect(l.services.single.movies, 2);
    await expectLater(l.open(item: await film(l, 'Detour')), throwsA(contains('Is its disk connected?')));
  });

  test('a playlist file is kept as a copy, and read anew where it was', () async {
    final d = folder(), f = File('${d.path}/My channels.m3u')..writeAsStringSync('#EXTM3U\n#EXTINF:-1 group-title="News",Harbour News\nhttp://tv.example.com/1.ts\n');
    final l = await Real.start(folder());
    await l.signIn(SignIn.other(Source.file(f.path))).toList();
    expect([l.services.single.name, l.services.single.kind, l.services.single.channels], ['My channels', 'file', 1]);
    f.writeAsStringSync('#EXTINF:-1 group-title="News",Pitch One\nhttp://tv.example.com/2.ts\n', mode: FileMode.append);
    await l.update(1).drain<void>();
    expect(l.services.single.channels, 2);
    f.deleteSync();
    await l.update(1).drain<void>();
    expect(l.services.single.channels, 2);
    expect((await l.open(channel: (await l.channels()).first)).url, startsWith('http://tv.example.com/'));
    final bad = File('${d.path}/x.txt')..writeAsStringSync('nothing');
    expect((await l.signIn(SignIn.other(Source.file(bad.path))).toList()).last.single.failed, true);
    expect(l.services, hasLength(1));
  });

  test('links are kept, play, and go', () async {
    final l = await Real.start(folder());
    await l.keepLink(const Link('Harbour cam', 'https://cam.example.com/live.m3u8', live: true));
    await l.keepLink(const Link('Detour 1945', 'https://films.example.com/d.mp4'));
    expect([l.services.single.kind, l.services.single.channels, l.services.single.movies, l.links.length], ['link', 1, 1, 2]);
    expect((await l.open(item: await film(l, 'Detour'))).url, 'https://films.example.com/d.mp4');
    expect((await l.open(channel: (await l.channels()).single)).live, true);
    await l.keepLink(l.links.first, on: false);
    expect([l.services.single.channels, l.services.single.movies], [0, 1]);
    await l.keepLink(l.links.first, on: false);
    expect(l.services, isEmpty);
  });

  test('a TV service, a media server and a folder are on together', () async {
    final l = await joined(jelly), d = folder();
    File('${d.path}/Nosferatu (1922).mkv').writeAsStringSync('x');
    await l.signIn(SignIn.other(Source.folder(d.path))).toList();
    expect([for (final s in l.services) s.on], [true, true]);
    // One title with a version from each.
    expect((await film(l, 'Nosferatu')).versions, hasLength(2));
    l.use(l.services.first.id, false);
    expect([for (final s in l.services) s.on], [false, true]);
  });
}

Future<Map> jelly2(Server s, String path) async => await s.tell(path) as Map;
