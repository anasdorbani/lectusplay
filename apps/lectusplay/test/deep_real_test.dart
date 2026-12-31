@TestOn('linux')
@Timeout(Duration(seconds: 90))
library;

import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/real.dart';

import 'home_library.dart';

/// The places outside as the tests of the TV app have them (app/src/test/resources): the first rule whose word is in the question answers.
Future<HttpServer> places(String file) async {
  final rules = <(String, String)>[];
  for (final p in File('${Platform.environment['LECTUSPLAY_ROOT'] ?? '../..'}/app/src/test/resources/$file').readAsStringSync().split(RegExp(r'\n(?=@)')).skip(1)) {
    final end = p.indexOf('\n'), head = p.substring(0, end), body = p.substring(end + 1).trim();
    if (!head.startsWith('@rows ')) { rules.add((head.substring(2), body)); continue; }
    rules.add((head.substring(6), jsonEncode({'results': {'bindings': [for (final r in body.split('\n')) {for (final f in r.split('|')) f.split('=').first: {'value': f.substring(f.indexOf('=') + 1).replaceAll('Q:', 'http://www.wikidata.org/entity/')}}]}})));
  }
  final s = await HttpServer.bind('127.0.0.1', 0);
  s.listen((q) async {
    final asked = Uri.decodeFull('${q.uri}'), body = await utf8.decodeStream(q), a = rules.where((r) => asked.contains(r.$1) || Uri.decodeQueryComponent(body.replaceAll('%', '%25')).contains(r.$1)).firstOrNull;
    q.response..statusCode = a == null ? 404 : 200..headers.contentType = ContentType.json..add(utf8.encode(a?.$2 ?? '{}'));
    await q.response.close();
  });
  return s;
}

void main() {
  setUpAll(begin);
  tearDownAll(end);
  setUp(() => tell('reset'));

  test('an episode that is not here says its own story, and never that of its show', () async {
    final outside = await places('keepers_log.txt');
    addTearDown(outside.close);
    final l = await Real.start(await joined(), outside: 'http://127.0.0.1:${outside.port}');
    await l.signIn(SignIn.other(Source.home(l.homeName))).toList();
    final show = await l.item((await l.find('Keeper')).shows.single.id), told = await l.season(show, 1).last;
    expect([show.plot, told.episodes.length], [isNotEmpty, greaterThan(1)]);
    for (final x in told.episodes) {
      final e = Episode(id: '', season: x.season, number: x.number, name: x.name, picture: x.still, date: x.date);
      final all = await l.episodeFacts(show, e).toList(), last = all.last;
      for (final f in all) { expect(f.about, isNot(show.plot), reason: '${x.number}'); }
      expect([last.about, last.still], [x.about, x.still], reason: '${x.number}');
      // Who is in this one, and nobody because they are in the show.
      expect([for (final g in last.guests) (g.name, g.part)], [for (final g in x.guests) (g.name, g.part)], reason: '${x.number}');
    }
    expect(told.episodes.any((e) => e.guests.any((g) => g.part.isNotEmpty)), true, reason: 'the shared answers have guests with parts');
    // One nobody knows: nothing at all.
    final none = await l.episodeFacts(show, const Episode(id: '', season: 1, number: 99, name: 'Episode 99', picture: '')).last;
    expect([none.about, none.still, none.guests, none.directors], ['', '', isEmpty, isEmpty]);
    // One that is here: whom the service names and whom others name, each once, with their parts.
    final here = (await l.episodes(show, 1)).first, f = await l.episodeFacts(show, here).last, names = [for (final g in f.guests) g.name];
    expect(names.toSet().length, names.length);
    expect(names, containsAll([for (final g in told.episodes.first.guests) g.name]));
    expect((await l.facts(show).last).from.where((s) => s.startsWith('TVmaze')), hasLength(1));
  });
}
