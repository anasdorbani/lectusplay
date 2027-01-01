// The backup by itself: into a folder, to a WebDAV server, locked and not, and what goes wrong. The locking is the real one.
import 'dart:convert';
import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated_io.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/auto_backup.dart';
import 'package:lectusplay/demo_home.dart';
import 'package:lectusplay/rust/frb_generated.dart';
import 'package:lectusplay/screens/settings.dart';

import 'look.dart';

void main() {
  group('made', () {
  late Directory dir;
  late Map<String, dynamic> file;
  var now = DateTime(2026, 12, 28, 9, 30), kept = 0;
  AutoBackup make() => AutoBackup(() => file, () => kept++, () => jsonEncode({'app': 'couch-browser', 'n': '${file['services']}'}), (m) async => m == 'gone' ? null : dir.path, now: () => now);
  Map<String, String> folder() => {'where': 'folder', 'path': dir.path, 'place': 'Copies'};
  List<String> names() => [for (final f in dir.listSync()) f.uri.pathSegments.last]..sort();

  setUpAll(() async {
    var d = Directory.current;
    while (!Directory('${d.path}/apps/lectusplay').existsSync()) { d = d.parent; }
    await RustLib.init(externalLibrary: ExternalLibrary.open(Platform.environment['LECTUSPLAY_BRIDGE'] ?? '${d.path}/apps/lectusplay/rust/target/release/liblectusplay_bridge.so'));
  });
  setUp(() { dir = Directory.systemTemp.createTempSync('keep'); file = {'services': [1], 'saved': <String, dynamic>{}}; now = DateTime(2026, 12, 28, 9, 30); kept = 0; });
  tearDown(() => dir.deleteSync(recursive: true));

  test('the first one at once, the next a day later, and five at most', () async {
    final a = make();
    await a.look();
    expect(names(), isEmpty, reason: 'nothing was asked for');
    await a.begin(folder(), password: '');
    expect(names(), ['LectusPlay 2026-12-28 09.30.json']);
    expect([a.on, a.due, a.last, a.problem, a.place], [true, false, now, '', 'Copies']);
    now = now.add(const Duration(hours: 5)); await a.look();
    expect(names().length, 1);
    File('${dir.path}/My own file.json').writeAsStringSync('x');
    for (var i = 0; i < 7; i++) { now = now.add(const Duration(days: 1)); await a.look(); }
    expect(names(), ['LectusPlay 2026-12-31 14.30.json', 'LectusPlay 2027-01-01 14.30.json', 'LectusPlay 2027-01-02 14.30.json', 'LectusPlay 2027-01-03 14.30.json', 'LectusPlay 2027-01-04 14.30.json', 'My own file.json']);
    a.often(week: true);
    now = now.add(const Duration(days: 3)); expect(a.due, isFalse);
    now = now.add(const Duration(days: 4)); expect(a.due, isTrue);
    a.off();
    expect([a.on, file.containsKey('auto'), names().length], [false, false, 6]);
  });

  test('locked: nobody reads it without the password', () async {
    final a = make();
    await expectLater(a.begin(folder(), password: 'short'), throwsA('The password needs 8 characters.'));
    expect([a.on, names()], [false, isEmpty]);
    await a.begin(folder(), password: 'a long password');
    final n = (await a.all()).single, bytes = await a.get(n);
    expect(n, endsWith('.locked'));
    expect(latin1.decode(bytes), isNot(contains('couch-browser')));
    expect(await AutoBackup.read(bytes, 'a long password', (_) async => fail('it is known')), contains('couch-browser'));
    String? wrong = 'x';
    expect(await AutoBackup.read(bytes, 'an older password', (tries) async { wrong = await tries('not this one'); return tries('a long password'); }), contains('couch-browser'));
    expect(wrong, isNull);
    expect(await AutoBackup.read(bytes, '', (_) async => null), isNull);
  });

  test('what goes wrong is said, and a fresh app takes nothing away', () async {
    final a = make();
    await expectLater(a.begin({'where': 'folder', 'path': '${dir.path}/none', 'place': 'None'}, password: ''), throwsA('The folder for the backup is not there.'));
    expect(a.on, isFalse);
    await a.begin(folder(), password: '');
    file['auto']['mark'] = 'gone';
    now = now.add(const Duration(days: 2)); await a.look();
    expect([a.problem, a.due], ['The folder for the backup is not there.', true]);
    file['auto']['mark'] = ''; file['services'] = <dynamic>[];
    await a.look();
    expect(names().length, 1);
    file['services'] = [1]; await a.look();
    expect([a.problem, names().length], ['', 2]);
  });

  test('a WebDAV server: with its name and password, its full disk and its wrong folder', () async {
    HttpOverrides.global = null; // the one of the widget tests answers everything with 400
    final there = <String, List<int>>{}; var full = false;
    final s = await HttpServer.bind('127.0.0.1', 0);
    s.listen((q) async {
      final n = Uri.decodeComponent(q.uri.path.split('/').last), body = await q.fold<List<int>>([], (a, b) => a..addAll(b)), r = q.response;
      if (q.headers.value('authorization') != 'Basic ${base64Encode(utf8.encode('ada:söcret'))}') { r.statusCode = 401; r.headers.set('WWW-Authenticate', 'Basic realm="x"'); }
      else if (!q.uri.path.startsWith('/dav/copies/')) { r.statusCode = 404; }
      else if (q.method == 'PROPFIND') {
        r.statusCode = 207;
        r.write('<?xml version="1.0"?><d:multistatus xmlns:d="DAV:"><d:response><d:href>/dav/copies/</d:href></d:response>${[for (final k in [...there.keys, 'Other.txt']) '<d:response><d:href>/dav/copies/${Uri.encodeComponent(k)}</d:href></d:response>'].join()}</d:multistatus>');
      }
      else if (q.method == 'PUT') { if (full) { r.statusCode = 507; } else { there[n] = body; r.statusCode = 201; } }
      else if (q.method == 'GET') { r.add(there[n]!); }
      else if (q.method == 'DELETE') { there.remove(n); r.statusCode = 204; }
      await r.close();
    });
    addTearDown(() => s.close(force: true));
    Map<String, String> to(String path, String pass) => {'where': 'dav', 'url': 'http://127.0.0.1:${s.port}$path', 'user': 'ada', 'pass': pass, 'place': '127.0.0.1'};
    final a = make();
    await expectLater(a.begin(to('/dav/copies', 'no'), password: ''), throwsA('The server for the backup did not accept the name and password.'));
    await expectLater(a.begin(to('/dav/none', 'söcret'), password: ''), throwsA('This folder is not on the server.'));
    await a.begin(to('/dav/copies', 'söcret'), password: 'a long password');
    for (var i = 0; i < 6; i++) { now = now.add(const Duration(days: 1)); await a.look(); }
    expect(there.length, 5);
    expect((await a.all()).first, 'LectusPlay 2027-01-03 09.30.locked');
    expect(await AutoBackup.read(await a.get((await a.all()).first), a.password, (_) async => null), contains('couch-browser'));
    full = true; now = now.add(const Duration(days: 1)); await a.look();
    expect(a.problem, 'The server for the backup is full.');
    await s.close(force: true); await a.look();
    expect(a.problem, 'The server for the backup does not answer.');
  });
  });
  for (final (n, s) in const [('phone', phone), ('desk', computer)]) {
    testWidgets('looks: $n', (t) async {
      AutoBackup.one = AutoBackup(() => {'services': [1], 'auto': {'where': 'dav', 'place': 'cloud.example', 'lock': 'x', 'last': DateTime(2026, 12, 28, 18, 50).millisecondsSinceEpoch}}, () {}, () => '{}', (_) async => null, now: () => DateTime(2026, 12, 28, 20, 59));
      DemoHome.one.joined = false; addTearDown(() { AutoBackup.one = null; DemoHome.one.joined = true; });
      await look(t, 'keep-$n', s, home: const SettingsScreen(page: 'backup'));
    });
  }
}
