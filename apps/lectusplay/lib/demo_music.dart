import 'music.dart';

/// Music for drawings and tests: made-up names, and old ones that belong to everybody.
class DemoMusic extends Music {
  DemoMusic() : super(null, _nobody);
  static String _nobody() => 'demo';
  static const by = [By('Ines Calder', 'r1'), By('Marlow Six', 'r2'), By('Erik Satie', 'r3'), By('Little Kite', 'r4'), By('Frédéric Chopin', 'r5'), By('Northline Trio', 'r6')];
  static final all = [
    Album(id: 'a1', name: 'Crossing the Bar', by: [by[0]], year: 2025, cover: 'assets/demo/still-film.jpg'), Album(id: 'a2', name: 'Gymnopédies', by: [by[2]], year: 1888, cover: 'assets/demo/film-9.jpg'),
    Album(id: 'a3', name: 'The Brass Hour', by: [by[1]], year: 2019), Album(id: 'a4', name: 'Night Ferry', by: [by[0]], year: 2022, cover: 'assets/demo/still-show.jpg'),
    Album(id: 'a5', name: 'Slow Rivers', by: [by[5]], year: 2021, loved: true), Album(id: 'a6', name: 'Paper Boats', by: [by[3]], year: 2020, cover: 'assets/demo/show-501.jpg'), Album(id: 'a7', name: 'Nocturnes', by: [by[4]], year: 1833),
  ];
  static const _names = [('Sunset and evening star', 232), ('One clear call', 250), ('No moaning of the bar', 201), ('Too full for sound', 302), ('Twilight and evening bell', 168), ('After that the dark', 277), ('Face to face', 238)];
  static const _lines = ['Sunset and evening star,', 'And one clear call for me!', 'And may there be no moaning of the bar,', 'When I put out to sea,', '', 'But such a tide as moving seems asleep,', 'Too full for sound and foam,', 'When that which drew from out the boundless deep', 'Turns again home.'];
  static List<Song> of(Album a) => [for (final (i, (n, s)) in _names.indexed) Song(id: '${a.id}-$i', name: n, by: a.by, album: a.name, albumId: a.id, cover: a.cover, length: Duration(seconds: s), number: i + 1, words: i == 0, loved: i == 3)];

  final own = <SongList>[
    SongList(id: 'l1', name: 'Sunday morning', songs: [for (final i in [3, 1, 5, 0, 2]) ...of(all[i]).take(3)]), SongList(id: 'l2', name: 'Cooking', songs: [for (final i in [2, 5]) ...of(all[i])]), const SongList(id: 'l3', name: 'Falling asleep'),
  ];
  @override
  Future<List<Album>> newest({int count = 20}) async => [...all.reversed];
  @override
  Future<List<Album>> albums() async => [...all]..sort((a, b) => a.name.compareTo(b.name));
  @override
  Future<List<Album>> these(List<String> ids) async => [for (final a in all) if (ids.contains(a.id)) a];
  @override
  Future<List<Album>> albumsBy(String artist) async => [for (final a in all) if (a.by.first.id == artist) a];
  @override
  Future<List<Song>> songs(String album) async => of(all.firstWhere((a) => a.id == album));
  @override
  Future<List<Song>> songsBy(String artist) async => [for (final a in await albumsBy(artist)) ...of(a)];
  @override
  Future<List<Song>> loved() async => [for (final a in all) of(a)[3]];
  @override
  Future<List<Artist>> artists() async => [for (final b in by) Artist(id: b.id, name: b.name, picture: all.firstWhere((a) => a.by.first == b).cover)];
  @override
  Future<Artist> about(Artist a) async => (await artists()).firstWhere((x) => x.id == a.id);
  @override
  Future<Album?> albumOf(String id) async => all.where((a) => a.id == id).firstOrNull;
  @override
  Future<List<Song>> mix(String id) async => of(all[3]);
  @override
  Future<List<SungLine>> words(Song s) async => [for (final (i, l) in _lines.indexed) SungLine(l, Duration(seconds: 6 + i * 6))];
  @override
  Future<List<SongList>> lists() async => [...own];
  @override
  Future<List<Song>> inList(String id) async => own.firstWhere((l) => l.id == id).songs;
  void _set(String id, List<Song> Function(List<Song> old) songs, [String? name]) { final i = own.indexWhere((l) => l.id == id), l = own[i]; own[i] = SongList(id: id, name: name ?? l.name, songs: songs(l.songs)); }
  @override
  Future<String> makeList(String name, [List<Song> l = const []]) async { own.add(SongList(id: 'n${own.length}', name: name, songs: l)); return own.last.id; }
  @override
  Future<void> nameList(String id, String name) async => _set(id, (l) => l, name);
  @override
  Future<void> dropList(String id) async => own.removeWhere((l) => l.id == id);
  @override
  Future<void> addTo(String list, List<Song> l) async => _set(list, (old) => [...old, for (final s in l) if (!old.any((o) => o.id == s.id)) s]);
  @override
  Future<void> takeFrom(String list, Song s) async => _set(list, (old) => [for (final o in old) if (o.id != s.id) o]);
  final hearts = <String, bool>{};
  @override
  Future<void> love(String id, bool on) async => hearts[id] = on;
  @override
  Future<void> plays(Song s, Duration at, {required bool on, required bool over}) async {}
  @override
  Future<List<Ticket>> tickets(List<Song> l) async => [for (final s in l) Ticket('demo:${s.id}')];
}
