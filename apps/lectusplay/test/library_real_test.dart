@TestOn('linux')
@Timeout(Duration(seconds: 90))
library;

import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/real.dart';

import 'home_library.dart';

// The library of LectusPlay Home with the real app and the real core.
void main() {
  setUpAll(begin);
  tearDownAll(end);
  setUp(() => tell('reset'));

  test('films and shows of Home have posters, stories and wide pictures', () async {
    final l = await Real.start(await joined());
    expect(l.homeName, 'Hall cupboard');
    final steps = await l.signIn(SignIn.other(Source.home(l.homeName))).toList();
    expect(steps.last.where((x) => x.failed).map((x) => x.note), isEmpty);
    expect([l.services.single.kind, l.services.single.movies, l.services.single.shows], ['home', 10, 2]);
    final rows = [...await l.items(Kind.movie), ...await l.items(Kind.show)];
    expect(rows, hasLength(11));
    for (final i in rows) {
      expect([i.poster, i.plot], [startsWith('http://$at/media/Items/'), isNotEmpty], reason: i.name);
      expect(i.poster.contains('home-key'), false);
    }
    // They come without a key, as an app fetches its pictures.
    expect(await get(rows.first.poster), (200, 'image/jpeg'));
    final m = await film(l, 'Metropolis');
    expect([m.versions.length, m.versions.any((v) => v.name.contains('Restored')), m.minutes], [2, true, 149]);
    expect(await get(m.wide), (200, 'image/jpeg'));
    final show = await l.item((await l.find('Keeper')).shows.single.id);
    expect([show.plot, show.seasons], [contains('lighthouse'), 2]);
    expect(await get(show.wide), (200, 'image/jpeg'));
    final e = await l.episodes(show, 1);
    expect([e.length, e.first.plot, (await get(e.first.picture)).$1], [4, isNotEmpty, 200]);

    final p = await l.open(item: m, version: m.versions.last);
    expect(p.url.contains('home-key'), false);
    expect((await get(p.url, p.headers)).$1, 200);
    expect((await get((await l.open(item: show, episode: e.first)).url, p.headers)).$1, 200);
  });

  test('new films of Home appear by themselves', () async {
    final l = await Real.start(await joined());
    await tell('hide?name=Detour');
    await l.signIn(SignIn.other(Source.home(l.homeName))).toList();
    expect((await l.find('Detour')).movies, isEmpty);
    l.home.front(true);
    addTearDown(() => l.home.front(false));
    Future<void> comes(int n) async {
      for (var i = 0; i < 100 && (await l.find('Detour')).movies.length != n; i++) { await Future<void>.delayed(const Duration(milliseconds: 100)); }
      expect((await l.find('Detour')).movies, hasLength(n));
    }
    await tell('hide');
    await tell('changed');
    await comes(1);
    await tell('hide?name=Detour');
    await tell('changed');
    await comes(0);
  });

  test('Home hears who watches', () async {
    final l = await Real.start(await joined());
    await l.signIn(SignIn.other(Source.home(l.homeName))).toList();
    final m = await film(l, 'Metropolis'), show = (await l.find('Keeper')).shows.single, second = (await l.episodes(show, 1))[1];
    await tell('limit?who=1&name=Metropolis');
    await tell('limit?who=1&name=${Uri.encodeQueryComponent(second.name)}');
    Future<bool> plays(Future<Playing> f) async { try { await f; return true; } catch (_) { return false; } }
    Future<List<bool>> may() async => [(await l.episodes(show, 1)).any((e) => e.name == second.name), await plays(l.open(item: show, episode: second)), await plays(l.open(item: m))];
    expect(await may(), [true, true, true]);
    l.savePerson(const Person(id: '1', name: 'Bo', face: 'popcorn'));
    l.become('1');
    expect(await may(), [false, false, false]);
    l.become('0');
    expect(await may(), [true, true, true]);
  });

  test('a place from before Home had a library is found again', () async {
    await tell('library?on=0');
    final dir = await joined(), l = await Real.start(dir);
    await l.signIn(SignIn.other(Source.home(l.homeName))).toList();
    final before = await film(l, 'Nosferatu');
    expect([before.poster, before.plot], ['', '']);
    l.watched(await l.open(item: before), const Duration(minutes: 30), const Duration(minutes: 94));
    final show = (await l.find('Keeper')).shows.single, second = (await l.episodes(show, 1))[1];
    l.watched(await l.open(item: show, episode: second), const Duration(minutes: 12), const Duration(minutes: 46));
    await l.settled();

    await tell('library?on=1');
    await l.begin();
    final after = await film(l, 'Nosferatu');
    expect([after.id, after.poster, after.plot], [before.id, isNotEmpty, contains('castle')]);
    expect({for (final r in l.resume) r.item.name: (r.item.id, r.part > 0)}, {'Nosferatu': (before.id, true), "The Keeper's Log": (show.id, true)});
    expect((await l.open(item: after)).from, const Duration(minutes: 30));
    final e = (await l.episodes(show, 1))[1];
    expect([e.id, e.part > 0, e.picture], [second.id, true, isNotEmpty]);
  });
}
