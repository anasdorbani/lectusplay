import 'data.dart';
import 'home_sync.dart';

/// Photos, books, audiobooks and podcasts as LectusPlay Home has them (docs/library.md): what lib/screens/photo*.dart, book*.dart, read*.dart and podcast*.dart show.

typedef MediaMap = Map<String, dynamic>;
String _s(Object? v) => v is String ? v : '';
int _n(Object? v) => v is num && v.isFinite ? v.toInt() : 0;
Duration _ticks(Object? v) => Duration(microseconds: _n(v) ~/ 10);
List<MediaMap> _maps(Object? v) => v is List ? [for (final x in v) if (x is Map) x.cast<String, dynamic>()] : const [];

/// One photo, or a video among them.
class Photo {
  const Photo({required this.id, required this.name, this.taken, this.wide = 0, this.high = 0, this.video = false, this.length = Duration.zero, this.album = '', this.albumId = '', this.camera = '', this.tag = '', this.loved = false, this.at = ''});
  final String id, name, album, albumId, camera, tag, at;

  /// By the clock of the camera. With nothing but a day the time is midnight.
  final DateTime? taken;
  final int wide, high;
  final bool video, loved;
  final Duration length;

  /// How wide it is for its height.
  double get shape => wide > 0 && high > 0 ? (wide / high).clamp(.4, 3).toDouble() : video ? 16 / 9 : 4 / 3;
  bool get timed => taken != null && (taken!.hour > 0 || taken!.minute > 0);
  String picture(int high) => tag.isEmpty ? '' : at.startsWith('assets/') ? at : '$at/media/Items/$id/Images/Primary?tag=$tag&maxHeight=$high&quality=90';

  /// As large as Home makes it, for a whole screen.
  String get large => tag.isEmpty ? '' : at.startsWith('assets/') ? at : '$at/media/Items/$id/Images/Primary?tag=$tag&maxWidth=2560&maxHeight=2560&quality=92';
  Photo but({bool? loved}) => Photo(id: id, name: name, taken: taken, wide: wide, high: high, video: video, length: length, album: album, albumId: albumId, camera: camera, tag: tag, loved: loved ?? this.loved, at: at);
}

/// A folder of photos.
class PhotoAlbum {
  const PhotoAlbum({required this.id, required this.name, this.count = 0, this.cover = ''});
  final String id, name, cover;
  final int count;
}

/// A book to read or to hear.
class Book {
  const Book({required this.id, required this.name, this.by = const [], this.cover = '', this.year, this.about = '', this.genres = const [], this.series = '', this.number, this.part = 0, this.done = false, this.loved = false, this.heard = false, this.length = Duration.zero, this.at = Duration.zero, this.readers = const [], this.kind = '', this.chapters = const [], this.files = const []});
  final String id, name, cover, about, series, kind;
  final List<String> by, genres, readers;
  final int? year, number;

  /// How far this person is, 0 to 1.
  final double part;
  final bool done, loved;

  /// An audiobook.
  final bool heard;
  final Duration length, at;
  final List<(String, Duration)> chapters;

  /// The files of an audiobook in several ones: their numbers and lengths.
  final List<(String, Duration)> files;
  String get author => by.join(', ');
  bool get begun => !done && part > 0;
  Book but({bool? loved}) => Book(id: id, name: name, by: by, cover: cover, year: year, about: about, genres: genres, series: series, number: number, part: part, done: done, loved: loved ?? this.loved, heard: heard, length: length, at: at, readers: readers, kind: kind, chapters: chapters, files: files);
}

/// Some letters that look alike, and where a press on them leads.
class Run {
  const Run(this.text, [this.look = 0, this.to]);
  final String text;
  final int look;
  final (int, String)? to;
  static const bold = 1, slanted = 2, up = 4, down = 8, typed = 16, small = 32;
}

/// A paragraph, a heading, a picture.
class Piece {
  const Piece(this.kind, {this.runs = const [], this.deep = 0, this.side = '', this.mark = '', this.src = '', this.wide = 0, this.high = 0, this.ids = const []});
  final int wide, high; // of a picture, 0 when nobody knows
  final String kind, side, mark, src;
  final List<Run> runs;
  final int deep;
  final List<String> ids;
  String get text => runs.map((r) => r.text).join();

