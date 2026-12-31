@TestOn('linux')
@Timeout(Duration(seconds: 90))
library;

import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/real.dart';
import 'package:lectusplay/skip.dart' as parts;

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
    expect([l.services.single.kind, l.services.single.movies, l.services.single.shows], ['home', greaterThan(5), 2]);
    final rows = [...await l.items(Kind.movie), ...await l.items(Kind.show)];
    expect(rows.length, greaterThan(8));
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

  test('pages in depth have what Home knows', () async {
    final l = await Real.start(await joined());
    await l.signIn(SignIn.other(Source.home(l.homeName))).toList();
    l.choose('discover', 'false'); // nothing from the internet
    final m = await film(l, 'Metropolis'), f = await l.facts(m).last;
    expect([f.age, f.original, f.countries, f.companies], ['PG-13', 'Metropolis, 1927', ['Germany'], ['Ufa']]);
    expect([for (final a in f.awards) (a.name, a.year, a.won)], contains(('Golden Lantern', 1928, true)));
    expect([for (final x in l.marks(m)) '${x.from} ${x.value}'], containsAll(['Rotten Tomatoes 97%', 'TMDB 82%']));
    expect(await get(f.logo), (200, 'image/png'));
    final helm = f.roles.firstWhere((r) => r.name == 'Brigitte Helm');
    expect([helm.plays, helm.id, helm.part, f.roles.any((r) => r.job == 'director')], [true, isNotEmpty, isNotEmpty, true]);
    expect((await get(helm.picture)).$1, 200);
    final who = await l.somebody(helm, m).last;
    expect([who.name, who.about, who.here.map((h) => h.$1.name)], ['Brigitte Helm', contains('on the stage'), contains('Metropolis')]);
    // A show: its seasons with every episode, and one episode by itself.
    final show = await l.item((await l.find('Keeper')).shows.single.id), all = await l.seasons(show).last;
    expect([for (final s in all) s.number], [1, 2]);
    final e = (await l.episodes(show, 1)).first, one = await l.episodeFacts(show, e).last;
    expect([one.number, one.about], [1, isNotEmpty]);
    expect((await l.season(show, 2).last).episodes, isNotEmpty);
  });

  test('a film of Home in other sizes, with small pictures, chapters, extras and its collection', () async {
    final l = await Real.start(await joined());
    await l.signIn(SignIn.other(Source.home(l.homeName))).toList();
    final g = await film(l, 'The General'), p = await l.open(item: g), more = p.more!;
    expect([more.makes, more.converted, more.who, more.bits > 0, more.high > 0], [true, false, 'Home', true, true]);
    final (sheet, _, _) = more.timeline!.at(const Duration(seconds: 60))!;
    expect([(await get(sheet)).$1, more.timeline!.count, more.chapters.length], [200, 90, greaterThan(3)]);
    expect([for (final x in parts.Part.sent(p.item!.times, g.minutes! * 60000)) x.kind], containsAll([parts.Skip.intro, parts.Skip.credits]));
    final small = await l.inSize(p, 1500000);
    expect([small.more!.converted, small.url.contains('.m3u8'), small.item!.id, small.title], [true, true, g.id, p.title]);
    final show = (await l.find('Keeper')).shows.single, e = (await l.episodes(show, 1)).first, one = await l.inSize(await l.open(item: show, episode: e), 1500000);
    expect([one.more!.converted, one.episode!.id], [true, e.id]);

    final m = await film(l, 'Metropolis'), x = (await l.facts(m).last).extras;
    expect([for (final e in x) (e.name, e.kind, e.length)], [('Trailer', 'trailer', '2 min'), ('How the city was built', 'behind', '14 min'), ('A scene that was cut', 'deleted', '4 min')]);
    expect((await get(x[1].picture)).$1, 200);
    final plays = await l.playExtra(m, x[1]);
    expect([(await get(plays.url, plays.headers)).$1, plays.item, plays.title], [200, null, 'How the city was built']);
    await expectLater(l.playExtra(g, x[1]), throwsA(anything), reason: 'only what comes with this one');
    final set = (await l.sets(m)).single;
    expect([set.name, [for (final i in set.items) i.name], set.line], ['Silent cities', ['The General', 'Metropolis'], '2 movies, 3 h 48 min']);
    expect(await l.sets(await film(l, 'Detour')), isEmpty);
    expect(m.versions.where((v) => v.edition == 'Restored'), hasLength(1));
  });

  test('a test looks for nobody on the network', () async {
    final l = await Real.start(await joined());
    expect([await l.home.find().toList(), await l.door().find().toList()], [isEmpty, isEmpty]);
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
