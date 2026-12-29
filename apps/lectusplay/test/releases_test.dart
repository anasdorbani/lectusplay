import 'dart:convert';
import 'dart:io';

import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/releases.dart';

import 'clean_up.dart';

void main() {
  test('compares versions as numbers', () {
    expect(Releases.newer('1.10', '1.9'), isTrue);
    expect(Releases.newer('1.9', '1.9.0'), isFalse);
    expect(Releases.newer('1.9', '2.0'), isFalse);
  });
  test('finds its own file, reads the news, refuses a changed file', () async {
    final apk = List.generate(200000, (i) => i % 251);
    final s = await HttpServer.bind('127.0.0.1', 0);
    addTearDown(() => s.close(force: true));
    final here = 'http://127.0.0.1:${s.port}';
    Map<String, Object> file(String n, {String? sum}) => {'name': n, 'size': apk.length, 'digest': 'sha256:${sum ?? sha256.convert(apk)}', 'browser_download_url': '$here/$n'};
    s.listen((q) {
      if (q.uri.path == '/list') {
        q.response.write(jsonEncode([
          {'tag_name': 'v2.7', 'body': '- for TVs', 'assets': [file('LectusPlay-TV.apk'), file('lectusplay-2.7.apk')]},
          {'tag_name': 'v1.3', 'prerelease': true, 'assets': [file('LectusPlay-Android.apk')]},
          {'tag_name': 'beta-9.0', 'assets': [file('LectusPlay-Android.apk')]},
          {'tag_name': 'v1.2', 'body': '**Tablets.** Now with more.\n\n- Films start [faster](x)\n## Install\n- no news', 'assets': [file('LectusPlay-TV.apk'), file('LectusPlay-Android.apk'), file('LectusPlay-Windows.exe', sum: '00'), file('LectusPlay-Linux.AppImage'), {...file('LectusPlay-Mac.dmg'), 'digest': null}]},
          {'tag_name': 'v1.1', 'assets': [file('LectusPlay-Android.apk')]},
        ]));
      } else { q.response.add(apk); }
      q.response.close();
    });
    final json = jsonDecode(jsonEncode(await (await (await HttpClient().getUrl(Uri.parse('$here/list'))).close()).transform(utf8.decoder).join())) as String;
    final r = Releases(mine: '1.0', system: 'android'), f = r.read(json)!;
    expect(f.version, '1.2');
    expect(f.news, ['Tablets', 'Films start faster']);
    expect(Releases(mine: '1.2', system: 'android').read(json), isNull);
    expect(Releases(mine: '1.0', system: 'macos').read(json), isNull); // no checksum, no update
    final dir = await Directory.systemTemp.createTemp('lectusplay');
    addTearDown(() => cleanUp(dir));
    var last = 0.0;
    final got = await r.fetch(f, (p) => last = p, dir);
    expect(await got.length(), apk.length);
    expect(last, 1);
    final w = Releases(mine: '1.0', system: 'windows'), bad = w.read(json)!;
    await expectLater(w.fetch(bad, (_) {}, dir), throwsA(isA<HttpException>()));
    expect(File('${dir.path}/LectusPlay-Windows.exe').existsSync(), isFalse);
    // Linux: the AppImage is replaced where it is; a copy from a package has nothing to look for.
    final old = File('${dir.path}/mine/tv.AppImage')..createSync(recursive: true)..writeAsStringSync('old');
    final l = Releases(mine: '1.1.0', system: 'linux', image: old.path);
    await l.install(await l.fetch(l.read(json)!, (_) {}, dir));
    expect(await old.readAsBytes(), apk);
    expect(old.statSync().modeString(), 'rwxr-xr-x');
    expect(old.parent.listSync(), hasLength(1));
    expect(await Releases(mine: '1.0', system: 'linux', image: '').look(), isNull);
  });
}
