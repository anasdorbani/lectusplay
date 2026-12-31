@TestOn('linux')
@Timeout(Duration(minutes: 6))
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/limits.dart';
import 'package:lectusplay/loads_net.dart';
import 'package:lectusplay/real.dart';

import 'clean_up.dart';
import 'home_library.dart' as own;

// Films to take along with the real app, the real core and the real Home with its ffmpeg.
// It takes Home away, and an app without its Home looks for one: so it only runs where there is no network but this computer's own.
//   unshare -rn sh -c 'ip link set lo up; LECTUSPLAY_HOME=.../lectusplay-home LECTUSPLAY_ROOT=... flutter test --no-pub test/loads_real_test.dart'
final program = Platform.environment['LECTUSPLAY_HOME'];

Future<void> until(FutureOr<bool> Function() f, String what, [int seconds = 90]) async {
  for (var i = 0; i < seconds * 10; i++) { if (await f()) return; await Future<void>.delayed(const Duration(milliseconds: 100)); }
  fail(what);
}

void video(String to, {int seconds = 4, int tone = 1, String? words}) {
  File(to).parent.createSync(recursive: true);
  final r = Process.runSync('ffmpeg', ['-v', 'error', '-nostdin', '-y', '-f', 'lavfi', '-i', 'testsrc=s=640x360:r=12:d=$seconds', '-f', 'lavfi', '-i', 'sine=${tone * 200}:d=$seconds', if (words != null) ...['-i', words], '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-c:a', 'aac', if (words != null) ...['-c:s', 'srt'], to]);
  if (r.exitCode != 0) fail('${r.stderr}');
}

/// What an iPhone does while the app sleeps, as ios/Runner/Loads.swift asks for it.
class Sleeper extends StillNet {
  Sleeper(this.inbox, int k) : super(k);
  final Directory inbox;
  final had = <Map<String, Object>>[], files = <Map<String, Object>>[];
  @override
  bool get alone => true;
  @override
  Future<void> hand(List<Map<String, Object>> l, {required bool wifiOnly}) async => had.addAll(l);
  @override
  Future<void> drop(String id) async => had.removeWhere((h) => h['id'] == id);
  @override
  Future<Map<Object?, Object?>> brought() async { final f = [...files]; files.clear(); return {'files': f, 'running': [for (final h in had) {'id': h['id'], 'have': h['have']}]}; }
  Future<void> work() async {
    final c = HttpClient();
    for (final h in had) {
      final q = await c.getUrl(Uri.parse(h['url'] as String));
      (h['headers'] as Map).forEach((k, v) => q.headers.set('$k', '$v'));
      if (h['have'] as int > 0) { q.headers.set('Range', 'bytes=${h['have']}-'); q.headers.set('If-Range', h['tag'] as String); }
      final a = await q.close(), to = File('${inbox.path}/${h['id']}.film');
      await a.pipe(to.openWrite());
      File('${inbox.path}/${h['id']}.json').writeAsStringSync('{}');
      files.add({'id': h['id']!, 'file': to.path, 'code': a.statusCode, 'range': a.headers.value('content-range') ?? '', 'tag': a.headers.value('etag') ?? ''});
    }
    c.close(force: true);
    had.clear();
  }
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  HttpOverrides.global = null;
  final alone = NetworkInterface.list().then((l) => l.isEmpty);
  late Directory dir;
  late int port;
  Process? home;
  Future<void> start() async {
    home = await Process.start(program!, ['--data', '${dir.path}/data', '--port', '$port', '--films', '${dir.path}/films'], environment: {'HOME_OUTSIDE': 'http://127.0.0.1:9', 'HOME_FOUND_PORT': '0', 'HOME_SCREENS': 'off'});
    unawaited(home!.stdout.drain<void>()); unawaited(home!.stderr.drain<void>());
    await until(() async { try { (await Socket.connect('127.0.0.1', port)).destroy(); return true; } on SocketException { return false; } }, 'Home does not begin');
  }
  Future<void> stop() async { home?.kill(ProcessSignal.sigkill); await home?.exitCode; home = null; }
  setUpAll(() async { if (program != null && await alone) await own.core(); });
  tearDownAll(() async { await stop(); });

