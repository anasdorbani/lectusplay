import 'data.dart';
import 'home_sync.dart';
import 'kept_music.dart';
import 'sound.dart';

/// Music as LectusPlay Home has it: what lib/screens/music_*.dart shows and lib/sound.dart plays (docs/library.md, "Music").

typedef MediaMap = Map<String, dynamic>;
String _s(Object? v) => v is String ? v : '';
int? _n(Object? v) => v is num ? v.toInt() : null;
double? _d(Object? v) => v is num && v.isFinite ? v.toDouble() : null;
Duration _ticks(Object? v) => Duration(microseconds: (_n(v) ?? 0) ~/ 10);
List<MediaMap> _maps(Object? v) => v is List ? [for (final x in v) if (x is Map) x.cast<String, dynamic>()] : const [];
bool _loved(MediaMap m) => (m['UserData'] as Map?)?['IsFavorite'] == true;

/// The picture of an item as Home keeps it, without where Home is just now; '' when it has none.
String _cover(MediaMap m, String home) {
  final own = _s((m['ImageTags'] as Map?)?['Primary']), album = _s(m['AlbumPrimaryImageTag']);
  final (id, tag) = own.isNotEmpty ? (_s(m['Id']), own) : (_s(m['AlbumId']), album);
  return tag.isEmpty || id.isEmpty ? '' : '$home/media/Items/$id/Images/Primary?tag=$tag&maxHeight=720&quality=90';
}

/// An artist's name and number.
class By {
  const By(this.name, this.id);
  final String name, id;
}

class Song {
  const Song({required this.id, required this.name, this.file = '', this.by = const [], this.album = '', this.albumId = '', this.cover = '', this.length = Duration.zero, this.number, this.disc, this.words = false, this.loved = false, this.gain, this.albumGain, this.plays = 0});
  final String id, name, album, albumId, cover;
  final List<By> by;
  final Duration length;
  final int? number, disc;

  /// Which file of it, for an audiobook in several ones: an id of `LectusParts`.
  final String file;

  /// Whether Home has its words.
  final bool words, loved;

  /// How many dB bring it to the same loudness as all others, alone and within its album; null while nobody knows.
  final double? gain, albumGain;

  /// How often this person heard it.
  final int plays;
  String get artist => by.map((b) => b.name).join(', ');
}

class Album {
  const Album({required this.id, required this.name, this.by = const [], this.cover = '', this.year, this.loved = false});
  final String id, name, cover;
  final List<By> by;
  final int? year;
  final bool loved;
  String get artist => by.map((b) => b.name).join(', ');
}

class Artist {
  const Artist({required this.id, required this.name, this.picture = '', this.about = '', this.loved = false});
  final String id, name, picture, about;
  final bool loved;
}

/// Songs in an order somebody chose. It belongs to one person.
class SongList {
  const SongList({required this.id, required this.name, this.songs = const []});
  final String id, name;
  final List<Song> songs;
}

/// One line of a song; [at] is null when nobody wrote down when it is sung.
class SungLine {
  const SungLine(this.text, [this.at]);
  final String text;
  final Duration? at;
}

/// Something to play: an address that is good for some hours and needs no token.
class Ticket {
  const Ticket(this.url, {this.picture = ''});
  final String url, picture;
}

class Music {
  Music(this._home, this.who, {this._kept});
  final Homes? _home;
  Homes get home => _home ?? (throw StateError('There is no LectusPlay Home.'));

  /// What is on this device. While Home does not answer, the pages show only that.
  KeptMusic get kept => _kept?.call() ?? KeptMusic.none;
  final KeptMusic Function()? _kept;
  bool get away => kept.all.isNotEmpty && (_home?.away ?? true);
  Future<T> _or<T>(Future<T> Function() ask, T Function() here) async {
    if (away) return here();
    try { return await ask(); } on NoHome catch (e) { if (kept.all.isEmpty || !away && e.code != 'away') rethrow; return here(); }
  }

  /// The number of the person who listens.
  final String Function() who;

  /// Lists end here.
  static const most = 500;

  Future<MediaMap> _ask(String path, [Map<String, String> q = const {}]) async {
    final a = await home.request('GET', Uri(path: '/media$path', queryParameters: {...q, 'userId': who()}).toString());
    return a is Map ? a.cast<String, dynamic>() : const {};
  }

