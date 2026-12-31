@TestOn('linux')
@Timeout(Duration(seconds: 90))
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show ExternalLibrary;
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/browse.dart' show Ask;
import 'package:lectusplay/data.dart';
import 'package:lectusplay/limits.dart';
import 'package:lectusplay/real.dart';
import 'package:lectusplay/record.dart';
import 'package:lectusplay/rust/frb_generated.dart';

import 'clean_up.dart';

// What a person with limits finds: the real library and core against the pretend service.
late final Process tv;
late final int port;
final _dirs = <Directory>[];
Directory folder() { final d = Directory.systemTemp.createTempSync('lectusplay-limits'); _dirs.add(d); return d; }
Map<String, dynamic> file(Directory d) => jsonDecode(File('${d.path}/lectusplay.json').readAsStringSync()) as Map<String, dynamic>;
Future<Real> signedIn(Directory d, {String? outside}) async {
  final l = await Real.start(d, outside: outside);
  await l.signIn(SignIn.xtream(['http://127.0.0.1:$port'], 'test', 'x')).drain<void>();
  return l;
}
Future<void> until(FutureOr<bool> Function() ok, String what) async {
  final end = DateTime.now().add(const Duration(seconds: 20));
  while (!await ok()) { if (DateTime.now().isAfter(end)) fail('waited too long: $what'); await Future<void>.delayed(const Duration(milliseconds: 20)); }
}
/// All that was asked for before is in the lists.
Future<void> calm(Real l) async { await l.items(Kind.movie); await Future<void>.delayed(const Duration(milliseconds: 400)); await l.items(Kind.movie); }

/// Everything somebody can come across, as one text.
Future<String> all(Real l) async {
  final out = StringBuffer(), kinds = [Kind.movie, Kind.show];
  void items(Iterable<Item> x) { for (final i in x) { out.writeln('${i.name} ${i.versions.map((v) => v.name)}'); } }
  void channels(Iterable<Channel> x) { for (final c in x) { out.writeln(c.name); } }
  for (final k in kinds) {
    items(await l.items(k, count: 500)); items((await l.page(k, const Ask(all: true), count: 500)).items);
    for (final s in await l.shelves(k)) { items(s.items); for (final a in s.apps) { items(a.top); } }
    final c = await l.choices(k);
    out.writeln([for (final g in [...c.kinds, ...c.categories, ...c.languages, ...c.apps]) g.name]);
  }
  for (final s in ['live', 'movies', 'shows']) { out.writeln(l.groups(s)); }
  channels(await l.channels()); channels(l.onNow); channels(await l.recent());
  for (final g in await l.categories()) { out.writeln(g.name); channels(await l.inside(g)); }
  for (final w in ['night', 'nosferatu', 'pitch', 'court', 'horror', 'sport', 'keeper']) {
    final f = await l.find(w);
    items([...f.movies, ...f.shows]); channels(f.channels);
    for (final a in await l.programmes(w)) { out.writeln(a.channel.name); }
  }
  for (final s in ['home', 'movies', 'shows']) { for (final r in l.suggestions(s)) { out.writeln(r.title); items(r.items); } }
  items([...l.featured, ...l.list, for (final r in l.resume) r.item, for (final b in l.history) b.item]);
  return out.toString();
}

