@TestOn('linux')
@Timeout(Duration(seconds: 90))
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show ExternalLibrary;
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/real.dart';
import 'package:lectusplay/rust/frb_generated.dart';

import 'clean_up.dart';

// The real library and the real core against the pretend service of tests/fake_tv.py.
// Build the core first: apps/r.sh lectusplay/rust cargo build --release
late final Directory root;
late final Process tv;
late final int port;
String get good => 'http://127.0.0.1:$port';

Future<int> free() async { final s = await ServerSocket.bind('127.0.0.1', 0); final p = s.port; await s.close(); return p; }
Future<Map<String, dynamic>> tell(String path) async {
  final c = HttpClient();
  try { return jsonDecode(await (await (await c.getUrl(Uri.parse('$good/test/$path'))).close()).transform(utf8.decoder).join()) as Map<String, dynamic>; } finally { c.close(force: true); }
}
/// What was asked of the service since the last time.
Future<List<String>> asked() async => ((await tell('log'))['log'] as List).cast<String>().where((l) => l.startsWith('/') && !l.startsWith('/test')).toList();
Future<int> answer(Playing p) async {
  final c = HttpClient();
  try { final q = await c.getUrl(Uri.parse(p.url)); p.headers.forEach(q.headers.set); return (await q.close()).statusCode; } finally { c.close(force: true); }
}

final _dirs = <Directory>[];
Directory folder() { final d = Directory.systemTemp.createTempSync('lectusplay-real'); _dirs.add(d); return d; }
SignIn login(String user, {String password = 'x', List<String>? at}) => SignIn.xtream(at ?? [good], user, password);
Future<Real> signedIn(String user, [Directory? dir]) async {
  final l = await Real.start(dir ?? folder());
  final s = await l.signIn(login(user)).toList();
  expect(s.last.any((x) => x.failed), false, reason: says(s.last));
  return l;
}
String says(List<Step> l) => l.map((s) => '${s.name}${s.done ? ' done' : ''}${s.failed ? ' failed' : ''} ${s.note}'.trim()).join(' | ');
Map<String, dynamic> file(Directory d) => jsonDecode(File('${d.path}/lectusplay.json').readAsStringSync()) as Map<String, dynamic>;
Future<void> until(FutureOr<bool> Function() ok, [String what = '']) async {
  final end = DateTime.now().add(const Duration(seconds: 20));
  while (!await ok()) { if (DateTime.now().isAfter(end)) fail('waited too long: $what'); await Future<void>.delayed(const Duration(milliseconds: 20)); }
}
Matcher get gone => throwsA(anything);