  Future<List<T>> _items<T>(Map<String, String> q, T Function(MediaMap, String) make) async {
    final at = await home.base();
    return [for (final m in _maps((await _ask('/Items', {'recursive': 'true', 'limit': '$most', ...q}))['Items'])) make(m, at)];
  }

  static List<By> _by(Object? v) => [for (final a in _maps(v)) if (_s(a['Name']).isNotEmpty) By(_s(a['Name']), _s(a['Id']))];
  static Song song(MediaMap m, String at) => Song(
    id: _s(m['Id']), name: _s(m['Name']), by: _by(m['ArtistItems']), album: _s(m['Album']), albumId: _s(m['AlbumId']), cover: _cover(m, at), length: _ticks(m['RunTimeTicks']), number: _n(m['IndexNumber']),
    disc: _n(m['ParentIndexNumber']), words: m['HasLyrics'] == true, loved: _loved(m), gain: _d(m['NormalizationGain']), albumGain: _d(m['AlbumNormalizationGain']), plays: _n((m['UserData'] as Map?)?['PlayCount']) ?? 0);
  static Album album(MediaMap m, String at) => Album(id: _s(m['Id']), name: _s(m['Name']), by: _by(m['AlbumArtists']), cover: _cover(m, at), year: _n(m['ProductionYear']), loved: _loved(m));
  static Artist artist(MediaMap m, String at) => Artist(id: _s(m['Id']), name: _s(m['Name']), picture: _cover(m, at), about: _s(m['Overview']), loved: _loved(m));

  Future<List<Album>> newest({int count = 20}) => _or(() => _items({'includeItemTypes': 'MusicAlbum', 'sortBy': 'DateCreated', 'sortOrder': 'Descending', 'limit': '$count'}, album), kept.albums);
  Future<List<Album>> albums() => _or(() => _items({'includeItemTypes': 'MusicAlbum', 'sortBy': 'SortName'}, album), kept.albums);
  Future<List<Album>> these(List<String> ids) async => ids.isEmpty ? const [] : _or(() => _items({'ids': ids.join(','), 'includeItemTypes': 'MusicAlbum'}, album), () => [for (final a in kept.albums()) if (ids.contains(a.id)) a]);

  /// Which of these songs this person may still hear.
  Future<Set<String>> known(List<String> ids) async => {for (var i = 0; i < ids.length; i += 100) ...await _items({'ids': ids.skip(i).take(100).join(','), 'includeItemTypes': 'Audio'}, (m, _) => _s(m['Id']))};
  Future<List<Album>> albumsBy(String artist) => _or(() => _items({'includeItemTypes': 'MusicAlbum', 'albumArtistIds': artist, 'sortBy': 'ProductionYear,SortName', 'sortOrder': 'Descending'}, album),
    () => [for (final a in kept.albums()) if (a.by.any((b) => b.id == artist)) a]);
  Future<List<Song>> songs(String album) => _or(() => _items({'parentId': album, 'includeItemTypes': 'Audio', 'sortBy': 'ParentIndexNumber,IndexNumber,SortName'}, song), () => kept.songs(album));
  Future<List<Song>> songsBy(String artist) => _or(() => _items({'artistIds': artist, 'includeItemTypes': 'Audio', 'sortBy': 'Album,ParentIndexNumber,IndexNumber'}, song), () => kept.songsBy(artist));
  Future<List<Song>> loved() => _or(() => _items({'includeItemTypes': 'Audio', 'filters': 'IsFavorite', 'sortBy': 'SortName'}, song), () => kept.inList(KeptMusic.hearts));

  Future<List<Album>> albumsOf(String genre) => _items({'includeItemTypes': 'MusicAlbum', 'genreIds': genre, 'sortBy': 'SortName'}, album);
  Future<List<Song>> songsOf(String genre) => _items({'includeItemTypes': 'Audio', 'genreIds': genre, 'sortBy': 'SortName'}, song);