  /// As Home counts them: a letter outside the first plane is one.
  int get letters => runs.fold(0, (n, r) => n + r.text.runes.length);
}

class Chapter {
  const Chapter(this.name, this.part, this.at, this.deep);
  final String name, at;
  final int part, deep;
}

/// Where somebody is: the part or page, the letter in it, and the share of the whole in thousandths.
class ReadAt {
  const ReadAt(this.part, this.at, this.share);
  final int part, at, share;
}

/// What a book is made of: text in parts, or pages as pictures.
class OpenBook {
  const OpenBook({required this.id, required this.kind, this.pass = '', this.at = '', this.parts = const [], this.chapters = const [], this.pages = 0, this.back = false, this.place});
  final String id, kind, pass, at;
  final List<int> parts;
  final List<Chapter> chapters;
  final int pages;

  /// From right to left.
  final bool back;
  final ReadAt? place;
  bool get text => parts.isNotEmpty;
  int get letters => parts.fold(0, (a, b) => a + b);
  String page(int n, int width) => at.startsWith('assets/') ? at : '$at/media/Items/$id/Read/page/$n?width=$width&pass=$pass';
  String picture(String src, int width) => at.startsWith('assets/') ? at : '$at/media/Items/$id/Read/picture?name=${Uri.encodeQueryComponent(src)}&width=$width&pass=$pass';
}

/// What Home is asked, for one person.
class AtHome {
  AtHome(this.home, this.who);
  final Homes home;
  final String who;

  String way(String path, [Map<String, String> q = const {}]) => Uri(path: '/media$path', queryParameters: {...q, if (who.isNotEmpty) 'userId': who}).toString();
  Future<MediaMap> ask(String path, [Map<String, String> q = const {}]) async { final a = await home.request('GET', way(path, q)); return a is Map ? a.cast<String, dynamic>() : const {}; }
  Future<(List<T>, int)> items<T>(Map<String, String> q, T Function(MediaMap, String) make) async {
    final at = await home.base(), a = await ask('/Items', q), l = _maps(a['Items']);
    return ([for (final m in l) make(m, at)], _n(a['TotalRecordCount']));
  }
  static String _tag(MediaMap m) => _s((m['ImageTags'] as Map?)?['Primary']);
  static String cover(MediaMap m, String at) {
    if (m['Picture'] case final String sample) return sample;
    final own = _tag(m), id = _s(m['Id']), above = _s(m['AlbumPrimaryImageTag']);
    if (own.isEmpty && above.isEmpty) return '';
    return '$at/media/Items/${own.isEmpty ? _s(m['AlbumId']) : id}/Images/Primary?tag=${own.isEmpty ? above : own}&maxHeight=720&quality=90';
  }

  /// The kinds of folders in which this person finds something: `music`, `photos`, `books`, `audiobooks`, `podcasts` and those of films. An admin also finds a folder for podcasts that is still empty, to follow the first one.
  Future<Set<String>> kinds({bool admin = false}) async => {for (final m in _maps((await ask('/UserViews'))['Items'])) if (_n(m['LectusCount']) > 0 || admin && m['LectusKind'] == 'podcasts') _s(m['LectusKind'])};

  // ---- photos

  static Photo _photo(MediaMap m, String at) {
    final t = _s(m['LectusTaken']), day = _s(m['PremiereDate']);
    // The day of a photo is a day, wherever somebody looks at it.
    final taken = DateTime.tryParse(t.isNotEmpty ? t : day.length >= 10 ? day.substring(0, 10) : '');
    return Photo(id: _s(m['Id']), name: _s(m['Name']), taken: taken, wide: _n(m['Width']), high: _n(m['Height']), video: m['Type'] != 'Photo', length: _ticks(m['RunTimeTicks']), album: _s(m['Album']), albumId: _s(m['AlbumId']),
      camera: _maker(_s(m['CameraMake']), _s(m['CameraModel'])), tag: _tag(m), loved: (m['UserData'] as Map?)?['IsFavorite'] == true, at: m['Picture'] is String ? _s(m['Picture']) : at);
  }
  static String _maker(String maker, String model) => model.isEmpty || model.toLowerCase().startsWith(maker.toLowerCase()) ? model : '$maker $model'.trim();

