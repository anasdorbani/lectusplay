import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show ExternalLibrary;
import 'package:lectusplay/data.dart';
import 'package:lectusplay/real.dart';
import 'package:lectusplay/rust/frb_generated.dart';

import 'clean_up.dart';

// For tests of the library of LectusPlay Home with the real core. Home is tests/fake_home_library.py; this device has joined it already.
Process? server;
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

/// The folder of an app that has joined this Home already.
Future<Directory> joined([String token = 'home-key']) async {
  final d = Directory.systemTemp.createTempSync('lectusplay-library');
  _dirs.add(d);
  final c = HttpClient();
  final hello = jsonDecode(await (await (await c.getUrl(Uri.parse('http://$at/v1/hello'))).close()).transform(utf8.decoder).join()) as Map;
  c.close(force: true);
  File('${d.path}/home.jsonl').writeAsStringSync('${jsonEncode({'me': 'a1a1a1a1a1a1a1a1', 'token': token, 'home': hello['id'], 'name': hello['name'], 'addresses': [at], 'since': 0, 'ahead': 0, 'same': 1, 'off': ['set'], 'removed': false})}\n');
  return d;
}

/// A film as its page has it.
Future<Item> film(Real l, String name) async => l.item((await l.find(name)).movies.firstWhere((i) => i.name == name).id);

/// The real core.
Future<Directory> core() async {
  // LECTUSPLAY_ROOT: the repository, when the tests run in a copy that lies in another one.
  var d = Directory(Platform.environment['LECTUSPLAY_ROOT'] ?? Directory.current.path);
  while (!File('${d.path}/tests/fake_tv.py').existsSync()) { d = d.parent; }
  await RustLib.init(externalLibrary: ExternalLibrary.open(Platform.environment['LECTUSPLAY_BRIDGE'] ?? '${d.path}/apps/lectusplay/rust/target/release/liblectusplay_bridge.so'));
  return d;
}

Future<void> begin() async {
  final d = await core();
  final s = await ServerSocket.bind('127.0.0.1', 0), port = s.port;
  await s.close();
  final p = server = await Process.start('python3', ['${d.path}/tests/fake_home_library.py'], environment: {'PORT': '$port'});
  unawaited(p.stderr.drain<void>());
  await p.stdout.transform(utf8.decoder).firstWhere((l) => l.contains('ready'));
  at = '127.0.0.1:$port';
}

void end() { server?.kill(ProcessSignal.sigkill); for (final d in _dirs) { cleanUp(d); } }