  /// What this person heard most, the most heard first.
  Future<List<Song>> heard({int count = 50}) => _or(() => _items({'includeItemTypes': 'Audio', 'filters': 'IsPlayed', 'sortBy': 'PlayCount,DatePlayed', 'sortOrder': 'Descending', 'limit': '$count'}, song), () => const []);
  Future<List<By>> genres() => _or(() async => _by((await _ask('/MusicGenres', {'limit': '$most'}))['Items']), () => const []);

  Future<List<Artist>> artists() => _or(_artists, kept.artists);
  Future<List<Artist>> _artists() async {
    final at = await home.base();
    return [for (final m in _maps((await _ask('/Artists/AlbumArtists', {'limit': '$most', 'sortBy': 'SortName'}))['Items'])) artist(m, at)];
  }

  /// Songs that go with an album, an artist or a song.
  Future<List<Song>> mix(String id) async {
    final at = await home.base();
    return [for (final m in _maps((await _ask('/Items/$id/InstantMix', {'limit': '100'}))['Items'])) song(m, at)];
  }

  // ---- playlists and hearts

  /// Those of the person that hold songs, or nothing yet. A list of films is not for here.
  Future<List<SongList>> lists() => _or(_lists, () => [for (final MapEntry(:key, :value) in kept.lists.entries) SongList(id: key, name: value, songs: kept.inList(key))]);
  Future<List<SongList>> _lists() async {
    final l = _maps((await _ask('/Items', {'recursive': 'true', 'includeItemTypes': 'Playlist'}))['Items']);
    final all = await Future.wait([for (final m in l) _inside(_s(m['Id']))]);
    return [for (final (i, m) in l.indexed) if (all[i].isEmpty || all[i].any(_sung)) SongList(id: _s(m['Id']), name: _s(m['Name']), songs: await _songs(all[i]))];
  }

  static bool _sung(MediaMap m) => m['Type'] == 'Audio';
  Future<List<MediaMap>> _inside(String list) async => _maps((await _ask('/Playlists/$list/Items'))['Items']);
  Future<List<Song>> _songs(List<MediaMap> l) async { final at = await home.base(); return [for (final m in l) if (_sung(m)) song(m, at)]; }
  Future<List<Song>> inList(String id) => _or(() async => _songs(await _inside(id)), () => kept.inList(id));

  String _way(String path, [Map<String, String> q = const {}]) => Uri(path: '/media$path', queryParameters: {...q, 'userId': who()}).toString();

  /// Gives the number of the new one.
  Future<String> makeList(String name, [List<Song> l = const []]) async => _s(((await home.request('POST', _way('/Playlists'), {'Name': name, 'Ids': [for (final s in l) s.id]})) as Map?)?['Id']);
  Future<void> nameList(String id, String name) => home.request('POST', _way('/Playlists/$id'), {'Name': name});
  Future<void> dropList(String id) => home.request('DELETE', _way('/Items/$id'));

  /// Each song is in a list once; many go in several steps, as an address has an end.
  Future<void> addTo(String list, List<Song> l) async {
    for (var i = 0; i < l.length; i += 50) { await home.request('POST', _way('/Playlists/$list/Items', {'ids': l.skip(i).take(50).map((s) => s.id).join(',')})); }
  }
  Future<void> takeFrom(String list, Song s) async {
    final e = [for (final m in await _inside(list)) if (_s(m['Id']) == s.id) _s(m['PlaylistItemId'])];
    if (e.isNotEmpty) await home.request('DELETE', _way('/Playlists/$list/Items', {'entryIds': e.join(',')}));
  }
  Future<void> put(String list, Song s, int place) async {
    final e = [for (final m in await _inside(list)) if (_s(m['Id']) == s.id) _s(m['PlaylistItemId'])];
    if (e.isNotEmpty) await home.request('POST', _way('/Playlists/$list/Items/${e.first}/Move/$place'));
  }

  /// A song, an album or an artist.
  Future<void> love(String id, bool on) => home.request(on ? 'POST' : 'DELETE', _way('/UserFavoriteItems/$id'));

  /// Tells Home what plays, for those who look after it. Home counts by it what somebody heard.
  Future<void> plays(Song s, Duration at, {required bool on, required bool over}) => home.request('POST', _way('/Sessions/Playing/${over ? 'Stopped' : 'Progress'}'), {
    'ItemId': s.id, if (s.file.isNotEmpty) 'MediaSourceId': s.file, 'PositionTicks': at.inMicroseconds * 10, 'IsPaused': !on, 'PlayMethod': 'DirectPlay'});

