// What the web app works out itself, with the examples of the core (apps/core/src/address.rs, folder.rs).
import 'package:lectusplay/web/typed.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('typed addresses', () {
    var l = typedLogin('tv.example.com:8080/get.php?username=ann&password=b%26c&type=m3u_plus', '', '');
    expect((l.addresses.first, l.user, l.password), ('http://tv.example.com:8080', 'ann', 'b&c'));
    l = typedLogin(' a.example.com:8080, HTTP://B.example.com/ ;c.example.com\na.example.com:8080/\nhttp://d.example.com/get.php?username=eve&password=x;y&type=m3u\nhttp://e.example.comhttps://f.example.com:443/player_api.php\n\n!!', 'ann', 'b');
    expect(l.addresses.join(' '), 'http://a.example.com:8080 HTTP://B.example.com http://c.example.com http://d.example.com http://e.example.com https://f.example.com:443');
    expect((l.user, l.password), ('ann', 'b'));
    expect(typedLogin(l.addresses.join('\n'), 'ann', 'b').addresses, l.addresses);
    l = typedLogin('http://a.example.com/get.php?username=eve&password=x;y,z&type=m3u', '', '');
    expect((l.addresses.join(' '), l.user, l.password), ('http://a.example.com', 'eve', 'x;y,z'));
  });
  test('channel or film', () {
    for (final u in ['rtsp://x/y', 'http://x/live.m3u8?t=1', 'http://x/live/7.ts']) { expect(isChannelAt(u), true, reason: u); }
    for (final u in ['http://x/a.mkv?b=1', 'http://x/a.mpd']) { expect(isChannelAt(u), false, reason: u); }
  });
  test('names of services and links', () {
    expect(sidOf('abc'), 'ba7816bf8f01cfea');
    expect(linkId('hello'), '5e918d2'); // as "hello".hashCode() in Java
    expect('${sorted({'b': 1, 'a': [{'d': 1, 'c': 2}]})}', '{a: [{c: 2, d: 1}], b: 1}');
  });
}
