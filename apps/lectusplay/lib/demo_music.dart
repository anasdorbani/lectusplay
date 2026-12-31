import 'dart:async';

import 'data.dart';
import 'kept_music.dart';
import 'listen.dart';
import 'music.dart';
import 'sound.dart';

/// Goes on as if it played, by the clock.
class DemoSounder extends StillSounder {
  Timer? _clock;
  @override
  void run(bool on) {
    super.run(on);
    _clock?.cancel();
    _clock = !on ? null : Timer.periodic(const Duration(milliseconds: 250), (_) {
      if (cues.isEmpty) return;
      final long = cues.first.song.length;
      at += const Duration(milliseconds: 250) * pace;
      if (at < long) { onAt?.call(at, long); } else { end(); }
    });
  }
}

/// Music in the app that shows sample titles.
void demoMusic(Library lib) {
  Sounder.make = DemoSounder.new;
  listen(lib);
  music = DemoMusic();
}

/// Music for drawings and tests: made-up names, and old ones that belong to everybody.
class DemoMusic extends Music {
  DemoMusic() : super(null, _nobody);
  @override
  final DemoKept kept = DemoKept();

  /// Whether Home is not there.
  @override
  bool away = false;
  static String _nobody() => 'demo';
  static const by = [By('Ines Calder', 'r1'), By('Marlow Six', 'r2'), By('Erik Satie', 'r3'), By('Little Kite', 'r4'), By('Frédéric Chopin', 'r5'), By('Northline Trio', 'r6')];
  static final all = [
    Album(id: 'a1', name: 'Crossing the Bar', by: [by[0]], year: 2025, cover: 'assets/demo/still-film.jpg'), Album(id: 'a2', name: 'Gymnopédies', by: [by[2]], year: 1888, cover: 'assets/demo/film-9.jpg'),
    Album(id: 'a3', name: 'The Brass Hour', by: [by[1]], year: 2019), Album(id: 'a4', name: 'Night Ferry', by: [by[0]], year: 2022, cover: 'assets/demo/still-show.jpg'),
    Album(id: 'a5', name: 'Slow Rivers', by: [by[5]], year: 2021, loved: true), Album(id: 'a6', name: 'Paper Boats', by: [by[3]], year: 2020, cover: 'assets/demo/show-501.jpg'), Album(id: 'a7', name: 'Nocturnes', by: [by[4]], year: 1833),
  ];
  static const _names = [('Sunset and evening star', 232), ('One clear call', 250), ('No moaning of the bar', 201), ('Too full for sound', 302), ('Twilight and evening bell', 168), ('After that the dark', 277), ('Face to face', 238)];
  static const _lines = ['Sunset and evening star,', 'And one clear call for me!', 'And may there be no moaning of the bar,', 'When I put out to sea,', '', 'But such a tide as moving seems asleep,', 'Too full for sound and foam,', 'When that which drew from out the boundless deep', 'Turns again home.'];
  static List<Song> of(Album a) => [for (final (i, (n, s)) in _names.indexed) Song(id: '${a.id}-$i', name: n, by: a.by, album: a.name, albumId: a.id, cover: a.cover, length: Duration(seconds: s), number: i + 1, words: i == 0, loved: i == 3, plays: const [9, 4, 0, 12, 1, 0, 2][i])];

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
  /// Holds the songs of an album back.
  Completer<void>? wait;
  @override
  Future<List<Song>> songs(String album) async { await wait?.future; return of(all.firstWhere((a) => a.id == album)); }
  @override
  Future<List<Song>> songsBy(String artist) async => [for (final a in await albumsBy(artist)) ...of(a)];
  @override
  Future<List<Song>> loved() async => [for (final a in all) of(a)[3]];
  static const _genres = {'Classical': ['a2', 'a7'], 'Folk': ['a1', 'a4', 'a6'], 'Jazz': ['a3', 'a5']};
  @override
  Future<List<By>> genres() async => [for (final g in _genres.keys) By(g, g)];
  @override
  Future<List<Album>> albumsOf(String genre) async => [for (final a in all) if (_genres[genre]!.contains(a.id)) a];
  @override
  Future<List<Song>> songsOf(String genre) async => [for (final a in await albumsOf(genre)) ...of(a)];

  /// Whether somebody heard something by now.
  bool played = true;
  @override
  Future<List<Song>> heard({int count = 50}) async => played ? mostOf([for (final a in all) ...of(a)], count: count) : const [];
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

/// Songs on this device, for drawings and tests: what is taken waits, until [comes] says how far it is.
class DemoKept extends KeptMusic {
  final _all = <String, KeptSong>{};
  @override
  bool there = true;
  @override
  List<KeptSong> get all => [..._all.values];
  @override
  Future<void> want(List<KeptAbout> l) async {
    for (final a in l) { final h = _all[a.song.id]; _all[a.song.id] = KeptSong(id: 'q${a.song.id}', about: a, song: a.song, state: h?.state ?? DownState.waits, part: h?.part ?? 0, bytes: h?.bytes ?? 0, waits: h?.waits ?? 'wifi'); }
    notifyListeners();
  }
  @override
  Future<void> away(List<KeptSong> l) async { for (final k in l) { _all.remove(k.song.id); } notifyListeners(); }
  @override
  String file(Song s) => _all[s.id]?.here ?? false ? 'file:///songs/${s.id}.flac' : '';
  final told = <String>[];
  @override
  void heard(Song s) => told.add(s.id);

  /// The first [count] are here, and the one after them is on its way.
  void comes(int count) {
    for (final (i, k) in all.indexed) {
      final state = i < count ? DownState.here : i == count ? DownState.coming : DownState.waits;
      _all[k.song.id] = KeptSong(id: k.id, about: k.about, song: k.song, state: state, part: .4, bytes: 31000000, waits: state == DownState.waits ? 'row' : '');
    }
    notifyListeners();
  }
}
