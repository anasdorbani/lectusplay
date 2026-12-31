import 'data.dart';
import 'home_sync.dart';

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
  const Song({required this.id, required this.name, this.by = const [], this.album = '', this.albumId = '', this.cover = '', this.length = Duration.zero, this.number, this.disc, this.words = false, this.loved = false, this.gain, this.albumGain});
  final String id, name, album, albumId, cover;
  final List<By> by;
  final Duration length;
  final int? number, disc;

  /// Whether Home has its words.
  final bool words, loved;

  /// How many dB bring it to the same loudness as all others, alone and within its album; null while nobody knows.
  final double? gain, albumGain;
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
  const Artist({required this.id, required this.name, this.picture = '', this.about = ''});
  final String id, name, picture, about;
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
  Music(this.home, this.who);
  final Homes home;

  /// The number of the person who listens.
  final String Function() who;
  static const _most = 500;

  Future<MediaMap> _ask(String path, [Map<String, String> q = const {}]) async {
    final a = await home.request('GET', Uri(path: '/media$path', queryParameters: {...q, 'userId': who()}).toString());
    return a is Map ? a.cast<String, dynamic>() : const {};
  }

  Future<List<T>> _items<T>(Map<String, String> q, T Function(MediaMap, String) make) async {
    final at = await home.base();
    return [for (final m in _maps((await _ask('/Items', {'recursive': 'true', 'limit': '$_most', ...q}))['Items'])) make(m, at)];
  }

  static List<By> _by(Object? v) => [for (final a in _maps(v)) if (_s(a['Name']).isNotEmpty) By(_s(a['Name']), _s(a['Id']))];
  static Song song(MediaMap m, String at) => Song(
    id: _s(m['Id']), name: _s(m['Name']), by: _by(m['ArtistItems']), album: _s(m['Album']), albumId: _s(m['AlbumId']), cover: _cover(m, at), length: _ticks(m['RunTimeTicks']), number: _n(m['IndexNumber']),
    disc: _n(m['ParentIndexNumber']), words: m['HasLyrics'] == true, loved: _loved(m), gain: _d(m['NormalizationGain']), albumGain: _d(m['AlbumNormalizationGain']));
  static Album album(MediaMap m, String at) => Album(id: _s(m['Id']), name: _s(m['Name']), by: _by(m['AlbumArtists']), cover: _cover(m, at), year: _n(m['ProductionYear']), loved: _loved(m));
  static Artist artist(MediaMap m, String at) => Artist(id: _s(m['Id']), name: _s(m['Name']), picture: _cover(m, at), about: _s(m['Overview']));

  Future<List<Album>> newest({int count = 20}) => _items({'includeItemTypes': 'MusicAlbum', 'sortBy': 'DateCreated', 'sortOrder': 'Descending', 'limit': '$count'}, album);
  Future<List<Album>> albums() => _items({'includeItemTypes': 'MusicAlbum', 'sortBy': 'SortName'}, album);
  Future<List<Album>> albumsBy(String artist) => _items({'includeItemTypes': 'MusicAlbum', 'albumArtistIds': artist, 'sortBy': 'ProductionYear,SortName', 'sortOrder': 'Descending'}, album);
  Future<List<Song>> songs(String album) => _items({'parentId': album, 'includeItemTypes': 'Audio', 'sortBy': 'ParentIndexNumber,IndexNumber,SortName'}, song);
  Future<List<Song>> songsBy(String artist) => _items({'artistIds': artist, 'includeItemTypes': 'Audio', 'sortBy': 'Album,ParentIndexNumber,IndexNumber'}, song);
  Future<List<Song>> loved() => _items({'includeItemTypes': 'Audio', 'filters': 'IsFavorite', 'sortBy': 'SortName'}, song);

  Future<List<Artist>> artists() async {
    final at = await home.base();
    return [for (final m in _maps((await _ask('/Artists/AlbumArtists', {'limit': '$_most', 'sortBy': 'SortName'}))['Items'])) artist(m, at)];
  }

  /// Songs that go with an album, an artist or a song.
  Future<List<Song>> mix(String id) async {
    final at = await home.base();
    return [for (final m in _maps((await _ask('/Items/$id/InstantMix', {'limit': '100'}))['Items'])) song(m, at)];
  }

  Future<List<SungLine>> words(Song s) async {
    if (!s.words) return const [];
    return [for (final l in _maps((await _ask('/Audio/${s.id}/Lyrics'))['Lyrics'])) SungLine(_s(l['Text']), l['Start'] == null ? null : _ticks(l['Start']))];
  }

  /// What the players of all systems take as it is; Home makes the rest into AAC.
  static const _plays = [('mp3', 'mp3'), ('flac', 'flac'), ('mp4,m4a', 'aac'), ('ogg', 'vorbis,opus'), ('wav', 'pcm_s16le')];

  /// Addresses for these songs, in their order. Home gives at most fifty at once.
  Future<List<Ticket>> tickets(List<Song> l) async {
    final a = await home.request('POST', '/v1/tickets', {
      'who': who(), 'items': [for (final s in l) {'item': s.id}],
      'profile': {'DirectPlayProfiles': [for (final (c, k) in _plays) {'Type': 'Audio', 'Container': c, 'AudioCodec': k}]},
    });
    final t = [for (final m in _maps((a as Map?)?['items'])) Ticket(_s(m['url']), picture: _s(m['picture']))];
    if (t.length != l.length || t.any((x) => x.url.isEmpty)) throw StateError('This cannot be played now.');
    return t;
  }
}

/// "7 songs, 28 min"
String lengthOf(List<Song> l) => ['${l.length} song${l.length == 1 ? '' : 's'}', spell(l.fold(Duration.zero, (a, s) => a + s.length).inMinutes)].join(', ');