  /// Heard once while Home was not there.
  Future<void> wasHeard(String song) => home.request('POST', _way('/UserPlayedItems/$song'));

  /// All about one of whom only the name is known.
  Future<Artist> about(Artist a) => _or(() async { final m = await _ask('/Items/${a.id}'); return m.isEmpty ? a : artist(m, await home.base()); }, () => a);
  Future<Album?> albumOf(String id) => _or(() => _album(id), () => kept.albums().where((a) => a.id == id).firstOrNull);
  Future<Album?> _album(String id) async {
    final m = await _ask('/Items/$id');
    return m['Type'] == 'MusicAlbum' ? album(m, await home.base()) : null;
  }

  Future<List<SungLine>> words(Song s) async {
    if (!s.words) return const [];
    if (away) return kept.words(s);
    return [for (final l in _maps((await _ask('/Audio/${s.id}/Lyrics'))['Lyrics'])) SungLine(_s(l['Text']), l['Start'] == null ? null : _ticks(l['Start']))];
  }

  /// What the players of all systems take as it is; Home makes the rest into AAC.
  static const _plays = [('mp3', 'mp3'), ('flac', 'flac'), ('mp4,m4a', 'aac'), ('ogg', 'vorbis,opus'), ('wav', 'pcm_s16le')];

  /// Home names its address in the house, as others in it need that. This device goes the way it reaches Home by now, which may be another one.
  static String from(String at, String url) {
    final u = Uri.tryParse(url), way = Uri.tryParse(at);
    if (u == null || way == null || !way.hasAuthority || url.isEmpty) return url;
    return !u.hasAuthority ? way.resolve(url).toString() : u.replace(scheme: way.scheme, host: way.host, port: way.port).toString();
  }

  /// Addresses for these songs, in their order. Home gives at most fifty at once.
  Future<List<Ticket>> tickets(List<Song> l) async {
    if (away) throw const NoSound(Fault.home);
    Future<dynamic> ask({required bool own}) => home.request('POST', '/v1/tickets', {
      // What sounds here needs no address of Home that others in the house can reach.
      if (own) 'own': true,
      'who': who(), 'items': [for (final s in l) {'item': s.id, if (s.file.isNotEmpty) 'file': s.file}],
      'profile': {'DirectPlayProfiles': [for (final (c, k) in _plays) {'Type': 'Audio', 'Container': c, 'AudioCodec': k}]},
    });
    final dynamic a;
    // An older Home knows this only for channels.
    try { a = await ask(own: true).catchError((_) => ask(own: false), test: (e) => e is NoHome && e.code == 'own'); } on NoHome catch (e) { throw switch (e.code) { 'away' => const NoSound(Fault.home), 'item' || 'cannot' || 'form' => const NoSound(Fault.song), _ => NoSound(Fault.home, e.words) }; }
    final at = await home.base(), t = [for (final m in _maps((a as Map?)?['items'])) Ticket(from(at, _s(m['url'])), picture: from(at, _s(m['picture'])))];
    if (t.length != l.length || t.any((x) => x.url.isEmpty)) throw const NoSound(Fault.song);
    return t;
  }
}

/// The songs of [l] that were heard most. Nothing while that says little: less than three of them, or none more than once.
List<Song> mostOf(List<Song> l, {int count = 5}) {
  final heard = [for (final s in l) if (s.plays > 0) s]..sort((a, b) => b.plays.compareTo(a.plays));
  return heard.length < 3 || heard.first.plays < 2 ? const [] : heard.take(count).toList();
}

/// "7 songs, 28 min", "2 songs, 40 s"
String lengthOf(List<Song> l) {
  final all = l.fold(Duration.zero, (a, s) => a + s.length);
  return ['${l.length} song${l.length == 1 ? '' : 's'}', if (all.inSeconds > 0) all.inMinutes < 1 ? '${all.inSeconds} s' : spell(all.inMinutes)].join(', ');
}

/// The music of the person who listens; lib/main.dart gives it Home.
Music music = Music(null, () => '');