  test('a house without internet: Home answers, though the system sees no network', () async {
    if (program == null || !await alone) return markTestSkipped('needs LECTUSPLAY_HOME, and no network');
    dir = Directory.systemTemp.createTempSync('lectusplay-inside');
    addTearDown(() => cleanUp(dir));
    addTearDown(stop);
    video('${dir.path}/films/The Copper Gate (1994)/The Copper Gate (1994).mp4');
    final s = await ServerSocket.bind('127.0.0.1', 0);
    port = s.port;
    await s.close();
    await start();
    final data = Directory('${dir.path}/app');
    // The real look at the network: there is only this computer's own.
    var l = await Real.start(data);
    await l.takeAlong(data, net: Net());
    final seen = <bool>[];
    void hear() => seen.add(l.downs.alone);
    l.downs.addListener(hear);
    await l.home.join('127.0.0.1:$port');
    await until(() async => (await l.find('Copper')).movies.isNotEmpty, 'the films of Home do not come');
    await (l.downs as RealDowns).reach();
    expect((l.downs.alone, seen.contains(true)), (false, false));
    // Taking along works too, for Home is all it needs.
    final gate = await own.film(l, 'The Copper Gate');
    await l.downs.take(gate, size: 0);
    await until(() => l.downs.of(gate)?.here ?? false, 'it does not come: ${[for (final d in l.downs.list) '${d.state} ${d.waits} ${d.words}']}', 60);

    // Opened anew while Home runs.
    (l.downs as RealDowns).close();
    await l.settled();
    l = await Real.start(data);
    await l.takeAlong(data, net: Net());
    for (var i = 0; i < 30; i++) { expect(l.downs.alone, false); await Future<void>.delayed(const Duration(milliseconds: 100)); }

    // Now nobody answers; the lists stay as they were, and everything comes back by itself.
    await stop();
    await (l.downs as RealDowns).reach();
    expect(l.downs.alone, true);
    expect((await l.find('Copper')).movies, isNotEmpty);
    await start();
    await until(() => !l.downs.alone, 'it does not come back by itself', 25);
    (l.downs as RealDowns).close();
    await l.settled();

    // The other way round: the system sees a network, but nobody is there.
    await stop();
    l = await Real.start(data);
    await l.takeAlong(data, net: StillNet());
    await until(() => l.downs.alone, 'it does not see that nobody answers', 20);
    (l.downs as RealDowns).close();
    await l.settled();
  });

