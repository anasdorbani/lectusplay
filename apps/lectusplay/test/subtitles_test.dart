import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/subtitles.dart';

String _all(Lines l) => l.all.map((s) => '${s.from}-${s.to}${s.above ? '^' : ''} ${s.text.replaceAll('\n', '/')}').join('; ');
Lines _read(String s, {String language = '', double fps = 0}) => Lines.read('x', utf8.encode(s), language: language, fps: fps);

/// A small zip, files packed when [packed].
Uint8List _zip(Map<String, String> files, {bool packed = true}) {
  final out = BytesBuilder(), list = BytesBuilder();
  List<int> n(int v, int size) => [for (var i = 0; i < size; i++) v >> (8 * i) & 255];
  for (final MapEntry(:key, :value) in files.entries) {
    final raw = utf8.encode(value), b = packed ? ZLibEncoder(raw: true).convert(raw) : raw, at = out.length, how = packed ? 8 : 0, name = utf8.encode(key);
    out.add([...n(0x04034b50, 4), ...n(20, 2), ...n(0, 2), ...n(how, 2), ...n(0, 8), ...n(b.length, 4), ...n(raw.length, 4), ...n(name.length, 2), ...n(0, 2), ...name, ...b]);
    list.add([...n(0x02014b50, 4), ...n(20, 2), ...n(20, 2), ...n(0, 2), ...n(how, 2), ...n(0, 8), ...n(b.length, 4), ...n(raw.length, 4), ...n(name.length, 2), ...n(0, 12), ...n(at, 4), ...name]);
  }
  final at = out.length, l = list.takeBytes();
  out.add([...l, ...n(0x06054b50, 4), ...n(0, 4), ...n(files.length, 2), ...n(files.length, 2), ...n(l.length, 4), ...n(at, 4), ...n(0, 2)]);
  return out.takeBytes();
}

const _srt = '1\n00:00:01,000 --> 00:00:02,500\n<i>The sea</i> keeps\nits own time.\n\n2\n00:00:02,000 --> 00:00:04,000\n{\\an8}A lamp\n\n';

void main() {
  test('every kind of file', () {
    expect(_all(_read(_srt)), '1000-2500 The sea keeps/its own time.; 2000-4000^ A lamp');
    expect(_all(_read(_srt.replaceAll('\n', '\r\n'))), _all(_read(_srt)));
    expect(_all(_read('WEBVTT\n\nNOTE by hand\n\n00:01.000 --> 00:02.500 line:10%\nA &amp; B\n\n01:00:00.000 --> 01:00:01.000\nLate')), '1000-2500^ A & B; 3600000-3601000 Late');
    expect(_all(_read('[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.50,D,,0,0,0,,{\\b1}One, two\\Nthree\nDialogue: 0,0:00:01.00,0:00:02.50,D,,0,0,0,,{\\p1}m 0 0 l 1 1')), '1000-2500 One, two/three');
    expect(_all(_read('{1}{1}25.000\n{25}{50}{y:i}One|two', fps: 25)), '1000-2000 One/two');
    expect(() => _read('no subtitles at all'), throwsFormatException);
  });

  test('two lines at the same time, and nothing in between', () {
    final l = _read(_srt);
    expect([for (final t in [500, 1000, 2200, 3000, 4000]) l.at(t).length], [0, 1, 2, 1, 0]);
  });

  test('older alphabets', () {
    expect(Lines.words([0x63, 0x61, 0x66, 0xe9], 'fr'), 'café');
    expect(Lines.words([0xe3, 0xd1, 0xcd, 0xc8, 0xc7], ''), 'مرحبا');
    expect(Lines.words([0xfe], 'tr'), 'ş');
    expect(Lines.words([0xff, 0xfe, 0x41, 0, 0x42, 0], ''), 'AB');
  });

  test('a zip with a whole season', () {
    final z = _zip({'read me.txt': 'x', 'Log.S01E03.srt': 'three', 'Log.S01E13.srt': 'thirteen'});
    expect(utf8.decode(Online.unzip(z, 1, 3)), 'three');
    expect(utf8.decode(Online.unzip(_zip({'only.srt': 'one'}, packed: false), 0, 0)), 'one');
    expect(() => Online.unzip(z, 1, 4), throwsFormatException);
  });

  group('online', () {
    late HttpServer server;
    final asked = <String>[];
    setUp(() async {
      asked.clear();
      server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
      final here = 'http://127.0.0.1:${server.port}', was = {...Online.at};
      Online.at.updateAll((k, _) => '$here/$k');
      addTearDown(() async { Online.at..clear()..addAll(was); await server.close(force: true); });
      server.listen((q) async {
        final p = q.uri.toString();
        asked.add('${q.headers.value('user-agent')} $p');
        q.response.headers.contentType = ContentType('text', 'plain', charset: 'utf-8');
        q.response.write(switch (p) {
          _ when p.startsWith('/meta/') => jsonEncode({'metas': [{'id': 'tt0000001', 'name': 'Metropolis', 'releaseInfo': '2001'}, {'id': 'tt0017136', 'name': 'Metropolis', 'releaseInfo': '1927'}]}),
          _ when p.startsWith('/subs/') => jsonEncode({'subtitles': [
            {'lang': 'eng', 'url': '$here/f/1', 'subtitleFileName': 'Metropolis.SDH.srt', 'fpsMilli': 24000}, {'lang': 'eng', 'url': '$here/f/2', 'subtitleFileName': 'Metropolis.25.srt', 'fpsMilli': 25000},
            {'lang': 'eng', 'url': '$here/f/3', 'subtitleFileName': 'Metropolis.srt', 'fpsMilli': 24000}, {'lang': 'fre', 'url': '$here/f/4', 'subtitleFileName': 'Metropolis.fr.srt'}]}),
          _ when p.startsWith('/f/') => _srt,
          _ => '{}',
        });
        await q.response.close();
      });
    });

    test('found without a key, the best first, and fetched', () async {
      final o = Online(Demo()), l = await o.find((name: 'Metropolis', year: 1927, season: 0, number: 0), 'en', 24);
      expect([for (final x in l) x.name], ['Metropolis', 'Metropolis.SDH', 'Metropolis.25']);
      expect(asked.last, 'LectusPlay /subs/subtitles/movie/tt0017136.json');
      final lines = await o.fetch(l.first, fps: 24);
      expect((lines.name, lines.all.length), ('English, found online', 2));
    });

    test('nothing found, and no answer', () async {
      expect(await Online(Demo()).find((name: 'A name nobody has', year: 0, season: 0, number: 0), 'en', 0), isEmpty);
      await server.close(force: true);
      expect(Online(Demo()).find((name: 'Another', year: 0, season: 0, number: 0), 'en', 0), throwsA(anything));
    });
  });
}
