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

// The library of LectusPlay Home with the real app and the real core. Home is tests/fake_home_library.py; this device has joined it already.
late final Process server;
late final String at;
final _dirs = <Directory>[];

Future<dynamic> tell(String path) async {
  final c = HttpClient();
  try { return jsonDecode(await (await (await c.getUrl(Uri.parse('http://$at/test/$path'))).close()).transform(utf8.decoder).join()); } finally { c.close(force: true); }
}
Future<(int, String)> get(String url, [Map<String, String> headers = const {}]) async {
  final c = HttpClient();
  try {
    final q = await c.getUrl(Uri.parse(url));
    headers.forEach(q.headers.set);
    final r = await q.close();
    unawaited(r.drain<void>().catchError((_) {}));
    return (r.statusCode, '${r.headers.contentType}');
  } finally { c.close(force: true); }
}

Future<Directory> joined() async {
  final d = Directory.systemTemp.createTempSync('lectusplay-library');
  _dirs.add(d);
  final c = HttpClient();
  final hello = jsonDecode(await (await (await c.getUrl(Uri.parse('http://$at/v1/hello'))).close()).transform(utf8.decoder).join()) as Map;
  c.close(force: true);
  File('${d.path}/home.jsonl').writeAsStringSync('${jsonEncode({'me': 'a1a1a1a1a1a1a1a1', 'token': 'home-key', 'home': hello['id'], 'name': hello['name'], 'addresses': [at], 'since': 0, 'ahead': 0, 'same': 1, 'off': ['set'], 'removed': false})}\n');
  return d;
}

Future<Item> film(Real l, String name) async => l.item((await l.find(name)).movies.firstWhere((i) => i.name == name).id);

void main() {
  setUpAll(() async {
    // LECTUSPLAY_ROOT: the repository, when the tests run in a copy that lies in another one.
    var d = Directory(Platform.environment['LECTUSPLAY_ROOT'] ?? Directory.current.path);
    while (!File('${d.path}/tests/fake_tv.py').existsSync()) { d = d.parent; }
    await RustLib.init(externalLibrary: ExternalLibrary.open(Platform.environment['LECTUSPLAY_BRIDGE'] ?? '${d.path}/apps/lectusplay/rust/target/release/liblectusplay_bridge.so'));
    final s = await ServerSocket.bind('127.0.0.1', 0), port = s.port;
    await s.close();
    server = await Process.start('python3', ['${d.path}/tests/fake_home_library.py'], environment: {'PORT': '$port'});
    unawaited(server.stderr.drain<void>());
    await server.stdout.transform(utf8.decoder).firstWhere((l) => l.contains('ready'));
    at = '127.0.0.1:$port';
  });
  tearDownAll(() { server.kill(ProcessSignal.sigkill); for (final d in _dirs) { cleanUp(d); } });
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
