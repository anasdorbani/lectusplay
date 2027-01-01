import 'data.dart';

/// Other sources than TV services for the pictures and the tests: a pretend media server, LectusPlay Home and two links.
mixin DemoSources on Library {
  @override
  MediaDoor door() => DemoDoor();
  @override
  String get homeName => 'Attic';
  final _links = [const Link('Harbour cam', 'https://cam.example.com/live.m3u8', live: true), const Link('Detour', 'https://films.example.com/detour.mp4')];
  @override
  List<Link> get links => services.isEmpty ? const [] : _links;
  @override
  Future<void> keepLink(Link link, {bool on = true}) async { _links.removeWhere((l) => l.url == link.url); if (on) _links.add(link); notifyListeners(); }
}

class DemoDoor implements MediaDoor {
  static const shelf = MediaPlaceOf(address: 'http://192.168.1.20:8096', id: 'a1', name: 'Living room shelf', version: '12.4'), other = MediaPlaceOf(address: 'http://192.168.1.31:8096', id: 'b2', name: 'Study', version: '4.9', emby: true);
  @override
  Stream<MediaPlaceOf> find() async* { yield shelf; yield other; }
  @override
  Future<MediaPlaceOf> look(String address) async => address.contains('192.168.1.31') ? other : address.contains('nowhere') ? throw 'No answer from nowhere. Check the address, and that the server is on.' : shelf;
  @override
  Future<List<MediaPersonOf>> people(MediaPlaceOf place) async => const [MediaPersonOf('Ada'), MediaPersonOf('Bo'), MediaPersonOf('Guest', password: false)];
  @override
  Future<MediaPassOf> signIn(MediaPlaceOf place, String name, String password) async => password == 'wrong' ? throw 'The username or password is not right.' : MediaPassOf(name, 'u-$name', 'key');
  @override
  Future<bool> quickThere(MediaPlaceOf place) async => !place.emby;
  @override
  Future<String> quickStart(MediaPlaceOf place) async => '482913';
  @override
  Future<MediaPassOf?> quickWait(MediaPlaceOf place) => Future.delayed(const Duration(seconds: 6), () => const MediaPassOf('Ada', 'u-Ada', 'key'));
  @override
  Future<String> plexStart() async => 'ABCD';
  @override
  Future<List<MediaPersonOf>?> plexWait() => Future.delayed(const Duration(seconds: 6), () => const [MediaPersonOf('Ada', password: false), MediaPersonOf('Bo'), MediaPersonOf('Kids', password: false)]);
  @override
  Future<List<PlexServerOf>> plexServers({int? person, String pin = ''}) async => pin == '0000' ? throw 'That PIN is not right.' : const [
    PlexServerOf(MediaPlaceOf(address: 'https://shelf.example:32400', id: 'p1', name: 'Shelf', version: '1.42', plex: true), MediaPassOf('Ada', '7', 'key'), ways: ['https://shelf.example:32400']),
    PlexServerOf(MediaPlaceOf(address: '', id: 'p2', name: 'Cabin', plex: true), MediaPassOf('Ada', '7', 'key')),
  ];
  @override
  void stop() {}
}