void main() {
  setUpAll(() async {
    var d = Directory(Platform.environment['LECTUSPLAY_ROOT'] ?? Directory.current.path);
    while (!File('${d.path}/tests/fake_tv.py').existsSync()) { d = d.parent; }
    await RustLib.init(externalLibrary: ExternalLibrary.open(Platform.environment['LECTUSPLAY_BRIDGE'] ?? '${d.path}/apps/lectusplay/rust/target/release/liblectusplay_bridge.so'));
    final s = await ServerSocket.bind('127.0.0.1', 0);
    port = s.port;
    await s.close();
    tv = await Process.start('python3', ['${d.path}/tests/fake_tv.py'], environment: {'PORT': '$port'});
    unawaited(tv.stderr.drain<void>());
    await tv.stdout.transform(utf8.decoder).firstWhere((l) => l.contains('ready'));
  });
  tearDownAll(() { tv.kill(ProcessSignal.sigkill); for (final d in _dirs) { cleanUp(d); } });

  test('hidden groups are nowhere, and the others keep theirs', () async {
    final d = folder();
    var l = await signedIn(d);
    l.setPin('1234');
    final kid = l.savePerson(const Person(name: 'Alex'))!.id;
    final horror = (await l.find('nosferatu')).movies.first, comedy = (await l.find('the general')).movies.first, pitch = (await l.find('pitch one')).channels.first, news = (await l.find('harbour news')).channels.first;
    final sid = l.sidOf(l.services.first.id);
    expect(sid, isNot('1'), reason: 'the same on every device');
    // Everybody has both in their history and list; the versions that stand for the admin's stay.
    for (final who in ['0', kid]) {
      l.become(who); await calm(l);
      for (final i in [horror, comedy]) { l.save(i.id, true); l.watched(await l.open(item: i), const Duration(minutes: 5), const Duration(minutes: 90)); }
      for (final c in [pitch, news]) { await l.open(channel: c); }
    }
    l.become('0'); await calm(l);
    final before = await all(l), saved = [for (final i in l.list) i.id];
    expect(before, allOf(contains('Nosferatu'), contains('Pitch One'), contains('Horror')));

    l.setLimit(kid, l.limitOf(kid).withRule(sid, 1, false, ['23', '52']).withRule(sid, 0, false, ['2', '8']));
    l.become(kid); await calm(l);
    final now = await all(l);
    for (final x in ['Nosferatu', 'Living Dead', 'Phantom of the Opera', 'Pitch One', 'Court Two', 'Stade Un', 'Horror']) { expect(now, isNot(contains(x)), reason: x); }
    expect(now, allOf(contains('The General'), contains('Harbour News')));
    expect([l.list.map((i) => i.id), l.history.map((b) => b.item.id), l.shows(horror.id)], [[comedy.id], [comedy.id], false]);
    await expectLater(l.open(item: horror), throwsA(anything));
    await expectLater(l.open(channel: pitch), throwsA(anything));
    expect((await l.open(channel: news)).url, isNotEmpty);
    expect([for (final c in await l.channels()) c.id], isNot(contains(pitch.id)), reason: 'next and previous go through these');

    // Recordings are of everybody: those of hidden channels are not named, also when they were there before the app opened.
    final list = File('${folder().path}/recordings.json')..writeAsStringSync(jsonEncode([for (final (i, c) in [pitch, news].indexed) Plan(id: i + 1, record: true, channel: c, title: c.name, start: DateTime(2026), stop: DateTime(2026, 1, 1, 1), state: 'done')]));
    final kept = Plans(lib: l, file: list);
    await kept.read();
    expect(kept.shown.map((p) => p.channel.id), isNot(contains(pitch.id)));
    await until(() => kept.shown.length == 1, 'the one that is allowed');
    expect(kept.shown.single.channel.id, news.id);
    await kept.settled(); kept.dispose();

    // The admin has everything as before, also after a new start; so has Alex, once nothing is hidden.
    l.become('0'); await calm(l);
    expect([for (final i in l.list) i.id], saved);
    expect(await all(l), before);
    l.become(kid); await l.settled();
    l = await Real.start(d); await calm(l);
    expect([l.me.id, l.list.map((i) => i.id)], [kid, [comedy.id]]);
    expect(await all(l), isNot(contains('Nosferatu')));
    l.become('0'); l.setLimit(kid, Limit.none); l.become(kid); await calm(l);
    expect(l.list.map((i) => i.id), containsAll([horror.id, comedy.id]));
    await l.settled();
  });

  test('only what is allowed, and services', () async {
    final l = await signedIn(folder());
    final who = l.savePerson(const Person(name: 'Kit'))!.id, sid = l.sidOf(l.services.first.id);
    l.setLimit(who, Limit.none.withRule(sid, 1, true, ['21']).withRule(sid, 0, true, []).withRule(sid, 2, true, []));
    l.become(who); await calm(l);
    expect({for (final i in await l.items(Kind.movie, count: 500)) i.name}, {'The General', 'Safety Last!', 'Sherlock Jr.'});
    expect([await l.channels(), await l.items(Kind.show)], [isEmpty, isEmpty]);
    l.become('0'); l.setLimit(who, const Limit({'services': []})); l.become(who); await calm(l);
    expect([await l.items(Kind.movie), await l.channels(), (await l.find('general')).movies], [isEmpty, isEmpty, isEmpty]);
  });

  test('seen as somebody, the file stays as it was', () async {
    final d = folder(), l = await signedIn(d);
    final who = l.savePerson(const Person(name: 'Kit'))!.id, sid = l.sidOf(l.services.first.id);
    l.setLimit(who, Limit.none.withRule(sid, 1, false, ['23', '52']));
    await l.settled();
    l.see(who); await calm(l);
    expect((await l.find('nosferatu')).movies, isEmpty);
    final f = (await l.find('the general')).movies.first;
    l..watched(await l.open(item: f), const Duration(minutes: 9), const Duration(minutes: 90))..save(f.id, true)..searched('trains');
    await l.open(channel: (await l.channels()).first);
    l.see(null); await calm(l);
    l.keep(); await l.settled();
    expect((await l.find('nosferatu')).movies, isNotEmpty);
    final own = (file(d)['own'] as Map?)?[who] as Map? ?? const {};
    expect([own['history'] ?? const {}, own['saved'] ?? const {}, own['searches'] ?? const [], own['recent'] ?? const [], l.history, l.searches], everyElement(isEmpty));
  });

  test('old data opens unchanged, and a child gets the age of a child', () async {
    final d = folder();
    var l = await signedIn(d);
    final m = (await l.find('charade')).movies.first;
    l.save(m.id, true);
    await until(() => l.list.isNotEmpty, 'the card');
    await l.settled();
    final f = File('${d.path}/lectusplay.json'), old = file(d)..['people'] = [{'id': '0', 'name': 'Me', 'kids': false}, {'id': '7', 'name': 'Two', 'kids': false}, {'id': '9', 'name': 'Kit', 'kids': true}];
    for (final k in ['limits', 'used', 'more', 'pins']) { old.remove(k); }
    f.writeAsStringSync(jsonEncode(old));
    l = await Real.start(d); await calm(l);
    expect([l.me.id, l.me.admin, l.list.single.id, l.limitOf('7').raw, l.limitOf('9').age], ['0', true, m.id, isEmpty, 12]);
    final n = (await l.items(Kind.movie, count: 500)).length;
    l.become('7'); await calm(l);
    expect([(await l.items(Kind.movie, count: 500)).length, l.maySet, l.mayRecord, l.timeLeft('7')], [n, true, true, null]);
    l.become('9'); await calm(l);
    expect([(await l.items(Kind.movie, count: 500)).length, l.maySet, l.mayRecord], [n, false, false], reason: 'no age is known here, and those are shown');
    await l.settled();
  });

  test('ages from outside: known ones are hidden, unknown ones counted', () async {
    // Stands in for Wikidata; every other place outside is not there.
    final w = await HttpServer.bind('127.0.0.1', 0);
    addTearDown(() => w.close(force: true));
    w.listen((r) {
      final q = r.uri.queryParameters['query'] ?? '';
      final l = q.contains('Q20644797') ? [('Nosferatu', '1922'), ('Charade', '1963')] : q.contains('Q20644795') ? [('The General', '1926')] : const <(String, String)>[];
      if (!q.contains('rdfs:label ?l') || !q.contains('P1981') && !q.contains('P1657')) r.response.statusCode = 404;
      r.response..write(jsonEncode({'results': {'bindings': [for (final (n, y) in l) {'l': {'value': n}, 'y': {'value': y}}]}}))..close();
    });
    final l = await signedIn(folder(), outside: 'http://127.0.0.1:${w.port}');
    final who = l.savePerson(const Person(name: 'Kit'))!.id;
    l.setLimit(who, const Limit({'age': 12}));
    final (unknown, of) = await l.unknownAges();
    expect([of - unknown, unknown > 0], [3, true]);
    l.become(who); await calm(l);
    Set<String> names(List<Item> l) => {for (final i in l) i.name};
    final some = names(await l.items(Kind.movie, count: 500));
    expect([some.contains('Nosferatu'), some.contains('Charade'), some.contains('The General'), some.contains('Metropolis')], [false, false, true, true]);
    l.become('0'); l.setLimit(who, const Limit({'age': 12, 'unrated': false})); l.become(who); await calm(l);
    expect(names(await l.items(Kind.movie, count: 500)), {'The General'});
    expect(await l.channels(), isNotEmpty);
  });
}
