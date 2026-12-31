@TestOn('linux')
@Timeout(Duration(seconds: 120))
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/services.dart' show Uint8List;
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/library_admin.dart';
import 'package:lectusplay/limits.dart';
import 'package:lectusplay/real.dart';
import 'package:lectusplay/shelf.dart';

import 'clean_up.dart';
import 'home_library.dart' show core;

// What photos and books ask, with the real core and the real LectusPlay Home, and small files made here. Needs ffmpeg.
// Build both first: apps/r.sh lectusplay/rust cargo build --release, and apps/r.sh home cargo build --release

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  HttpOverrides.global = null;
  late final Directory root, all;
  late final Process home;
  late final Real ada;
  late final AtHome at, leo;
  late final String child;

  Future<void> until(FutureOr<bool> Function() ok, String what) async {
    final end = DateTime.now().add(const Duration(seconds: 60));
    while (!await ok()) { if (DateTime.now().isAfter(end)) fail('waited too long: $what'); await Future<void>.delayed(const Duration(milliseconds: 200)); }
  }

  setUpAll(() async {
    root = await core();
    all = Directory.systemTemp.createTempSync('lectusplay-shelf');
    final made = await Process.run('python3', ['-c', 'import sys, pathlib; sys.path.insert(0, sys.argv[1]); from shelf_files import folder; folder(pathlib.Path(sys.argv[2]))', '${root.path}/tests', '${all.path}/files']);
    expect(made.exitCode, 0, reason: '${made.stderr}');
    final s = await ServerSocket.bind('127.0.0.1', 0), port = s.port; await s.close();
    // Never the usual port, never a look around for TVs, and nobody outside is asked.
    home = await Process.start('${root.path}/apps/home/target/release/lectusplay-home', ['--data', '${all.path}/data', '--port', '$port'], environment: {'HOME_FOUND_PORT': '0', 'HOME_SCREENS': 'off', 'HOME_OUTSIDE': 'http://127.0.0.1:9'});
    unawaited(home.stderr.drain<void>());
    await home.stdout.transform(utf8.decoder).firstWhere((l) => l.contains('running'));
    ada = await Real.start(Directory('${all.path}/ada'));
    ada.savePerson(ada.me.but(name: 'Ada'));
    child = ada.savePerson(const Person(name: 'Leo', kids: true))!.id;
    await ada.home.join('127.0.0.1:$port'); await ada.home.sync();
    at = AtHome(ada.home, ada.me.id); leo = AtHome(ada.home, child);
    for (final (name, dir, kind) in const [('Photos', 'photos', 'photos'), ('Books', 'books', 'books'), ('Listening', 'heard', 'audiobooks')]) { await ada.home.request('POST', '/v1/library/folders', {'name': name, 'path': '${all.path}/files/$dir', 'kind': kind}); }
    await until(() async => (await at.photos()).$2 == 3 && (await at.books()).$2 == 5, 'photos and books');
    await until(() async => (await at.photos()).$1.every((p) => p.tag.isNotEmpty && p.wide > 0), 'their pictures');
  });
  tearDownAll(() { home.kill(ProcessSignal.sigkill); cleanUp(all); });

  /// With nothing but the address, as a picture or a player asks.
  Future<(int, String, Uint8List)> bytes(String url) async {
    final c = HttpClient();
    try { final r = await (await c.getUrl(Uri.parse(url))).close(); return (r.statusCode, '${r.headers.contentType}', Uint8List.fromList(await r.expand((b) => b).toList())); } finally { c.close(force: true); }
  }
  Future<(int, int)> size(String url) async { final (code, _, b) = await bytes(url); expect(code, 200, reason: url); final i = (await (await ui.instantiateImageCodec(b)).getNextFrame()).image; return (i.width, i.height); }
  Future<Book> named(String n) async => (await at.books()).$1.firstWhere((b) => b.name == n && !b.heard);

  test('photos: a day, an album, a large picture, the file itself', () async {
    expect(await at.kinds(), {'photos', 'books', 'audiobooks'});
    final (l, _) = await at.photos(); final by = {for (final p in l) p.name: p};
    expect(by.keys, hasLength(3), reason: '${by.keys}');
    final boat = l.firstWhere((p) => p.wide == 2400), tower = l.firstWhere((p) => p.high == 500), waves = l.firstWhere((p) => p.video);
    expect((boat.camera, tower.shape, waves.length.inSeconds), ('Box 1', .6, 2));
    expect([for (final p in l) p.taken?.day], [4, 3, null]);
    final (w, h) = await size(boat.picture(360)); expect(h, lessThanOrEqualTo(480)); expect(w / h, closeTo(4 / 3, .02));
    expect((await size(boat.large)).$1, greaterThan(1500)); await size(waves.picture(360));
    final a = (await at.albums()).single; expect((a.name, a.count), ('Summer', 3)); await size(a.cover);
    expect((await at.photos(album: a.id)).$2, 3); expect((await at.photos(from: 1, count: 1)).$1.single.id, l[1].id);
    final years = await at.years(); expect((await at.photos(year: years.first)).$2, greaterThan(0));
    await at.love(boat.id, true); expect((await at.photos(loved: true)).$1.single.id, boat.id); expect((await leo.photos(loved: true)).$2, 0);
    for (final p in [boat, waves]) {
      final (url, name) = await at.file(p.id);
      final (code, _, b) = await bytes(url);
      expect(code, 200); expect(b, File('${all.path}/files/photos/Summer/$name').readAsBytesSync());
    }
  });

  test('a book of text: its parts, chapters, a picture in it, and the place of each person', () async {
    final b = await named('Paper Boats'); expect(b.by, ['Ann Ode']);
    final o = await at.open(b.id); expect((o.text, o.parts.length, o.place), (true, 2, null));
    expect([for (final c in o.chapters) (c.name, c.part, c.at)], [('One', 0, 'one'), ('Two', 1, '')]);
    for (final (n, count) in o.parts.indexed) { expect((await at.part(b.id, n)).fold(0, (a, p) => a + p.letters), count); }
    final l = await at.part(b.id, 0); expect(l.first.ids, contains('one')); expect(l[1].runs.map((r) => (r.text, r.look)), contains(('paper', Run.slanted)));
    final img = l.firstWhere((p) => p.kind == 'img'); expect((img.wide, img.high), (200, 300)); expect(await size(o.picture(img.src, 200)), (200, 300));
    await at.keep(b.id, const ReadAt(1, 3, 990)); await leo.keep(b.id, const ReadAt(0, 40, 20));
    final mine = (await at.open(b.id)).place!, his = (await leo.open(b.id)).place!;
    expect((mine.part, mine.at, mine.share, his.part, his.at), (1, 3, 990, 0, 40));
    expect((await at.begun()).map((x) => (x.name, x.part)), [('Paper Boats', .99)]);
    await at.keep(b.id, const ReadAt(1, 10, 1000)); expect(await at.begun(), isEmpty); expect((await at.theBook(b.id)).done, isTrue); expect((await leo.theBook(b.id)).done, isFalse);
    await at.forget(b.id); expect((await at.open(b.id)).place, isNull);
  });

  test('a comic and a PDF: pages as pictures', () async {
    for (final (name, kind) in const [('The Fox', 'cbz'), ('Harbour Plans', 'pdf')]) {
      final b = await named(name), o = await at.open(b.id); expect((o.kind, o.pages, o.text, o.back), (kind, 3, false, false));
      for (var n = 0; n < 3; n++) { final (w, h) = await size(o.page(n, 800)); expect(w / h, closeTo(2 / 3, .01)); }
      expect((await bytes(o.page(3, 800))).$1, 404); expect((await bytes(o.page(0, 800).replaceFirst('pass=', 'pass=x'))).$1, isNot(200));
    }
  });

  test('books by somebody, words, and both kinds beside each other', () async {
    expect({for (final b in await at.booksBy('Ann Ode')) b.name}, containsAll(['Paper Boats', 'The Long Road']));
    expect((await at.books(words: 'paper')).$1.map((b) => b.name), ['Paper Boats']);
    final lamp = (await at.books()).$1.singleWhere((b) => b.heard), whole = await at.theBook(lamp.id); expect((whole.length.inSeconds, whole.files.length), (90, 2));
  });

  test('a child has only its folders, by every way', () async {
    final photo = (await at.photos()).$1.first, book = await named('The Fox'), open = await at.open(book.id);
    final folders = {for (final f in (await ada.home.request('GET', '/v1/library') as Map)['folders'] as List) (f as Map)['name']: '${f['id']}'};
    await until(() async { await ada.home.sync(); return ada.librarySid != null; }, 'the library as a service');
    final sid = ada.librarySid!;
    ada.setLimit(child, Limit.none.withRule(sid, 1, false, [folders['Photos']!, folders['Books']!])); await ada.home.sync();
    await until(() async => !(await leo.kinds()).contains('photos'), 'the limit');
    expect(await leo.kinds(), {'audiobooks'});
    expect(((await leo.photos()).$2, (await leo.albums()).length, (await leo.books()).$1.map((b) => b.heard).join(), (await leo.begun()).length), (0, 0, 'true', 0));
    for (final f in [() => leo.about(photo.id), () => leo.file(photo.id), () => leo.open(book.id), () => leo.part(book.id, 0), () => leo.file(book.id), () => leo.keep(book.id, const ReadAt(0, 0, 1))]) { await expectLater(f(), throwsA(anything)); }
    // What an admin opened stays open for the admin.
    expect((await bytes(open.page(0, 200))).$1, 200);
    expect(await at.kinds(), {'photos', 'books', 'audiobooks'});
  });
}