  /// The newest first; [year] 0 is all of them. In [album] only what lies right in it.
  Future<(List<Photo>, int)> photos({int from = 0, int count = 200, String album = '', int year = 0, bool loved = false}) => items({
    'includeItemTypes': 'Photo,Video', 'lectusKind': 'photos', 'recursive': '${album.isEmpty}', if (album.isNotEmpty) 'parentId': album, 'sortBy': 'PremiereDate,SortName', 'sortOrder': 'Descending,Ascending',
    'startIndex': '$from', 'limit': '$count', if (year > 0) 'years': '$year', if (loved) 'isFavorite': 'true'}, _photo);

  /// The albums, the newest first; those right in [inside], by name.
  Future<List<PhotoAlbum>> albums({String inside = '', int count = 500, bool byName = false}) async => (await items({
    'includeItemTypes': 'PhotoAlbum', 'lectusKind': 'photos', 'fields': 'RecursiveItemCount', 'recursive': '${inside.isEmpty}', if (inside.isNotEmpty) 'parentId': inside, 'limit': '$count',
    ...byName || inside.isNotEmpty ? const {'sortBy': 'SortName'} : const {'sortBy': 'PremiereDate,DateCreated', 'sortOrder': 'Descending'}},
    (m, at) => PhotoAlbum(id: _s(m['Id']), name: _s(m['Name']), count: _n(m['RecursiveItemCount'] ?? m['ChildCount']), cover: cover(m, at)))).$1.where((a) => a.count > 0).toList();

  Future<List<int>> years() async => [for (final y in ((await ask('/Items/Filters', {'includeItemTypes': 'Photo'}))['Years'] as List?) ?? const []) if (y is num && y > 0) y.toInt()]..sort((a, b) => b - a);

  /// Everything about one, with where it was taken.
  Future<MediaMap> about(String id) => ask('/Items/$id');

  // ---- all of them

  Future<void> love(String id, bool on) => home.request(on ? 'POST' : 'DELETE', way('/UserFavoriteItems/$id'));

  /// The file itself, at an address that needs no token; and its name.
  Future<(String, String)> file(String id) async { final a = await ask('/Items/$id/Save'); return ('${await home.base()}${_s(a['Url'])}', _s(a['Name'])); }

  // ---- books

  static List<(String, Duration)> chapters(MediaMap m) => [for (final (i, c) in _maps(m['Chapters']).indexed) (_s(c['Name']).isEmpty ? 'Chapter ${i + 1}' : _s(c['Name']), _ticks(c['StartPositionTicks']))];

  static Book book(MediaMap m, String at) {
    final u = m['UserData'] is Map ? (m['UserData'] as Map).cast<String, dynamic>() : const <String, dynamic>{}, people = _maps(m['People']), share = u['PlayedPercentage'];
    List<String> of(String part) => [for (final p in people) if (p['Type'] == part || p['Role'] == part) _s(p['Name'])];
    final heard = m['Type'] == 'AudioBook', by = of('Author'), length = _ticks(m['RunTimeTicks']), pos = _ticks(u['PlaybackPositionTicks']);
    return Book(id: _s(m['Id']), name: _s(m['Name']), by: by.isNotEmpty || !heard ? by : [for (final a in _maps(m['AlbumArtists'])) _s(a['Name'])], readers: of('Reader'), cover: cover(m, at), year: m['ProductionYear'] is num ? _n(m['ProductionYear']) : null, about: _s(m['Overview']),
      genres: [for (final g in (m['Genres'] as List?) ?? const []) _s(g)], series: _s(m['SeriesName']), number: m['IndexNumber'] is num ? _n(m['IndexNumber']) : null, heard: heard, length: length, at: pos,
      part: share is num && share.isFinite ? (share / 100).clamp(0, 1).toDouble() : length > Duration.zero ? (pos.inSeconds / length.inSeconds).clamp(0, 1).toDouble() : 0,
      done: u['Played'] == true, loved: u['IsFavorite'] == true, kind: _s(m['Container']),
      chapters: chapters(m),
      files: [for (final p in _maps(m['LectusParts'])) (_s(p['Id']), _ticks(p['RunTimeTicks']))]);
  }