  test('films along, without Home, and back', () async {
    if (program == null || !await alone) return markTestSkipped('needs LECTUSPLAY_HOME, and no network');
    dir = Directory.systemTemp.createTempSync('lectusplay-along');
    addTearDown(() => cleanUp(dir));
    final films = '${dir.path}/films', gateDir = '$films/The Copper Gate (1994)', lantern = '$films/Lantern Street';
    File('${dir.path}/w.srt').writeAsStringSync('1\n00:00:01,000 --> 00:00:03,000\nThe gate is open.\n');
    video('$gateDir/The Copper Gate (1994).mkv', seconds: 30, words: '${dir.path}/w.srt');
    File('${dir.path}/w.srt').copySync('$gateDir/The Copper Gate (1994).en.srt'); // one inside, one beside it
    Process.runSync('ffmpeg', ['-v', 'error', '-y', '-f', 'lavfi', '-i', 'color=c=red:s=400x600', '-frames:v', '1', '$gateDir/poster.jpg']);
    File('$gateDir/movie.nfo').writeAsStringSync('<movie><title>The Copper Gate</title><year>1994</year><plot>Two sisters guard a gate.</plot><mpaa>R</mpaa><actor><name>Ada Bell</name><role>The keeper</role></actor></movie>');
    File('$lantern/tvshow.nfo').parent.createSync(recursive: true);
    File('$lantern/tvshow.nfo').writeAsStringSync('<tvshow><title>Lantern Street</title><year>2011</year><plot>A street.</plot><mpaa>TV-Y</mpaa></tvshow>');
    for (var n = 1; n <= 5; n++) { video('$lantern/Season 1/Lantern Street S01E0$n.mp4', tone: n); }
    final s = await ServerSocket.bind('127.0.0.1', 0);
    port = s.port;
    await s.close();
    await start();

    final data = Directory('${dir.path}/app'), net = StillNet();
    var l = await Real.start(data);
    await l.takeAlong(data, net: net);
    expect([l.downs.there, l.downs.asked, l.downs.list], [true, false, isEmpty]);
    await l.home.join('127.0.0.1:$port');
    await until(() async => (await l.find('Copper')).movies.isNotEmpty && (await l.find('Lantern')).shows.isNotEmpty, 'the films of Home do not come');
    final gate = await own.film(l, 'The Copper Gate'), show = await l.item((await l.find('Lantern')).shows.single.id);
    await until(() async => (await l.episodes(show, 1)).length == 5, 'not all episodes');

    // The question, with what each size needs.
    late List<DownOffer> sizes;
    var why = '';
    await until(() async {
      try { sizes = await l.downs.sizes(gate); } catch (e) { why = '$e'; return false; } // Home may still be reading the file
      return sizes.length > 1 && sizes.every((x) => x.bytes > 0);
    }, 'no sizes', 40).onError((e, _) => fail('$e $why ${gate.id} ${gate.versions.map((v) => v.id)}'));
    await l.downs.take(gate, size: sizes.last.size);
    expect((l.downs.asked, l.downs.rules.size, l.downs.of(gate)?.item.name), (true, sizes.last.size, 'The Copper Gate'));
    final eps = await l.episodes(show, 1);
    await l.downs.keep(show, 2, from: eps.first);
    await until(() => (l.downs.of(gate)?.here ?? false) && l.downs.ofShow(show).where((d) => d.here).length == 2, 'the films do not come: ${[for (final d in l.downs.list) '${d.item.name} ${d.state} ${d.waits} ${d.words}']}', 200);
    expect([for (final d in l.downs.ofShow(show)) (d.episode!.number, d.byItself)], [(1, true), (2, true)]);
    expect(l.downs.room.used, greaterThan(1000));
    expect(File(l.downs.of(gate)!.picture.substring(5)).existsSync(), true);

    // With Home there, the file here is what plays.
    final here = await l.open(item: gate, version: gate.versions.first);
    expect([here.url, here.headers], [startsWith('file://${data.path}/downloads/'), isEmpty]);
    expect(File.fromUri(Uri.parse(here.url)).lengthSync(), l.downs.of(gate)!.bytes);

    // Seen: the next one comes by itself.
    l.watched(await l.open(item: show, episode: eps.first), const Duration(seconds: 24), const Duration(seconds: 25));
    await until(() => l.downs.of(show, eps[2])?.here ?? false, 'the third episode does not come', 60);

    // A child takes something along, and loses sight of it when it is no longer for them.
    final leo = l.savePerson(const Person(name: 'Leo', kids: true))!.id;
    l.setLimit(leo, const Limit({}));
    l.become(leo);
    await until(() => l.downs.list.isEmpty, 'the list of somebody else');
    await l.downs.take(gate);
    await until(() => l.downs.of(gate)?.here ?? false, 'the child does not get it');
    l.setLimit(leo, const Limit({'age': 12}));
    await until(() => l.downs.list.isEmpty, 'a child sees a film that is not for them');
    l.become('0');
    await until(() => l.downs.of(gate) != null, 'the admin lost it');

    // Home is gone.
    await l.home.sync();
    await stop();
    l.home.front(true);
    await until(() => l.downs.alone, 'it does not see that Home is away');
    l.home.front(false);
    (l.downs as RealDowns).close();
    await l.settled();

    // The app opens anew without Home and without a network.
    final still = StillNet(0);
    l = await Real.start(data);
    await l.takeAlong(data, net: still);
    await until(() => l.downs.alone, 'it does not see that nobody answers', 10);
    expect(l.downs.list.where((d) => d.here).length, 4);
    final there = l.downs.of(gate)!, page = await l.item(there.item.id);
    expect([page.name, page.plot, page.cast, page.poster], ['The Copper Gate', 'Two sisters guard a gate.', ['Ada Bell'], startsWith('file:')]);
    final facts = await l.facts(page).first;
    expect((facts.roles.first.name, facts.roles.first.part), ('Ada Bell', 'The keeper'));
    final p = await l.open(item: page);
    expect((p.url, p.title), (here.url, 'The Copper Gate'));
    expect(p.more!.subtitles, isNotEmpty);
    expect(File(p.more!.subtitles.first.url).readAsStringSync(), contains('The gate is open'));
    final some = await l.episodes(show, 1);
    expect([for (final e in some) e.number], [1, 2, 3]);
    expect((await l.open(item: show)).episode!.number, 2);
    await expectLater(l.open(item: show, episode: eps[4]), throwsA(anything));
    expect([l.downs.of(gate), l.downs.of(show, eps[4])], [isNotNull, isNull]);

    // What was seen on the way goes home with everything else.
    l.watched(p, const Duration(seconds: 21), const Duration(seconds: 30));
    await start();
    still.turn(1);
    await l.home.sync();
    expect(l.home.away, false);
    await until(() => !l.downs.alone, 'it does not see that Home is back', 25);
    final c = HttpClient(), code = (await l.home.code()).digits;
    Future<Map> ask(String path, Object body, [String token = '']) async {
      final q = await c.postUrl(Uri.parse('http://127.0.0.1:$port$path'));
      if (token.isNotEmpty) q.headers.set('Authorization', 'Bearer $token');
      final b = utf8.encode(jsonEncode(body));
      q.contentLength = b.length;
      q.add(b);
      return jsonDecode(await (await q.close()).transform(utf8.decoder).join()) as Map;
    }
    final joined = await ask('/v1/join', {'code': code, 'device': {'id': '00112233aabbccdd', 'name': 'TV', 'kind': 'tv'}});
    expect(joined, contains('token'));
    final token = joined['token'] as String;
    final all = jsonEncode((await ask('/v1/sync', {'since': 0, 'set': <Object>[]}, token))['set']);
    c.close(force: true);
    expect(all, contains('"pos":21'));
    expect(all, isNot(contains('file:')), reason: 'pictures of this device are nothing for others');
    expect(all, allOf(contains('"icon":"home:/Items/'), isNot(contains('"icon":"http'))), reason: 'nor is an address of Home');
    await until(() => l.downs.of(show, eps[2])?.here ?? false, 'it goes on');

    // It goes with a press, but the file stays for the child, who took it along too.
    final file = File.fromUri(Uri.parse(here.url));
    expect(await l.downs.away(l.downs.of(gate)!), true);
    expect((l.downs.of(gate), file.existsSync()), (null, true));
    await l.downs.take(gate);
    expect(l.downs.of(gate)!.here, true, reason: 'nothing comes twice');
    l.removePerson(leo);
    await Future<void>.delayed(const Duration(seconds: 2));

    // Then it goes with its file, only not while it plays.
    await l.open(item: gate);
    expect(await l.downs.away(l.downs.of(gate)!), false, reason: 'it plays');
    await l.open(item: show, episode: some.last);
    expect(await l.downs.away(l.downs.of(gate)!), true);
    expect((l.downs.of(gate), file.existsSync()), (null, false));
    (l.downs as RealDowns).close();
    await l.settled();

    // An iPhone goes to sleep while Home has a film ready: the system brings it, and the app finds it when it opens.
    final inbox = Directory('${dir.path}/brought')..createSync(), sleeper = Sleeper(inbox, 2);
    l = await Real.start(data);
    await l.takeAlong(data, net: sleeper);
    await l.downs.take(gate);
    await until(() => l.downs.of(gate)?.waits == 'wifi', 'it waits for Wi-Fi: ${l.downs.of(gate)?.waits}');
    final sleeps = l.downs as RealDowns;
    // Over the phone's connection Home is asked, and the system gets nothing.
    await sleeps.leave();
    expect(sleeper.had, isEmpty);
    await Future<void>.delayed(const Duration(seconds: 12)); // until it is made
    sleeper.turn(1);
    await sleeps.leave();
    expect(sleeper.had.map((h) => h['id']), [l.downs.of(gate)!.id]);
    sleeps.close();
    await l.settled();
    await sleeper.work();
    expect(sleeper.files.single['code'], anyOf(200, 206));
    l = await Real.start(data);
    await l.takeAlong(data, net: sleeper);
    await until(() => l.downs.of(gate)?.here ?? false, 'what the system brought is not here');
    expect(inbox.listSync(), isEmpty);
    expect((await l.open(item: gate)).url, startsWith('file:'));

    // Its service is removed, the only one: all its files go, but for the film that is open right now.
    int files() => Directory('${data.path}/downloads').listSync(recursive: true).where((f) => f.path.contains('/film.')).length;
    expect(files(), greaterThan(1));
    l.remove(l.services.single.id);
    await until(() => l.downs.list.isEmpty && files() <= 1, 'films of a removed service stay', 20);
    (l.downs as RealDowns).close();
    await l.settled();
  });
}
