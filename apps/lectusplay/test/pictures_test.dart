import 'dart:convert';
import 'dart:io';

import 'package:flutter/painting.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/home_sync.dart';
import 'package:lectusplay/pictures.dart';

// Posters stay on the disk, and an address of Home never goes to another device.
void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  HttpOverrides.global = null;
  test('a poster is there without a network', () async {
    final dir = Directory.systemTemp.createTempSync('lectusplay-pictures'), s = await HttpServer.bind('127.0.0.1', 0);
    addTearDown(() { KeptPicture.folder = null; dir.deleteSync(recursive: true); });
    var asked = 0;
    s.listen((q) { asked++; q.response.statusCode = q.uri.path.endsWith('no') ? 404 : 200; if (!q.uri.path.endsWith('no')) q.response.write('picture ${q.uri.path}'); q.response.close(); });
    await KeptPicture.begin(dir);
    final at = 'http://127.0.0.1:${s.port}', one = KeptPicture('$at/media/Items/a/Images/Primary?tag=1');
    expect(utf8.decode(await one.bytes()), 'picture /media/Items/a/Images/Primary');
    await expectLater(KeptPicture('$at/media/Items/no').bytes(), throwsA(isA<NetworkImageLoadException>().having((e) => e.statusCode, 'code', 404)));
    final other = KeptPicture('$at/b.jpg');
    await other.bytes();
    await Future<void>.delayed(const Duration(milliseconds: 100));
    expect(asked, 3);
    // The same picture of Home by another address, and after the network went.
    await s.close(force: true);
    expect(utf8.decode(await const KeptPicture('http://10.0.0.7:1/media/Items/a/Images/Primary?tag=1').bytes()), startsWith('picture'));
    // One that is old is asked for again, and is still better than none.
    final files = KeptPicture.folder!.listSync().cast<File>();
    expect(files.length, 2);
    for (final f in files) { f.setLastModifiedSync(DateTime.now().subtract(const Duration(days: 40))); }
    expect(utf8.decode(await other.bytes()), 'picture /b.jpg');
    await expectLater(const KeptPicture('http://127.0.0.1:1/c.jpg').bytes(), throwsA(anything));
    files.last.setLastModifiedSync(DateTime.now());
    await KeptPicture.tidy(KeptPicture.folder!, files.last.lengthSync());
    expect(KeptPicture.folder!.listSync().single.path, files.last.path);
  });

  test('for the others a picture of Home has no address', () {
    expect(HomeSync.pictureOut('http://10.0.2.2:28333/media/Items/a/Images/Primary?tag=b'), 'home:/Items/a/Images/Primary?tag=b');
    expect([HomeSync.pictureOut('https://img.example/a.jpg'), HomeSync.pictureOut(null)], ['https://img.example/a.jpg', '']);
  });
}