  static const _both = {'includeItemTypes': 'Book,AudioBook', 'lectusKind': 'books,audiobooks', 'recursive': 'true', 'fields': 'People'};
  Future<List<Book>> begun() async => (await items({..._both, 'filters': 'IsResumable', 'sortBy': 'DatePlayed', 'sortOrder': 'Descending', 'limit': '30'}, book)).$1;
  Future<(List<Book>, int)> books({int from = 0, int count = 200, bool fresh = false, bool loved = false, String words = ''}) => items({
    ..._both, 'startIndex': '$from', 'limit': '$count', ...fresh ? const {'sortBy': 'DateCreated', 'sortOrder': 'Descending'} : const {'sortBy': 'SortName'}, if (loved) 'isFavorite': 'true', if (words.isNotEmpty) 'searchTerm': words}, book);
  Future<List<Book>> booksBy(String name) async => (await items({..._both, 'person': name, 'sortBy': 'ProductionYear,SortName', 'limit': '100'}, book)).$1;
  Future<Book> theBook(String id) async => book(await about(id), await home.base());

  Future<OpenBook> open(String id) async {
    final a = await ask('/Items/$id/Read'), p = a['Place'];
    return OpenBook(id: id, kind: _s(a['Kind']), pass: _s(a['Pass']), at: a['Picture'] is String ? _s(a['Picture']) : await home.base(), back: a['Back'] == true, pages: _n(a['Pages']), parts: [for (final n in (a['Parts'] as List?) ?? const []) _n(n)],
      chapters: [for (final c in _maps(a['Chapters'])) Chapter(_s(c['Name']), _n(c['Part']), _s(c['At']), _n(c['Deep']))],
      place: p is Map ? ReadAt(_n(p['Part']), _n(p['At']), p['Done'] == true && _n(p['Share']) >= 995 ? 1000 : _n(p['Share'])) : null);
  }
  Future<List<Piece>> part(String id, int n) async => [
    for (final m in _maps(await home.request('GET', way('/Items/$id/Read/$n')))) Piece(_s(m['kind']), deep: _n(m['deep']), side: _s(m['side']), mark: _s(m['mark']), src: _s(m['src']), wide: _n(m['wide']), high: _n(m['high']), ids: [for (final i in (m['ids'] as List?) ?? const []) _s(i)],
      runs: [for (final r in _maps(m['text'])) Run(_s(r['t']), _n(r['s']), switch (r['to']) { [final num p, final String a] => (p.toInt(), a), _ => null })])];
  Future<void> keep(String id, ReadAt p) => home.request('POST', way('/Items/$id/Read'), {'Part': p.part, 'At': p.at, 'Share': p.share});
  Future<void> forget(String id) => home.request('DELETE', way('/Items/$id/Read'));
}

const _days = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];
const _months = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];

/// "Sunday, 9 August", with the year when it is another one.
String dayOf(DateTime? d, DateTime now) => d == null ? 'Without a date' : '${_days[d.weekday - 1]}, ${d.day} ${_months[d.month - 1]}${d.year == now.year ? '' : ' ${d.year}'}';
String photosOf(int n) => n == 1 ? '1 photo' : '${'$n'.replaceAllMapped(RegExp(r'(\d)(?=(\d{3})+$)'), (m) => '${m[1]},')} photos';

/// "5 h left", "12 min left"
String leftOf(Duration d) => d.inMinutes >= 60 ? '${(d.inMinutes / 60).round()} h left' : '${d.inMinutes < 1 ? 1 : d.inMinutes} min left';

/// "9:12", "1:04:09"
String timeOf(Duration d) { final s = d.isNegative ? 0 : d.inSeconds, h = s ~/ 3600, m = s % 3600 ~/ 60; return '${h > 0 ? '$h:${'$m'.padLeft(2, '0')}' : '$m'}:${'${s % 60}'.padLeft(2, '0')}'; }

AtHome atHome(Library lib, Homes home) => AtHome(home, lib.me.id);
