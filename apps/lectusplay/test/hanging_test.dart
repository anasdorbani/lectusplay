@TestOn('linux')
@Timeout(Duration(seconds: 120))
library;

import 'dart:async';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/real.dart';

import 'home_library.dart';

// No internet, and in the worst way: every place outside takes the call and never says a word. What Home gives must be there at once all the same.
void main() {
  late ServerSocket silent;
  final held = <Socket>[];
  setUpAll(() async {
    // As little as a small phone has.
    await Process.run('taskset', ['-a', '-c', '-p', '0,1', '$pid']);
    await begin();
    silent = await ServerSocket.bind('127.0.0.1', 0);
    silent.listen((s) { held.add(s); s.listen((_) {}, onError: (_) {}); });
  });
  tearDownAll(() { end(); for (final s in held) { s.destroy(); } silent.close(); });
  setUp(() => tell('reset'));

  test('lists, a page, episodes and Play are quick though nobody outside answers', () async {
    final dir = await joined(), l = await Real.start(dir, outside: 'http://127.0.0.1:${silent.port}');
    await l.signIn(SignIn.other(Source.home(l.homeName))).toList();
    unawaited(l.begin().catchError((_) {}));
    final films = await l.items(Kind.movie), shows = await l.items(Kind.show);
    // Everything that the first pages ask others about.
    for (final i in [...films, ...shows]) { unawaited(l.reviews(i)); l.marks(i); l.facts(i).listen((_) {}, onError: (_) {}); }
    for (final s in shows) { l.seasons(s).listen((_) {}, onError: (_) {}); l.season(s, 1).listen((_) {}, onError: (_) {}); }
    await Future<void>.delayed(const Duration(milliseconds: 500));
    expect(held, isNotEmpty, reason: 'nobody outside was asked, so this shows nothing');
    final took = <String, int>{};
    Future<T> timed<T>(String what, Future<T> Function() f) async { final w = Stopwatch()..start(); final r = await f(); took[what] = w.elapsedMilliseconds; return r; }
    expect(await timed('list', () => l.shelves(Kind.show)), isNotEmpty);
    final show = await timed('page', () => l.item(shows.firstWhere((s) => s.name.contains('Keeper')).id));
    final e = await timed('episodes', () => l.episodes(show, 1));
    expect((await timed('play', () => l.open(item: show, episode: e.first))).url, isNotEmpty);
    expect(await timed('facts', () => l.facts(show).first), isNotNull);
    expect((await timed('dots', () => l.seasons(show).first)).length, 2);
    expect((await timed('episode', () => l.episodeFacts(show, e.first).first)).number, 1);
    // The app is closed and opened again, still without internet.
    final again = await timed('start', () => Real.start(dir, outside: 'http://127.0.0.1:${silent.port}'));
    unawaited(again.begin().catchError((_) {}));
    expect(await timed('first list after a start', () => again.shelves(Kind.movie)), isNotEmpty);
    final other = shows.firstWhere((s) => s.id != show.id, orElse: () => show);
    expect((await timed('episodes after a start', () => again.episodes(other, 1))), isNotEmpty);
    expect(await timed('facts after a start', () => again.facts(show).first), isNotNull);
    // ignore: avoid_print
    print('In milliseconds: $took');
    for (final x in took.entries) { expect(x.value, lessThan(2000), reason: x.key); }
  });
}