void main() {
  setUpAll(() async {
    var d = Directory(Platform.environment['LECTUSPLAY_ROOT'] ?? Directory.current.path);
    while (!File('${d.path}/tests/fake_tv.py').existsSync()) { d = d.parent; }
    root = d;
    await RustLib.init(externalLibrary: ExternalLibrary.open(Platform.environment['LECTUSPLAY_BRIDGE'] ?? '${root.path}/apps/lectusplay/rust/target/release/liblectusplay_bridge.so'));
    port = await free();
    tv = await Process.start('python3', ['${root.path}/tests/fake_tv.py'], environment: {'PORT': '$port'});
    unawaited(tv.stderr.drain<void>());
    await tv.stdout.transform(utf8.decoder).firstWhere((l) => l.contains('ready'));
  });
  tearDownAll(() async {
    tv.kill(ProcessSignal.sigkill);
    for (final d in _dirs) { cleanUp(d); }
  });
  setUp(() async { await tell('slow?s=0'); await tell('break?w='); await asked(); });

  group('signing in', () {
    test('a first start is empty and works', () async {
      final d = folder(), l = await Real.start(d);
      expect(l.services, isEmpty);
      expect([l.saved('1:1:1'), l.list, l.resume, l.featured, l.onNow], [false, isEmpty, isEmpty, isEmpty, isEmpty]);
      expect(await l.items(Kind.movie), isEmpty);
      expect((await l.find('loki')).nothing, true);
      l.choose('often', 'Off');
      l.clearHistory();
      await l.settled();
      expect((await Real.start(d)).choice('often', 'Every day'), 'Off');
    });

    test('several addresses, one refuses and one never answers', () async {
      final silent = await ServerSocket.bind('127.0.0.1', 0), held = <Socket>[];
      silent.listen(held.add);
      final dead = 'http://127.0.0.1:${await free()}', quiet = 'http://127.0.0.1:${silent.port}', d = folder(), l = await Real.start(d);
      final s = await l.signIn(login('test', at: [dead, quiet, good])).toList();
      expect(says(s.last), startsWith('Signed in done | Channels done 14 | Movies done 25 | Shows done 3 | Guide done '));
      expect(says(s.first), 'Signing in');
      final x = l.services.single;
      expect([x.id, x.name, x.on, x.channels, x.movies, x.shows], [1, '127.0.0.1', true, 14, 25, 3]);
      expect(x.updated!.difference(DateTime.now()).inMinutes, 0);
      expect({for (final a in x.addresses) a.url: a.health}, {dead: Health.unknown, quiet: Health.unknown, good: Health.good});
      // checked one by one
      final a = await l.addresses(1);
      expect([for (final y in a) (y.url, y.health, y.ms == null)], [(dead, Health.bad, true), (quiet, Health.bad, true), (good, Health.good, false)]);
      expect(l.services.single.addresses.map((a) => a.health), [Health.bad, Health.bad, Health.good]);
      expect((await l.open(item: (await l.items(Kind.movie)).first)).url, startsWith('$good/movie/test/x/'));
      expect([l.login(1)!.addresses, l.login(1)!.user], [[dead, quiet, good], 'test']);
      for (final s in held) { s.destroy(); }
      await silent.close();
      // the address that worked is known at the next start
      final again = await Real.start(d);
      expect((await again.open(item: (await again.items(Kind.movie)).first)).url, startsWith('$good/movie/'));
    });

    test('only the owner can read the logins', () async {
      final d = folder(), l = await signedIn('test', d);
      l.choose('subtitles', 'Large');
      await l.settled();
      String mode(String f) => File('${d.path}/$f').statSync().modeString();
      expect(mode('lectusplay.json'), 'rw-------');
      expect(File('${d.path}/lectusplay.json.part').existsSync(), false);
      for (final f in Directory('${d.path}/lists').listSync()) { expect(f.statSync().modeString(), 'rw-------', reason: f.path); }
    });

    test('a wrong password as the first login leaves nothing', () async {
      final d = folder(), l = await Real.start(d);
      final s = await l.signIn(login('test', password: 'wrong')).toList();
      expect([s.last.single.failed, s.last.single.note], [true, contains('not to this username and password')]);
      expect(l.services, isEmpty);
      await l.settled();
      expect((await Real.start(d)).services, isEmpty);
    });

    test('a wrong password for a service that is there brings its old login back', () async {
      final d = folder(), l = await signedIn('test', d), was = l.services.single;
      final all = <int>[];
      l.addListener(() => all.add(l.services.length));
      final run = l.signIn(login('test', password: 'wrong'), service: 1).toList();
      l.choose('subtitles', 'Large'); // is written while the new login is not yet known to be good
      await l.settled();
      expect(((file(d)['services'] as List).single as Map)['password'], 'x');
      expect((await run).last.any((x) => x.failed), true);
      expect([l.login(1)!.password, l.services.single.name, l.services.single.movies, l.services.single.updated], ['x', was.name, 25, was.updated]);
      expect(await l.items(Kind.movie), hasLength(18));
      expect(says((await l.update(1).toList()).last), startsWith('Signed in done'));
      expect(((file(d)['services'] as List).single as Map)['password'], 'x');
    });

    test('a login can be changed', () async {
      final l = await signedIn('test');
      final s = await l.signIn(login('many', at: [good]), service: 1).toList();
      expect(s.last.any((x) => x.failed), false);
      expect([l.services.single.id, l.login(1)!.user, l.services.single.shows], [1, 'many', 8]);
      expect((await l.find('loki')).shows, isNotEmpty);
    });

    test('stopped before the lists came, a new login is not kept', () async {
      final d = folder(), l = await signedIn('test', d);
      await tell('slow?s=2');
      final seen = <String>[];
      final sub = l.signIn(login('many')).listen((s) => seen.add(says(s)));
      await until(() => seen.any((s) => s.contains('Channels')), 'channels');
      expect(l.services, hasLength(1));
      await sub.cancel();
      expect([l.services.single.on, l.login(1)!.user], [true, 'test']);
      expect(await l.items(Kind.movie), hasLength(18));
      await Future<void>.delayed(const Duration(milliseconds: 2500)); // nothing comes in late
      expect(l.services, hasLength(1));
      expect(Directory('${d.path}/lists').listSync().where((f) => f.path.contains('/2-')), isEmpty);
      await l.settled();
      expect((await Real.start(d)).services, hasLength(1));
    });

    test('leaving the sign-in once everything can be watched does not lose the guide', () async {
      final l = await Real.start(folder());
      await tell('slow?s=1');
      late final StreamSubscription<List<Step>> sub;
      var left = false;
      // the shell shows the home as soon as there is a service, and the sign-in screen goes away with its subscription
      l.addListener(() { if (l.services.isNotEmpty && !left) { left = true; sub.cancel(); } });
      sub = l.signIn(login('test')).listen((_) {});
      await until(() => left, 'the service');
      expect(l.services.single.channels, 14);
      expect(l.onNow, isNotEmpty);
      final c = (await l.channels()).firstWhere((c) => c.name == 'Harbour News');
      await until(() async => (await l.guide(c)).isNotEmpty, 'the guide');
    });

    test('signing in again with the same login makes no second service', () async {
      final l = await signedIn('test');
      await l.signIn(login('test')).drain<void>();
      expect(l.services, hasLength(1));
    });

    test('no channels, and no guide', () async {
      final l = await Real.start(folder()), s = await l.signIn(login('hollow')).toList();
      expect([l.services.single.channels, l.services.single.movies, s.last.any((x) => x.failed)], [0, 25, false]);
      final e = await Real.start(folder()), t = await e.signIn(login('empty')).toList();
      expect([e.services.single.channels, t.last.any((x) => x.failed)], [14, false]);
      expect(t.last.last.note, isNotEmpty);
      expect(await e.guide((await e.channels()).first), isEmpty);
      // asked once, not for each time the row is seen
      await asked();
      await e.guide((await e.channels()).first);
      expect(await asked(), isEmpty);
    });
  });

  group('updating', () {
    test('stopped while it runs, everything stays', () async {
      final l = await signedIn('test'), was = l.services.single.updated;
      await tell('slow?s=2');
      final seen = <String>[], sub = l.update(1).listen((s) => seen.add(says(s)));
      await until(() => seen.any((s) => s.contains('Channels')), 'channels');
      final t = Stopwatch()..start();
      await sub.cancel();
      expect(t.elapsedMilliseconds, lessThan(1000));
      expect([l.services.single.movies, l.services.single.updated], [25, was]);
      expect(await l.items(Kind.movie), hasLength(18));
      // and at once again, which the stop must not reach
      await tell('slow?s=0');
      final first = l.update(1).listen((_) {});
      unawaited(first.cancel());
      expect(says((await l.update(1).toList()).last), contains('Guide done'));
      expect(l.services.single.updated!.isAfter(was!), true);
    });

    test('a service in trouble leaves what there was', () async {
      final l = await signedIn('test'), was = l.services.single.updated;
      await tell('break?w=api');
      final s = await l.update(1).toList();
      expect(s.last.any((x) => x.failed), true);
      expect([l.services.single.movies, l.services.single.updated], [25, was]);
      expect(await l.items(Kind.movie), hasLength(18));
    });

    test('switching while an update runs loses nothing', () async {
      final l = await signedIn('test');
      await l.signIn(login('many')).drain<void>();
      expect([for (final s in l.services) s.on], [true, true]);
      l.use(1, false);
      await tell('slow?s=1');
      final run = l.update(2).toList();
      await Future<void>.delayed(const Duration(milliseconds: 300));
      l.use(1, true);
      l.use(2, false);
      expect(await l.items(Kind.movie), hasLength(18));
      final c = (await l.channels()).firstWhere((c) => c.name == 'Harbour News');
      expect((await l.guide(c)).length, greaterThan(20));
      expect(says((await run).last), contains('Guide done'));
      l.use(2, true);
      expect((await l.find('loki')).movies, isNotEmpty);
      expect([l.services.last.movies, l.services.last.shows], [39, 8]);
    });

    test('what is older than a day is fetched after a start', () async {
      final d = folder(), l = await signedIn('test', d);
      await l.settled();
      final m = file(d);
      ((m['services'] as List).single as Map)['updated'] = DateTime.now().subtract(const Duration(hours: 30)).millisecondsSinceEpoch;
      File('${d.path}/lectusplay.json').writeAsStringSync(jsonEncode(m));
      final again = await Real.start(d);
      await asked();
      await again.begin();
      expect(await asked(), contains(contains('get_vod_streams')));
      await again.begin();
      expect(await asked(), isEmpty);
    });

    test('while the app stays open for days, too; and not again and again when it does not work', () async {
      final l = await signedIn('test');
      var day = DateTime.now();
      l.clock = () => day;
      Future<int> fetched() async { await asked(); await l.begin(); return (await asked()).where((a) => a.contains('get_vod_streams')).length; }
      expect(await fetched(), 0);
      day = day.add(const Duration(hours: 25));
      await asked();
      await Future.wait([l.begin(), l.begin()]); // the hour and the return to the front, at the same moment
      expect((await asked()).where((a) => a.contains('get_vod_streams')), hasLength(1));
      expect(await fetched(), 0);
      l.choose('often', 'Off');
      day = day.add(const Duration(days: 3));
      expect(await fetched(), 0);
      l.choose('often', 'Every day');
      await tell('break?w=api');
      final was = l.services.single;
      await l.begin();
      await tell('break?w=');
      final after = l.services.single;
      expect(after.movies, was.movies);
      day = day.add(const Duration(minutes: 30));
      final soon = await fetched();
      day = day.add(const Duration(minutes: 40));
      expect([soon, await fetched()], [0, 1]);
    });
  });

  test('a restart has everything and downloads nothing', () async {
    final d = folder(), l = await signedIn('test', d), c = (await l.channels()).firstWhere((c) => c.name == 'Harbour News'), g = await l.guide(c);
    final films = [for (final i in await l.items(Kind.movie)) i.id];
    await l.settled();
    await asked();
    final again = await Real.start(d), s = again.services.single;
    await again.begin();
    expect([s.channels, s.movies, s.shows, s.updated], [14, 25, 3, l.services.single.updated]);
    expect(again.featured, isNotEmpty);
    expect(again.onNow, isNotEmpty);
    expect([for (final i in await again.items(Kind.movie)) i.id], films);
    expect(again.groups('movies'), l.groups('movies'));
    expect((await again.guide((await again.channels()).firstWhere((x) => x.id == c.id))).length, g.length);
    expect((await again.find('metropolis')).movies.single.name, 'Metropolis');
    expect(await asked(), isEmpty);
  });

  group('what there is', () {
    late Real l, many;
    setUpAll(() async { l = await signedIn('test'); many = await signedIn('many'); });

    test('films in order, by group and by page', () async {
      final all = await l.items(Kind.movie), names = [for (final i in all) i.name];
      expect(all, hasLength(18)); // 25 with their versions, without the one for adults
      expect(names, isNot(contains('Late Film')));
      // what most people know comes first: more versions, then a better rating
      expect(names.take(4), ['Metropolis', 'Nosferatu', 'Night of the Living Dead', 'The General'].where(names.contains).toList()..sort((a, b) => names.indexOf(a) - names.indexOf(b)));
      final ratings = [for (final i in all.skip(4)) i.rating ?? 0.0];
      expect(ratings, [...ratings]..sort((a, b) => b.compareTo(a)));
      expect([for (final i in await l.items(Kind.movie, group: 'All movies')) i.id], [for (final i in all) i.id]);
      // a title is as new as its newest version: the French Nosferatu came last, and these two have one version
      final fresh = await l.items(Kind.movie, group: 'Recently added');
      expect([fresh.first.name, fresh, fresh.last.name], ['Nosferatu', hasLength(18), 'A Trip to the Moon']);
      expect(l.groups('movies').take(2), ['All movies', 'Recently added']);
      final horror = await l.items(Kind.movie, group: 'Horror');
      expect({for (final i in horror) i.name}, {'Night of the Living Dead', 'Nosferatu', 'The Phantom of the Opera', 'House on Haunted Hill', 'Carnival of Souls'});
      expect([for (var i = 0; i < 18; i += 5) for (final x in await l.items(Kind.movie, from: i, count: 5)) x.id], [for (final i in all) i.id]);
      final m = all.firstWhere((i) => i.name == 'Metropolis');
      expect([m.kind, m.year, m.genre, m.rating, m.poster, m.versions.length], [Kind.movie, 1927, 'sci-fi', 8.3, startsWith('$good/poster/'), 2]);
      expect((await l.items(Kind.show)).map((i) => i.name), containsAll(["The Keeper's Log", 'Match of the Week', 'Le Port']));
    });

    test('channels, their groups and the guide', () async {
      final names = [for (final c in await l.channels()) c.name.toLowerCase()];
      expect(names, [...names]..sort());
      final all = await l.channels();
      expect(all, hasLength(12)); // one in two qualities, one for adults
      expect(l.groups('live').take(2), ['Favourites', 'All channels']);
      expect(await l.channels(group: 'All channels'), hasLength(12));
      final c = all.firstWhere((c) => c.name == 'Pitch One');
      expect([c.replayDays, c.group], [7, 'Sports']);
      expect(l.groups('live'), contains(c.group)); // the player goes to the next channel of this group
      final sports = await l.channels(group: c.group);
      expect([sports.length, sports.any((x) => x.id == c.id)], [3, true]);
      final g = await l.guide(c), now = DateTime.now();
      expect(g.where((p) => p.on(now)), hasLength(1));
      expect(g.first.start.isBefore(now.subtract(const Duration(hours: 24))), true);
      expect([g.first.name, g.first.plot], [isNotEmpty, isNotEmpty]);
      final past = g.lastWhere((p) => p.end.isBefore(now)), p = await l.replay(c, past);
      expect([p.url, p.live, p.title], [contains('/timeshift/test/x/'), false, past.name]);
      expect(await answer(p), 200);
    });

    test('search', () async {
      expect((await l.find('metro')).movies.first.name, 'Metropolis');
      expect((await l.find("keeper's")).shows.first.name, "The Keeper's Log");
      expect((await l.find('harbour news')).channels.first.name, 'Harbour News');
      final f = await many.find('loki');
      expect([f.movies.first.name, f.shows.first.name], ['Loki', 'Loki']);
      expect((await l.find('')).nothing, true);
      expect((await l.find('zzzzqqq')).nothing, true);
    });

    test('programmes are found by what they are called, now and later', () async {
      final now = DateTime.now(), c = (await l.channels()).firstWhere((c) => c.name == 'Pitch One');
      final name = (await l.guide(c)).firstWhere((p) => p.on(now)).name;
      final found = await l.programmes(name.toUpperCase());
      expect(found, isNotEmpty);
      expect(found.any((a) => a.channel.id == c.id && a.programme.on(DateTime.now())), true);
      expect(found.every((a) => a.programme.name.toLowerCase().contains(name.toLowerCase()) && a.programme.end.isAfter(now)), true);
      final starts = [for (final a in found) a.programme.start];
      expect(starts, [...starts]..sort());
      expect(found.map((a) => (a.channel.id, a.programme.name)).toSet(), hasLength(found.length)); // each once in a channel
      expect(found.length, lessThanOrEqualTo(60));
      expect([await l.programmes(''), await l.programmes('zzzzqqq')], [isEmpty, isEmpty]);
      // The one asked first gives way to the one asked last.
      for (var i = 0; i < 200; i++) {
        final both = await Future.wait([l.programmes(name), l.programmes('zzzzqqq'), l.programmes(name)]);
        expect(both.last, hasLength(found.length), reason: 'time $i');
      }
    });

    test('channels by name or by the number of the service', () async {
      final names = [for (final c in await l.channels()) c.id];
      l.byName = false;
      final numbers = await l.channels();
      expect([for (final c in numbers) c.number], [for (final c in numbers) c.number]..sort());
      expect(numbers.map((c) => c.id).toSet(), names.toSet());
      l.byName = true;
      expect([for (final c in await l.channels()) c.id], names);
    });

    test('a film with its versions and more about it', () async {
      final m = await l.item((await l.find('metropolis')).movies.first.id);
      expect([m.versions.length, m.minutes, m.plot], [2, 3, contains('planners')]);
      expect(m.cast, ['Brigitte Helm', 'Alfred Abel']);
      expect({for (final v in m.versions) v.name}, hasLength(2));
      expect(m.versions.every((v) => v.name.isNotEmpty && v.id.isNotEmpty), true);
      expect((await l.similar(m)).map((i) => i.id), isNot(contains(m.id)));
      await expectLater(l.item('1:1:424242'), gone);
    });

    test('a show and its episodes', () async {
      final s = await l.item((await l.find("keeper's log")).shows.first.id);
      expect([s.kind, s.seasons, s.plot], [Kind.show, 3, contains('lighthouse')]);
      final e = await l.episodes(s, 1);
      expect([for (final x in e) x.number], [for (var i = 1; i <= e.length; i++) i]);
      expect([e.length, e.first.name, e.first.season, e.first.minutes], [6, 'The Lamp Room', 1, 3]);
      expect((await l.episodes(s, 2)).every((x) => x.season == 2), true);
    });

    test('episodes that cannot be fetched are a failure, not an empty season', () async {
      final x = await signedIn('test'), s = (await x.items(Kind.show)).first;
      await tell('break?w=api');
      await expectLater(x.episodes(s, 1), gone);
      await tell('break?w=');
      expect(await x.episodes(s, 1), isNotEmpty);
    });
  });

  group('playing', () {
    test('a channel, a film and an episode', () async {
      final l = await signedIn('test');
      final c = (await l.channels()).firstWhere((c) => c.name == 'Harbour News'), p = await l.open(channel: c);
      expect([p.live, p.title, p.url, p.channel, p.headers['User-Agent']], [true, 'Harbour News', '$good/live/test/x/101.ts', c, startsWith('LectusPlay')]);
      expect(await answer(p), 200);
      final m = (await l.find('charade')).movies.first, f = await l.open(item: m);
      expect([f.live, f.title, f.url, f.from, f.version?.name], [false, 'Charade', '$good/movie/test/x/1010.mkv', Duration.zero, isNotEmpty]);
      expect(await answer(f), 200);
      final k = await l.item((await l.find('metropolis')).movies.first.id);
      for (final v in k.versions) { final p = await l.open(item: k, version: v); expect([p.url, p.version!.id, p.note], [contains('/${v.id.split(':').last}.'), v.id, v.name]); }
      final s = await l.item((await l.find("keeper's log")).shows.first.id), e = (await l.episodes(s, 1))[2], q = await l.open(item: s, episode: e);
      expect([q.title, q.url, q.episode!.id, q.note], ['3. A Light Offshore', '$good/series/test/x/${e.id}.mp4', e.id, startsWith("The Keeper's Log")]);
      expect(await answer(q), 200);
    });

    test('a show without an episode starts at the first, later where it was', () async {
      final l = await signedIn('test'), s = (await l.find("keeper's log")).shows.first;
      final a = await l.open(item: s);
      expect([a.episode?.season, a.episode?.number, a.url], [1, 1, contains('/series/')]);
      final e = (await l.episodes(s, 1))[3];
      l.watched(await l.open(item: s, episode: e), const Duration(seconds: 25), const Duration(seconds: 50));
      final b = await l.open(item: s);
      expect([b.episode?.number, b.from], [4, const Duration(seconds: 25)]);
    });

    test('the same episode in another version of the show', () async {
      final l = await signedIn('many'), s = await l.item((await l.find('loki')).shows.first.id), all = await l.episodes(s, 1);
      expect(s.versions.length, greaterThan(2));
      final urls = <String>{};
      var short = 0;
      for (final v in s.versions) {
        final p = await l.open(item: s, episode: all[1], version: v);
        expect([p.episode!.number, p.version!.id, p.title], [2, v.id, startsWith('2. ')]);
        urls.add(p.url);
        if (v.id.endsWith(':506')) { short++; await expectLater(l.open(item: s, episode: all[4], version: v), gone); }
      }
      expect([urls.length, short], [s.versions.length, 1]);
    });

    test('a title that is gone says so', () async {
      final l = await signedIn('test');
      await expectLater(l.open(item: const Item(id: '1:1:424242', kind: Kind.movie, name: 'Gone', poster: '')), throwsA(predicate((e) => '$e'.contains('no longer there'))));
    });
  });

  group("the person's own", () {
    test('where a film was, with its version, after a restart', () async {
      final d = folder(), l = await signedIn('test', d), m = await l.item((await l.find('metropolis')).movies.first.id), v = m.versions.last;
      final p = await l.open(item: m, version: v);
      l.watched(p, const Duration(seconds: 5), const Duration(minutes: 90));
      expect(l.resume, isEmpty); // only looked in
      l.watched(p, const Duration(minutes: 30), const Duration(minutes: 90));
      expect([l.resume.single.note, l.resume.single.part.toStringAsFixed(2), l.resume.single.episode], ['1 h left', '0.33', null]);
      await l.settled();
      final again = await Real.start(d), r = again.resume.single, q = await again.open(item: r.item);
      expect([r.item.name, r.item.poster, q.from, q.version!.id, q.url], ['Metropolis', isNotEmpty, const Duration(minutes: 30), v.id, p.url]);
      expect((await again.open(item: r.item, fromStart: true)).from, Duration.zero);
      expect((await again.item(m.id)).versions.first.id, v.id);
      again.watched(q, const Duration(minutes: 88), const Duration(minutes: 90));
      expect(again.resume, isEmpty);
      expect((await again.open(item: m)).from, Duration.zero);
      again.watched(q, const Duration(minutes: 10), const Duration(minutes: 90));
      expect(again.resume, hasLength(1));
      again.forget(again.resume.single);
      expect(again.resume, isEmpty);
    });

    test('a finished episode makes way for the next one, also in the next season', () async {
      final d = folder(), l = await signedIn('test', d), s = await l.item((await l.find("keeper's log")).shows.first.id), one = await l.episodes(s, 1);
      const long = Duration(seconds: 180);
      l.watched(await l.open(item: s, episode: one[0]), const Duration(seconds: 90), long);
      expect([l.resume.single.note, l.resume.single.episode!.id], ['S1 E1', one[0].id]);
      expect((await l.episodes(s, 1)).first.part, .5);
      l.watched(await l.open(item: s, episode: one[0]), const Duration(seconds: 179), long);
      await until(() => l.resume.isNotEmpty && l.resume.single.note == 'S1 E2', 'the next episode');
      expect((await l.episodes(s, 1)).first.part, 1);
      final r = l.resume.single;
      expect((await l.open(item: r.item, episode: r.episode)).from, Duration.zero);
      l.watched(await l.open(item: s, episode: one.last), long, long);
      await until(() => l.resume.isNotEmpty && l.resume.single.note == 'S2 E1', 'the next season');
      await l.settled();
      final again = await Real.start(d), next = again.resume.single, p = await again.open(item: next.item, episode: next.episode);
      expect([next.note, p.title, p.url], ['S2 E1', startsWith('1. '), contains('/series/')]);
      final two = await again.episodes(s, 3);
      again.watched(await again.open(item: s, episode: two.last), long, long);
      await Future<void>.delayed(const Duration(milliseconds: 300));
      expect(again.resume, isEmpty); // that was the last one
      again.clearHistory();
      expect((await again.episodes(s, 1)).first.part, 0);
    });

    test('a heart goes along when another version stands for the title', () async {
      final d = folder(), l = await signedIn('test', d), m = await l.item((await l.find('metropolis')).movies.first.id), other = m.versions.firstWhere((v) => v.id != m.id).id;
      l.save(m.id, true);
      l.watched(await l.open(item: m), const Duration(minutes: 5), const Duration(minutes: 90));
      await until(() => l.list.isNotEmpty, 'the card');
      await l.settled();
      final f = File('${d.path}/lectusplay.json'), t = f.readAsStringSync();
      f.writeAsStringSync(t.replaceAll('"${m.id}":{', '"$other":{')); // as if it had been kept before the better version came
      final again = await Real.start(d);
      expect([again.saved(m.id), again.saved(other), again.list.single.id, again.resume.single.item.id], [true, false, m.id, m.id]);
    });

    test('hearts after a restart', () async {
      final d = folder(), l = await signedIn('test', d), c = (await l.channels()).last;
      final m = (await l.find('charade')).movies.first, s = (await l.items(Kind.show)).first;
      for (final id in [m.id, s.id, c.id]) { l.save(id, true); expect(l.saved(id), true); }
      await until(() => l.list.length == 2, 'the cards');
      await l.settled();
      final again = await Real.start(d);
      expect([for (final i in again.list) (i.id, i.name, i.kind, i.poster)], [(s.id, s.name, Kind.show, s.poster), (m.id, m.name, Kind.movie, m.poster)]);
      expect([for (final x in await again.channels(group: 'Favourites')) x.id], [c.id]);
      expect(again.onNow.first.id, c.id);
      again.save(m.id, false);
      expect([again.saved(m.id), again.list.single.id], [false, s.id]);
      await again.settled();
      expect((await Real.start(d)).list.single.id, s.id);
    });
  });

  test('two services together, each used by itself, and one removed', () async {
    final d = folder(), l = await signedIn('test', d);
    final m = (await l.find('charade')).movies.first;
    l.save(m.id, true);
    l.watched(await l.open(item: m), const Duration(minutes: 5), const Duration(minutes: 90));
    await until(() => l.list.isNotEmpty, 'the card');
    await l.signIn(login('many')).drain<void>();
    expect([for (final s in l.services) (s.id, s.on)], [(1, true), (2, true)]);
    // Both in the same lists, and what both have is there once.
    expect({for (final i in await l.items(Kind.movie)) i.id.split(':').first}, {'1', '2'});
    expect((await l.items(Kind.movie)).where((i) => i.name == 'Charade').length, 1);
    expect([l.list.single.id, l.resume.single.item.id], [m.id, m.id]);
    l.use(1, false);
    expect((await l.find('loki')).movies.first.id, startsWith('2:'));
    expect([l.list, l.resume], [isEmpty, isEmpty]); // belongs to the one that is off and would not play
    l.use(2, false); l.use(1, true);
    expect([for (final s in l.services) s.on], [true, false]);
    expect((await l.items(Kind.movie)).every((i) => i.id.startsWith('1:')), true); // asked at once, as the screens do
    expect([l.list.single.id, l.resume.single.item.id], [m.id, m.id]);
    l.use(1, false);
    expect(await l.items(Kind.movie), isEmpty);
    l.use(1, true); l.use(2, true); l.use(1, false); // the last one counts
    expect((await l.items(Kind.movie)).every((i) => i.id.startsWith('2:')), true);
    l.use(1, true); l.use(2, false);
    l.remove(1);
    expect(l.services.single.id, 2);
    expect(await l.items(Kind.movie), isEmpty); // the other one is off
    await l.settled();
    final names = [for (final f in Directory('${d.path}/lists').listSync()) f.path.split('/').last];
    expect(names, everyElement(startsWith('2-')));
    expect(File('${d.path}/lectusplay.json').readAsStringSync(), isNot(contains('"1:1:')));
    l.remove(2);
    await l.settled();
    expect((await Real.start(d)).services, isEmpty);
    // a new one gets the number of the old one, but not what belonged to it
    await l.signIn(login('test')).drain<void>();
    expect([l.saved(m.id), l.resume], [false, isEmpty]);
  });

  test('a service with 55,000 films', () async {
    final d = folder(), l = await signedIn('big', d), t = Stopwatch()..start();
    expect(l.services.single.movies, 55025);
    Future<void> quick(String what, int most, Future<Object?> Function() f) async { t.reset(); await f(); printOnFailure('$what ${t.elapsedMilliseconds} ms'); expect(t.elapsedMilliseconds, lessThan(most), reason: what); }
    await quick('a page', 1000, () => l.items(Kind.movie, from: 600));
    await quick('a group', 1000, () => l.items(Kind.movie, group: 'Comedy'));
    await quick('search', 1500, () => l.find('winter river'));
    await l.settled();
    await quick('a restart', 6000, () => Real.start(d));
  });

  test('a playlist', () async {
    final d = folder(), l = await Real.start(d), s = await l.signIn(SignIn.playlist('$good/list.m3u')).toList();
    expect(says(s.last), startsWith('Signed in done | Channels done '));
    expect(says(s.last), contains('Guide done'));
    final x = l.services.single;
    expect([x.channels, x.movies, x.shows, x.addresses, x.updated], [14, 1, 1, isEmpty, isNotNull]);
    expect([l.login(1)!.playlist, l.login(1)!.addresses], ['$good/list.m3u', isEmpty]);
    final c = (await l.channels()).firstWhere((c) => c.name == 'Harbour News');
    expect((await l.guide(c)).where((p) => p.on(DateTime.now())), hasLength(1));
    expect((await l.open(channel: c)).url, '$good/live/m3u/x/101.ts');
    final m = await l.item((await l.items(Kind.movie)).single.id);
    expect([m.name, (await l.open(item: m)).url], ['Nosferatu', '$good/movie/m3u/x/1003.mkv']);
    final t = await l.item((await l.items(Kind.show)).single.id), e = await l.episodes(t, 1);
    expect([t.name, t.seasons, e.length], ['The Tidemark', 1, 3]);
    expect((await l.open(item: t, episode: e[1])).url, '$good/series/m3u/x/2.mp4');
    l.watched(await l.open(item: t, episode: e[0]), const Duration(seconds: 50), const Duration(seconds: 50));
    await until(() => l.resume.isNotEmpty && l.resume.single.note == 'S1 E2', 'the next episode');
    await l.settled();
    await asked();
    final again = await Real.start(d);
    expect([again.services.single.channels, (await again.episodes(t, 1)).length], [14, 3]);
    expect(await asked(), isEmpty);
    expect((await again.signIn(SignIn.playlist('$good/nothing.m3u')).toList()).last.any((s) => s.failed), true);
    expect(again.services, hasLength(1));
    // from a login to a playlist: nothing of the login is left after a restart
    final f = folder(), k = await signedIn('test', f);
    await k.signIn(SignIn.playlist('$good/list.m3u'), service: 1).drain<void>();
    await k.settled();
    expect(await (await Real.start(f)).items(Kind.movie), hasLength(1));
  });

  group('a damaged lectusplay.json', () {
    for (final (what, bytes) in [
      ('half a file', utf8.encode('{"services":[{"id":1,"na')), ('empty', <int>[]), ('something else', utf8.encode('[1,2]')), ('no words at all', [0xff, 0xfe, 0, 1, 0x80]),
      ('wrong inside', utf8.encode('{"services":[{"id":"one"}],"saved":{},"history":{},"choices":{}}')), ('wrong history', utf8.encode('{"services":[],"saved":{},"history":{"1:1:1":7},"choices":{}}')),
    ]) {
      test(what, () async {
        final d = folder(), f = File('${d.path}/lectusplay.json')..writeAsBytesSync(bytes), l = await Real.start(d);
        expect([l.services, l.list, l.resume], [isEmpty, isEmpty, isEmpty]);
        expect(File('${f.path}.damaged').readAsBytesSync(), bytes); // kept beside, in case somebody can save it
        await l.signIn(login('test')).drain<void>();
        await l.settled();
        expect((await Real.start(d)).services, hasLength(1));
      });
    }
    test('damaged lists are fetched again', () async {
      final d = folder(), l = await signedIn('test', d);
      await l.settled();
      File('${d.path}/lists/1-1').writeAsStringSync('no list');
      final again = await Real.start(d);
      expect([again.services.single.channels, again.services.single.movies], [14, 0]);
      await again.begin();
      expect(again.services.single.movies, 25);
    });
  });
}
