@TestOn('linux')
@Timeout(Duration(seconds: 90))
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:crypto/crypto.dart' show sha256;
import 'package:flutter/foundation.dart' show debugPrint;
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show ExternalLibrary;
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/backup.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/faces.dart';
import 'package:lectusplay/pin_hash.dart';
import 'package:lectusplay/people.dart' show People;
import 'package:lectusplay/real.dart';
import 'package:lectusplay/rust/frb_generated.dart';

import 'clean_up.dart';

// People, the PIN, keys, suggestions, what is left out, and backups: the real library against the pretend service, which also stands in for the places outside.
late final Process tv;
late final int port;
String get good => 'http://127.0.0.1:$port';
final _dirs = <Directory>[];
Directory folder() { final d = Directory.systemTemp.createTempSync('lectusplay-people'); _dirs.add(d); return d; }
Map<String, dynamic> file(Directory d) => jsonDecode(File('${d.path}/lectusplay.json').readAsStringSync()) as Map<String, dynamic>;
void put(Directory d, Map<String, dynamic> m) => File('${d.path}/lectusplay.json').writeAsStringSync(jsonEncode(m));
Future<List<String>> asked() async {
  final c = HttpClient();
  try { return ((jsonDecode(await (await (await c.getUrl(Uri.parse('$good/test/log'))).close()).transform(utf8.decoder).join()) as Map)['log'] as List).cast<String>(); } finally { c.close(force: true); }
}
Future<void> until(FutureOr<bool> Function() ok, String what) async {
  final end = DateTime.now().add(const Duration(seconds: 20));
  while (!await ok()) { if (DateTime.now().isAfter(end)) fail('waited too long: $what'); await Future<void>.delayed(const Duration(milliseconds: 20)); }
}
Future<Real> signedIn(Directory d, {String? outside}) async {
  final l = await Real.start(d, outside: outside);
  await l.signIn(SignIn.xtream([good], 'test', 'x')).drain<void>();
  return l;
}
Future<Item> film(Real l, String name) async => (await l.find(name)).movies.first;
Future<void> watch(Real l, Item i, {int minutes = 5}) async => l.watched(await l.open(item: i), Duration(minutes: minutes), const Duration(minutes: 90));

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

  test('who watched alone before is the first person, with everything', () async {
    final d = folder();
    var l = await signedIn(d);
    final m = await film(l, 'charade');
    l.save(m.id, true);
    await watch(l, m);
    await until(() => l.list.isNotEmpty, 'the card');
    await l.settled();
    // The file as it was before there were people.
    final old = file(d)..remove('people')..remove('who')..remove('own')..remove('searches');
    expect(old.keys, containsAll(['services', 'saved', 'history', 'choices']));
    put(d, old);
    l = await Real.start(d);
    expect([l.people.single.id, l.people.single.name, l.me.kids, l.list.single.id, l.resume.single.item.id], ['0', 'Me', false, m.id, m.id]);
    await l.settled();
    expect(file(d)['saved'], old['saved']);
    expect(file(d)['history'], old['history']);
  });

  test('each has their own list, history, channels and searches', () async {
    final d = folder();
    var l = await signedIn(d);
    final a = await film(l, 'charade'), b = await film(l, 'metropolis');
    l.save(a.id, true);
    await watch(l, a);
    l..searched('charade')..searched('noir')..searched('Charade');
    expect(l.searches, ['Charade', 'noir']);
    Faces.one.read(File('assets/start/faces.json').readAsStringSync());
    final ana = l.savePerson(const Person(name: ' Ana ', face: 'boo'))!;
    expect([ana.name, ana.face, ana.color], ['Ana', 'boo', colors[1]]); // the first one has the first colour
    expect(l.savePerson(ana.but(color: 'Sky'))!.color, 'Sky');
    expect(int.parse(ana.id), allOf(greaterThan(0), lessThan(2147483648)));
    l.become(ana.id);
    expect([l.me.id, l.list, l.resume, l.searches, l.saved(a.id)], [ana.id, isEmpty, isEmpty, isEmpty, false]);
    l.save(b.id, true);
    await watch(l, b);
    await until(() => l.list.isNotEmpty, 'the card');
    await l.settled();

    l = await Real.start(d);
    expect([l.me.name, l.list.single.id, l.resume.single.item.id], ['Ana', b.id, b.id]);
    l.become('0');
    expect([l.list.single.id, l.resume.single.item.id, l.searches.first], [a.id, a.id, 'Charade']);
    expect(l.savePerson(l.people[1].but(name: 'Anna'))!.id, ana.id);
    for (var i = 0; i < People.most - 2; i++) { expect(l.savePerson(Person(name: 'P$i')), isNotNull); }
    expect([l.people.length, l.savePerson(const Person(name: 'One more')), l.people[1].name], [People.most, null, 'Anna']);
    expect({for (final p in l.people) p.id}, hasLength(People.most));

    // The admin stays until somebody else is it; then the first one can go too, and what is left stays whole.
    l.removePerson('0');
    expect([l.people.length, l.people.first.admin], [People.most, true]);
    l.handOver(ana.id);
    expect([for (final p in l.people) if (p.admin) p.id], [ana.id]);
    l.removePerson('0');
    expect([l.me.id, l.list.single.id], [ana.id, b.id]);
    await l.settled();
    expect(file(d)['saved'] ?? const {}, isEmpty);
    for (final p in l.people) { l.removePerson(p.id); }
    expect(l.people, hasLength(1));
  });

  test('the PIN, adult titles and Kids', () async {
    final d = folder(), l = await signedIn(d);
    // Any film will do: its category is told apart by its name.
    expect((await l.find('midnight velvet')).movies, isEmpty);
    expect([l.hasPin, l.unlocked, l.unlock('1234')], [false, false, false]);
    l.setPin('1234');
    expect([l.hasPin, l.unlocked], [true, true]);
    l.choose('adult', 'true');
    await until(() async => (await l.sorts(1)).any((s) => s.adult), 'the categories');
    final all = await l.items(Kind.movie, count: 500);
    l.become('0');
    expect([l.unlocked, l.unlock('0000'), l.unlocked], [false, false, false]);
    final closed = await l.items(Kind.movie, count: 500), adults = {for (final i in all) i.id}.difference({for (final i in closed) i.id});
    expect(l.unlock('1234'), true);
    expect(adults, isNotEmpty);
    {
      l.save(adults.first, true);
      await until(() => l.list.length == 1, 'the card');
      await l.items(Kind.movie);
      l.become('0');
      expect(l.list, isEmpty, reason: 'not named while it is closed');
    }
    final kid = l.savePerson(const Person(name: 'Kim', kids: true))!;
    l.become(kid.id);
    expect(l.unlock('1234'), true); // to leave the profile
    expect({for (final i in await l.items(Kind.movie, count: 500)) i.id}.intersection(adults), isEmpty);
    await l.settled();
    expect(File('${d.path}/lectusplay.json').readAsStringSync(), isNot(contains('1234"')));
    // A PIN of one's own, to come in.
    l.setPinOf(kid.id, '4711');
    expect([l.pinOf(kid.id), l.pinIs(kid.id, '1234'), l.pinIs(kid.id, '4711'), l.unlock('4711')], [true, false, true, false]);
    expect(l.pinRecord(kid.id)!.keys, ['salt', 'hash']);
    l.setPin(null);
    expect([l.hasPin, l.pinOf(kid.id)], [false, true]);
  });

  test('a PIN is hashed as every device does it, and one from before is taken over', () async {
    const salt = '000102030405060708090a0b0c0d0e0f', right = '869e6c8350c5beb0acc399fbaac3b60d220433896b26a647734d0d8f1586e1fa'; // from hashlib of Python
    final w = Stopwatch()..start();
    expect(hashPin('1234', salt: salt), {'salt': salt, 'hash': right});
    debugPrint('one PIN takes ${w.elapsedMilliseconds} ms');
    final d = folder();
    var l = await signedIn(d);
    await l.settled();
    final f = File('${d.path}/lectusplay.json'), m = jsonDecode(f.readAsStringSync()) as Map<String, dynamic>;
    m..['salt'] = 'abc'..['pin'] = base64Encode(sha256.convert(utf8.encode('abc1234')).bytes);
    f.writeAsStringSync(jsonEncode(m));
    l = await Real.start(d);
    expect([l.hasPin, l.pinRecord('0'), l.unlock('0000'), l.unlock('1234')], [true, null, false, true]);
    // Until then nothing of it was where the sync looks.
    expect((l.pinRecord('0')!['hash'] as String).length, 64);
    await l.settled();
    expect([file(d)['pin'], file(d)['salt'], (file(d)['pins'] as Map)['0'].keys], [null, null, ['salt', 'hash']]);
    l = await Real.start(d);
    expect([l.unlock('1235'), l.unlock('1234')], [false, true]);
  });

  test('the fastest address is taken by itself, unless one was chosen by hand', () async {
    final d = folder();
    var l = await signedIn(d);
    await l.settled();
    final m = file(d);
    ((m['services'] as List).single as Map)..['addresses'] = ['http://127.0.0.1:9', good]..['address'] = 'http://127.0.0.1:9';
    put(d, m);
    l = await Real.start(d);
    expect(l.addressNow(1), 'http://127.0.0.1:9');
    await l.begin();
    expect(l.addressNow(1), good);
    l.useAddress(1, 'http://127.0.0.1:9');
    await l.addresses(1);
    expect([l.addressNow(1), l.fastest(1)], ['http://127.0.0.1:9', false]);
  });

  test('the admin: nobody marked is the first, two marked the smaller number', () async {
    final l = Demo();
    expect(l.me.admin, isTrue);
    l.kept['people'] = <dynamic>[<String, dynamic>{'id': '0', 'name': 'A'}, <String, dynamic>{'id': '90', 'name': 'B', 'admin': true}, <String, dynamic>{'id': '7', 'name': 'C', 'admin': true}];
    expect([for (final p in l.people) if (p.admin) p.id], ['7']);
    // Changing a name does not make anybody the admin.
    l.savePerson(const Person(id: '0', name: 'A2', admin: true));
    expect([for (final p in l.people) if (p.admin) p.id], ['7']);
  });

  test('categories that are left out are nowhere', () async {
    final d = folder(), l = await signedIn(d);
    final s = await l.sorts(1), films = await l.items(Kind.movie, count: 500), one = s.firstWhere((c) => c.kind == 1 && c.count > 0 && !c.adult);
    l.leaveOut({one.key: true});
    final less = await l.items(Kind.movie, count: 500);
    expect(less.length, lessThan(films.length));
    await l.settled();
    final again = await Real.start(d);
    expect([again.leftOut, (await again.items(Kind.movie, count: 500)).length], [{one.key}, less.length]);
    again.leaveOut({one.key: false});
    expect(await again.items(Kind.movie, count: 500), hasLength(films.length));
  });

  test('a guide link of the own, a name, an address', () async {
    final l = await signedIn(folder());
    expect(await l.useGuide(1, 'http://127.0.0.1:1/guide.xml'), isNotNull);
    expect(l.guideLink(1), '');
    expect(await l.useGuide(1, '$good/xmltv.php?username=test&password=x'), null);
    expect(l.guideLink(1), contains('xmltv'));
    expect(await l.useGuide(1, ''), null);
    l.rename(1, ' Harbour ');
    expect(l.services.single.name, 'Harbour');
    l.useAddress(1, good);
    expect([l.addressNow(1), l.fastest(1)], [good, false]);
  });

  test('suggestions, marks, Home and keys', () async {
    final d = folder();
    await asked();
    var l = await signedIn(d, outside: good);
    await until(() => l.suggestions('movies').isNotEmpty, 'the rows');
    expect(await l.useKey('tmdb.key', 'nonsense'), contains('TMDB'));
    expect(await l.useKey('tmdb.key', 'K'), null);
    expect([l.choice('tmdb.key', ''), await l.useKey('omdb.key', 'K')], ['K', null]);
    await until(() => l.top.isNotEmpty && l.latest.isNotEmpty && l.suggestions('home').isNotEmpty, 'the rows of Home');
    expect(l.suggestions('home').map((r) => r.title), contains('Popular movies'));
    expect({for (final r in l.suggestions('movies')) r.title}, contains('Best rated'));
    final m = await film(l, 'metropolis');
    expect(l.marks(m), isA<List<Mark>>());
    final t = await l.reviews(m);
    expect({for (final x in t.marks) x.from}, containsAll(['Rotten Tomatoes', 'IMDb', 'Metacritic']));
    expect(l.marks(m), t.marks);
    await watch(l, m);
    await until(() => l.suggestions('movies').any((r) => r.title == 'For you' && r.note == 'Because you watched Metropolis'), 'the row for this person');
    await l.settled();
    // Keys stand apart from the settings that other devices may get.
    expect(file(d)['choices'].toString(), isNot(contains('.key')));
    expect((file(d)['keys'] as Map)['tmdb.key'], 'K');

    // At once after a start, and nobody is asked.
    await Future<void>.delayed(const Duration(milliseconds: 500));
    await asked();
    l = await Real.start(d, outside: good);
    expect([l.suggestions('movies').isNotEmpty, l.top.isNotEmpty], [true, true]);
    expect((await asked()).where((q) => !q.startsWith('/test')), isEmpty);
    l.choose('discover', 'false');
    expect([l.marks(m), (await l.reviews(m)).any], [isEmpty, false]);
  });

  test('a bell rings when the film comes', () async {
    final d = folder();
    var l = await signedIn(d);
    final m = await film(l, 'metropolis');
    l.tellMe(Coming(id: 77, name: 'Metropolis', date: DateTime(1927, 1, 10)), true);
    l.tellMe(Coming(id: 78, name: 'The Long Tide', date: DateTime(2099, 1, 10)), true);
    expect(l.arrivals, isEmpty);
    await l.settled();
    expect((file(d)['bells'] as Map)['78'], {'name': 'The Long Tide', 'date': '2099-01-10'});
    l = await Real.start(d, outside: good);
    expect(l.arrivals.single.id, m.id);
    expect(l.suggestions('home').firstWhere((r) => r.title == 'New movies').items.first.id, m.id);
    l.arrivalSeen(m);
    expect(l.arrivals, isEmpty);
    expect(l.suggestions('home').firstWhere((r) => r.title == 'New movies').items.first.id, m.id, reason: 'still the first for two weeks');
  });

  test('lists of Trakt and MDBList on Home, what was seen there, and how it was', () async {
    final d = folder();
    var l = await signedIn(d, outside: good);
    expect(l.signedIn('trakt'), false);
    l.choose('trakt.id', 'C'); l.choose('trakt.token', 'T'); l.choose('trakt.until', '${DateTime.now().add(const Duration(days: 60)).millisecondsSinceEpoch}');
    expect(await l.useKey('mdblist.key', 'bad'), contains('does not know'));
    expect(l.signedIn('mdblist'), false);
    expect(await l.useKey('mdblist.key', 'M'), isNull);
    final rainy = (await l.listsAt('trakt')).firstWhere((x) => x.name == 'Rainy days'), old = (await l.listsAt('mdblist')).firstWhere((x) => x.name == 'Old and good');
    expect([rainy.count, old.place], [3, 'MDBList']);
    l.putOnHome([old, rainy]);
    await until(() => l.ownRows.length == 2, 'both rows');
    expect([for (final x in l.onHome) l.ownRows[x.key]!.map((i) => i.name).toList()], [['Metropolis'], ['Charade', 'Metropolis']]);
    await expectLater(l.listBehind('https://example.com/a'), throwsA(contains('not the address')));

    // What was seen there, at its own time; a second time brings nothing.
    expect(await l.bringSeen('trakt'), 2);
    final m = await film(l, 'metropolis'), show = (await l.find('keeper')).shows.first;
    expect(l.watchedAll(m.id), true);
    await until(() => DateTime.fromMillisecondsSinceEpoch(((file(d)['history'] as Map?)?[show.id] as Map?)?['when'] as int? ?? 0, isUtc: true).month == 6, 'it is written down with its own time');
    final parts = (file(d)['history'] as Map)[show.id] as Map;
    expect((parts['parts'] as Map).keys, unorderedEquals(['1x1', '1x2']));
    expect(DateTime.fromMillisecondsSinceEpoch(parts['when'] as int, isUtc: true).month, 6);
    expect(await l.bringSeen('trakt'), 0);

    // How it was: kept here, and told at Trakt. MDBList wants the number of a title at IMDb, which these stand-ins do not know (core/tests/discover.rs).
    final c = await film(l, 'charade');
    l.rate(c, 8);
    Future<List<List>> told() async { final c = HttpClient(); try { return ((jsonDecode(await (await (await c.getUrl(Uri.parse('$good/test/told'))).close()).transform(utf8.decoder).join()) as Map)['told'] as List).cast<List>(); } finally { c.close(force: true); } }
    await until(() async => (await told()).where((t) => (t[0] as String).contains('/sync/ratings')).length == 1, 'the mark');
    l.rate(c, 0);
    await until(() async => (await told()).where((t) => (t[0] as String).endsWith('/remove')).length == 1, 'taken back');
    l.rate(m, 9);

    // The rows are there at once the next time, and only for this person.
    await l.settled();
    final f = file(d);
    expect(f['rows'], [['mdblist', '31', 'Old and good'], ['trakt', 'me/rainy-days', 'Rainy days']]);
    l = await Real.start(d, outside: good);
    await until(() => l.ownRows.length == 2, 'the rows from the last time');
    expect(l.rated(m), 9);
    l.savePerson(const Person(name: 'Dee'));
    l.become(l.people.last.id);
    expect([l.onHome.length, l.ownRows.length, l.rated(m)], [0, 0, 0]);
  });

  test('Simkl: a code, then what is watched', () async {
    final l = await signedIn(folder(), outside: good);
    await l.useKey('simkl.id', 'C');
    final s = await l.simklSign();
    expect([s.code, s.address], ['QRST', 'https://simkl.com/pin']);
    expect(await l.simklTry(s), true);
    await watch(l, await film(l, 'charade'));
    await until(() async => (await asked()).any((q) => q.contains('/simkl/scrobble/start')), 'the start');
    l.simklLeave();
    expect(l.signedIn('simkl'), false);
  });

  test('Trakt: a code, then what is watched', () async {
    final l = await signedIn(folder(), outside: good);
    await l.useKey('trakt.id', 'C');
    await l.useKey('trakt.secret', 'S');
    final s = await l.traktSign();
    expect([s.code, s.address], ['AB12CD34', 'https://trakt.tv/activate']);
    await until(() => l.traktTry(s), 'the code');
    expect(l.choice('trakt.token', ''), isNotEmpty);
    await watch(l, await film(l, 'charade'));
    await until(() async => (await asked()).any((q) => q.contains('/trakt/scrobble/start')), 'the start');
    l.traktLeave();
    expect(l.choice('trakt.token', ''), '');
  });

  test('a backup brings everything back, also on another device', () async {
    final l = await signedIn(folder()), m = await film(l, 'charade');
    l.save(m.id, true);
    await watch(l, m);
    l..savePerson(const Person(name: 'Ana', face: 'boo'))..choose('subtitles', 'Large');
    await l.useKey('omdb.key', 'K');
    await until(() => l.list.isNotEmpty, 'the card');
    final text = l.backup(), j = jsonDecode(text) as Map;
    expect((j['service'] as List).single, containsPair('server', good));
    expect((j['saved'] as List).single, allOf(containsPair('list', 'mine'), containsPair('key', m.id)));
    expect((j['watched'] as List).single, allOf(containsPair('pos', 300), containsPair('kind', 1)));
    expect(j['tv'], allOf(containsPair('subsize', 'Large'), containsPair('omdb.key', 'K')));

    final other = await Real.start(folder());
    await expectLater(other.restore('{"a":1}'), throwsFormatException);
    await expectLater(other.restore('nothing'), throwsFormatException);
    await expectLater(other.restore('{"app":"couch-browser","lectusplay":{"services":[{}]}}'), throwsFormatException);
    expect(other.services, isEmpty);
    await other.restore(text);
    expect([other.people.last.name, other.list.single.id, other.resume.single.item.id, other.choice('subtitles', ''), other.choice('omdb.key', '')], ['Ana', m.id, m.id, 'Large', 'K']);
    await other.begin();
    expect((await film(other, 'charade')).id, m.id);
  });

  test('a backup of the TV app', () {
    final m = readBackup(jsonEncode({
      'app': 'couch-browser', 'version': 1, 'couch': {}, 'hidden': [{'service': 1, 'kind': 1, 'id': '9', 'hidden': 1}],
      'tv': {'who': 12, 'people': jsonEncode([{'id': 0, 'name': 'Sam', 'tone': 1, 'kids': false, 'face': 'sofa'}, {'id': 12, 'name': 'Kim', 'kids': true, 'face': 'boo', 'color': 'Teal'}]), 'merge': false, 'subsize': 'Largest', 'refresh': 'week', 'audiolang': 'fr', 'os.key': 'O', 'pin': 'x', 'salt': 'y'},
      'service': [
        {'id': 1, 'kind': 'xtream', 'name': 'My TV', 'server': 'http://a.test', 'user': 'u', 'pass': 'p', 'guide': '', 'more': 'http://b.test\nhttp://c.test', 'way': 'http://b.test', 'off': 0, 'hls': 1, 'screens': 2, 'expires': 5},
        {'id': 2, 'kind': 'm3u', 'name': 'List', 'server': 'http://l.test/x.m3u', 'user': '', 'pass': '', 'off': 0},
        {'id': 3, 'kind': 'jellyfin', 'name': 'Mine', 'server': 'http://j.test', 'user': '', 'pass': '', 'off': 0},
      ],
      'saved': [{'who': 0, 'list': 'fav', 'key': '1:0:5', 'name': 'News', 'icon': '', 'time': 1}, {'who': 12, 'list': 'mine', 'key': '1:1:7', 'name': 'Charade', 'icon': 'i', 'time': 2}, {'who': 0, 'list': 'mine', 'key': '3:1:7', 'name': 'x', 'icon': '', 'time': 2}],
      'watched': [
        {'who': 0, 'key': '1:1:7', 'parent': '', 'title': 'Charade', 'sub': '', 'icon': 'i', 'kind': 1, 'pos': 60, 'len': 600, 'time': 50, 'done': 0, 'ver': '1:1:8'},
        {'who': 0, 'key': '1:2:4:902', 'parent': '1:2:4', 'title': 'Fog', 'sub': 'Season 1, episode 2, The Lamp', 'icon': '', 'kind': 2, 'pos': 30, 'len': 60, 'time': 90, 'done': 0},
        {'who': 0, 'key': '1:2:4:901', 'parent': '1:2:4', 'title': 'Fog', 'sub': 'Season 1, episode 1', 'icon': '', 'kind': 2, 'pos': 60, 'len': 60, 'time': 80, 'done': 1},
      ],
    }));
    expect([for (final s in m['services'] as List) (s['id'], s['on'], s['addresses'], s['playlist'])].toString(), '[(1, true, [http://a.test, http://b.test, http://c.test], ), (2, true, [], http://l.test/x.m3u)]');
    expect([m['who'], m['choices'], m['keys'], m['hidden'], m['pin']], ['12', {'merge': 'false', 'subtitles': 'Largest', 'often': 'Every week', 'language': 'French'}, {'os.key': 'O'}, ['1:1:9'], 'x']);
    expect([for (final p in m['people'] as List) (p['id'], p['face'], p['color'], p['kids'])], [('0', 'sofa', '', false), ('12', 'boo', 'Teal', true)]);
    expect((m['saved'] as Map).keys, ['1:0:5']);
    expect(((m['own'] as Map)['12'] as Map)['saved'].toString(), contains('Charade'));
    final h = m['history'] as Map;
    expect([h['1:1:7']['at'], h['1:1:7']['version'], h['1:2:4']['parts'], h['1:2:4']['episode']['id']], [60, '1:1:8', {'1x1': 1, '1x2': .5}, '902']);
  });
}
