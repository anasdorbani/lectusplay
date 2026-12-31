@TestOn('linux')
@Timeout(Duration(seconds: 150))
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/library_admin.dart';
import 'package:lectusplay/moving.dart';
import 'package:lectusplay/real.dart';
import 'package:lectusplay/rust/api/home.dart' show NoHome;
import 'package:lectusplay/screens/lib_edit.dart' show changedAt;

import 'care_real_test.dart' show until;
import 'clean_up.dart';
import 'home_library.dart' show core;

// What the pages of the library and of moving over ask, with the real core on two devices, the real LectusPlay Home, and a small Jellyfin (tests/library_moving_test.py). Needs ffmpeg.
// Build both first: apps/r.sh lectusplay/rust cargo build --release, and apps/r.sh home cargo build --release

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  HttpOverrides.global = null;
  late final Directory root, all;
  late final int port;
  late final Process home, old;
  late final String oldAt;
  final said = StringBuffer();
  late final Real mia, leo;
  late final LibraryAdmin lib;

  setUpAll(() async {
    root = await core();
    all = Directory.systemTemp.createTempSync('lectusplay-admin');
    final made = await Process.run('python3', ['-c', 'import sys, pathlib; sys.path.insert(0, sys.argv[1]); from library_api_test import folder; folder(pathlib.Path(sys.argv[2]))', '${root.path}/tests', '${all.path}/films']);
    expect(made.exitCode, 0, reason: '${made.stderr}');
    Directory('${all.path}/more/Quiet').createSync(recursive: true);
    File('${all.path}/films/A Quiet River (2003).mkv').copySync('${all.path}/more/Tide (1950).mkv').writeAsBytesSync([1, 2, 3, 4], mode: FileMode.append);
    old = await Process.start('python3', ['-u', '-c', 'import sys; sys.path.insert(0, sys.argv[1]); from library_moving_test import Old, ThreadingHTTPServer as T; s = T(("127.0.0.1", 0), Old); print(s.server_port); s.serve_forever()', '${root.path}/tests']);
    unawaited(old.stderr.drain<void>());
    oldAt = '127.0.0.1:${(await old.stdout.transform(utf8.decoder).first).trim()}';
    final s = await ServerSocket.bind('127.0.0.1', 0); port = s.port; await s.close();
    // Never the usual port, never a look around for TVs, and nobody outside is asked.
    home = await Process.start(Platform.environment['LECTUSPLAY_HOME'] ?? '${root.path}/apps/home/target/release/lectusplay-home', ['--data', '${all.path}/data', '--port', '$port', '--films', '${all.path}/films'], environment: {'HOME_FOUND_PORT': '0', 'HOME_SCREENS': 'off', 'HOME_OUTSIDE': 'http://127.0.0.1:1'});
    unawaited(home.stderr.transform(utf8.decoder).forEach(said.write));
    await home.stdout.transform(utf8.decoder).firstWhere((l) => l.contains('running'));
    mia = await Real.start(Directory('${all.path}/mia'));
    mia.savePerson(mia.me.but(name: 'Mia'));
    await mia.home.join('127.0.0.1:$port');
    final p = mia.savePerson(const Person(name: 'Leo', kids: true))!;
    await mia.home.sync();
    leo = await Real.start(Directory('${all.path}/leo'));
    await leo.home.join('127.0.0.1:$port', code: (await mia.home.code()).digits);
    await until(() => leo.people.any((x) => x.id == p.id), 'the other person');
    leo.become(p.id);
    for (final l in [mia, leo]) { l.home.front(true); } // they hear of new films
    lib = LibraryAdmin(mia.home);
    await until(() async { final n = await lib.now(); return !n.scan.on && n.count('movies') == 2 && n.count('shows') == 1; }, 'the first look');
    await until(() => mia.librarySid != null && leo.librarySid != null, 'the library as a service');
  });
  tearDownAll(() { for (final l in [mia, leo]) { l.home.front(false); } home.kill(ProcessSignal.sigkill); old.kill(ProcessSignal.sigkill); cleanUp(all); });

  Future<Item?> film(Real l, String name) async => (await l.find(name)).movies.where((i) => i.name == name).firstOrNull;

  test('folders: where they are, one more, and who sees it', () async {
    final top = await lib.places(), in1 = await lib.places(all.path);
    expect([top.path, top.up], ['/', '']); expect([for (final f in in1.folders) f.$1], containsAll(['films', 'more'])); expect(in1.up, Directory(all.path).parent.path);
    await expectLater(lib.places('relative'), throwsA(isA<NoHome>().having((e) => e.words, 'words', 'This folder cannot be chosen.')));
    await lib.add('Quiet ones', '${all.path}/more', FolderKind.films);
    await until(() async => (await lib.now()).folders.where((f) => f.name == 'Quiet ones').firstOrNull?.count == 1, 'the new folder');
    final n = await lib.now(), f = n.folders.last; expect([f.kind, f.there, f.fixed, n.folders.first.fixed], [FolderKind.films, true, false, true]); expect(n.scan.last, isNotNull);
    await until(() async => await film(mia, 'Tide') != null && await film(leo, 'Tide') != null, 'its film in both apps');
    // Kept from Leo: the app and Home both hide it.
    mia.setLimit(leo.me.id, mia.withFolder(leo.me.id, f, false)); await mia.home.sync();
    await until(() async { await leo.home.sync(); return !leo.seesFolder(leo.me.id, f) && await film(leo, 'Tide') == null; }, 'that it is hidden');
    expect(await film(mia, 'Tide'), isNotNull); expect(await film(leo, 'A Quiet River'), isNotNull);
    mia.setLimit(leo.me.id, mia.withFolder(leo.me.id, f, true)); await mia.home.sync();
    await until(() async { await leo.home.sync(); return await film(leo, 'Tide') != null; }, 'that it is back');
    await lib.change(f, {'name': 'Seas'}); expect((await lib.now()).folders.last.name, 'Seas');
  });

  test('settings, and looking again', () async {
    await lib.set({'language': 'fr', 'country': 'CA', 'nfo': true}); final n = await lib.now(); expect([n.language, n.country, n.on('nfo'), n.on('tmdb')], ['fr', 'CA', true, false]);
    await lib.set({'language': 'en', 'country': 'US', 'nfo': false, 'outside': false});
    await lib.scan(folder: n.folders.last.id); await lib.scan(all: true);
    await until(() async => !(await lib.now()).scan.on, 'the end of looking');
  });

  test('a title is changed by hand, and the app follows', () async {
    final x = (await film(mia, 'Tide'))!, id = changedAt(mia, x)!; expect(changedAt(leo, x), isNull);
    await lib.say(id, {'name': 'The Tide', 'about': 'Water comes and goes.', 'genres': ['Sea'], 'age': '12', 'year': 1951});
    final k = await lib.item(id); expect([k.text('name'), k.text('year'), k.text('genres'), k.text('age'), k.byHand('about'), k.files.length, k.raw['joined']], ['The Tide', '1951', 'Sea', '12', true, 1, false]);
    await until(() async => await film(mia, 'The Tide') != null, 'the new name'); expect((await mia.item((await film(mia, 'The Tide'))!.id)).year, 1951);
    await lib.say(id, {'name': null, 'year': null}); expect([(await lib.item(id)).text('name'), (await lib.item(id)).byHand('name')], ['Tide', false]);
    await until(() async => await film(mia, 'Tide') != null, 'the old name');
    await expectLater(lib.say(id, {'strange': 1}), throwsA(isA<NoHome>()));
    await lib.bring(id, 'poster', File('${root.path}/apps/lectusplay/assets/demo/film-1.jpg').readAsBytesSync()); final p = await lib.pictures(id, 'poster'); expect(p.where((x) => x.chosen), hasLength(1)); expect(p.first.show, startsWith('/media/'));
    final c = HttpClient(), r = await (await c.getUrl(Uri.parse(pictureAt(await mia.home.base(), p.first.show)))).close(); expect(r.statusCode, 200, reason: 'a picture of Home needs no token'); await r.drain<void>(); c.close();
    // Nobody outside is asked here, so nothing is found; none of them is remembered.
    await lib.none(id); expect((await lib.unsure()).any((u) => u.id == id), isFalse);
  });

  test('joined and taken apart', () async {
    final a = changedAt(mia, (await film(mia, 'Tide'))!)!, b = changedAt(mia, (await film(mia, 'A Quiet River'))!)!;
    await lib.join([a, b]); final k = await lib.item(a); expect(k.files, hasLength(2));
    await until(() async => await film(mia, 'A Quiet River') == null, 'that they are one');
    await lib.part(a, [k.files.firstWhere((f) => f.name.contains('River')).id]);
    await until(() async => await film(mia, 'A Quiet River') != null && await film(mia, 'Tide') != null, 'that they are two');
    await expectLater(lib.part(a), throwsA(isA<NoHome>().having((e) => e.words, 'words', 'There is only one.')));
  });

  test('a household comes over from Jellyfin', () async {
    final m = Moving(mia.home), s = await m.look(oldAt); expect([s.kind, s.name, s.code], ['jellyfin', 'Old shelf', true]);
    await expectLater(m.login('Mia', 'wrong'), throwsA(isA<NoHome>().having((e) => e.words, 'words', endsWith('.'))));
    await m.login('Mia', 'old-server-pass');
    final h = await m.people(); expect([for (final p in h.people) p.name], ['Mia', 'Leo', 'Kim']); expect(h.people.first.choice, {'is': {'who': mia.me.id}}); expect((h.people.last.choice! as Map)['new']['name'], 'Kim'); expect(h.cannot, isNotEmpty);
    expect(await m.amounts(), (1, 1, 1)); expect([h.folders.single.name, h.folders.single.there], ['Films', false]);
    expect((await m.state()).done, isFalse);
    await m.start({'people': {for (final p in h.people) p.id: p.choice}, 'seen': true, 'hearts': true, 'lists': true, 'collections': true, 'limits': true, 'hand': false, 'stars': false, 'folders': {h.folders.single.id: 'films'}});
    await until(() async => !(await m.state()).on, 'its end');
    final e = await m.state(); expect([e.done, e.why, e.collections], [true, '', 1]); expect(e.sum((c) => c.seen), greaterThan(0)); expect(e.sum((c) => c.places), 1);
    final l = await m.left(); expect([l.single.name, l.single.year], ['Late Arrival', 1951]); expect(l.single.whose.first, startsWith('Mia saw it on '));
    await until(() async { await mia.home.sync(); return mia.people.any((p) => p.name == 'Kim') && mia.resume.any((r) => r.item.name == 'The Copper Gate') && mia.saved((await film(mia, 'The Copper Gate'))!.id); }, 'what came, in the app');
    await m.leave(); final after = await m.state(); expect([after.done, after.people], [false, isEmpty], reason: 'the next one begins at the beginning');
  });

  test('a folder goes, and its files stay', () async {
    final f = (await lib.now()).folders.last; await lib.remove(f);
    await until(() async => await film(mia, 'Tide') == null, 'that it is gone'); expect(File('${all.path}/more/Tide (1950).mkv').existsSync(), isTrue);
    await expectLater(lib.remove((await lib.now()).folders.first), throwsA(isA<NoHome>()));
  });

  // The last one: the core has one Home for each program, and this is another.
  test('a new Home without a film yet: the first one comes by itself', () async {
    final films = Directory('${all.path}/new/films')..createSync(recursive: true), s = await ServerSocket.bind('127.0.0.1', 0), to = s.port; await s.close();
    final h = await Process.start(Platform.environment['LECTUSPLAY_HOME'] ?? '${root.path}/apps/home/target/release/lectusplay-home', ['--data', '${all.path}/new/data', '--port', '$to', '--films', films.path], environment: {'HOME_FOUND_PORT': '0', 'HOME_SCREENS': 'off', 'HOME_OUTSIDE': 'http://127.0.0.1:1'});
    addTearDown(() => h.kill(ProcessSignal.sigkill));
    unawaited(h.stderr.drain<void>());
    await h.stdout.transform(utf8.decoder).firstWhere((l) => l.contains('running'));
    final a = await Real.start(Directory('${all.path}/new/app'));
    await a.home.join('127.0.0.1:$to');
    a.home.front(true); addTearDown(() => a.home.front(false));
    await until(() => a.librarySid != null, 'the library as a service');
    await Future<void>.delayed(const Duration(seconds: 3)); // it was read, and there was nothing
    expect(await film(a, 'Tide'), isNull);
    File('${all.path}/more/Tide (1950).mkv').copySync('${films.path}/Tide (1950).mkv');
    await until(() async => await film(a, 'Tide') != null, 'the first film');
  });
}
