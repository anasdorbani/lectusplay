import 'dart:convert';
import 'dart:typed_data';

import 'home_sync.dart';
import 'limits.dart';

/// The library of LectusPlay Home for its admin: what the pages in lib/screens/lib_*.dart ask (docs/library.md, "`/v1/library`"). Moving over is in lib/moving.dart.

typedef Answer = Map<String, dynamic>;
List<Answer> rowsOf(Object? v) => v is List ? [for (final x in v) if (x is Map) x.cast<String, dynamic>()] : const [];
Answer rowOf(Object? v) => v is Map ? v.cast<String, dynamic>() : <String, dynamic>{};
List<String> _words(Object? v) => v is List ? [for (final x in v) if (x is String) x] : const [];
String _s(Object? v) => v is String ? v : '';
int _n(Object? v) => v is num ? v.toInt() : 0;

/// What a folder can hold: its short word, its icon, what it is called, and one and many of what is in it.
enum FolderKind {
  films('film', 'Movies', 'movie'), shows('shows', 'Shows', 'show'), mixed('layers', 'Movies and shows', 'title'), home('video', 'Home videos', 'video'), music('music', 'Music', 'song'),
  photos('image', 'Photos', 'photo'), books('book', 'Books', 'book'), audiobooks('headphones', 'Audiobooks', 'audiobook'), podcasts('mic', 'Podcasts', 'podcast');

  const FolderKind(this.icon, this.title, this.one);
  final String icon, title, one;

  /// The question for the place of such a folder.
  String get where => switch (this) { mixed => 'Where are they?', home => 'Where are your videos?', music => 'Where is your music?', _ => 'Where are your ${title.toLowerCase()}?' };

  /// One that a newer Home knows and this app does not counts titles, as the mixed one.
  static FolderKind of(String s) => values.asNameMap()[s] ?? mixed;
}

class LibFolder {
  LibFolder(Answer m) : id = _s(m['id']), name = _s(m['name']), path = _s(m['path']), kind = FolderKind.of(_s(m['kind'])), there = m['there'] != false, fixed = m['fixed'] == true, count = _n(m['count']);
  final String id, name, path;
  final FolderKind kind;

  /// Its disk is there. [fixed]: it was given to Home when it was started, so it cannot be taken away here.
  final bool there, fixed;
  final int count;
}

class LibScan {
  LibScan(Answer m) : on = m['on'] == true, folder = _s(m['folder']), words = _s(m['words']), done = _n(m['done']), of = _n(m['of']), last = _n(m['last']) > 0 ? DateTime.fromMillisecondsSinceEpoch(_n(m['last']) * 1000) : null;
  final bool on;
  final String folder, words;

  /// [of] is 0 when nobody can say.
  final int done, of;
  final DateTime? last;
}

class LibraryNow {
  LibraryNow(Answer m) : folders = [for (final f in rowsOf(m['folders'])) LibFolder(f)], scan = LibScan(rowOf(m['scan'])), counts = rowOf(m['counts']), settings = rowOf(m['settings']);
  final List<LibFolder> folders;
  final LibScan scan;
  final Answer counts, settings;
  int count(String what) => _n(counts[what]);
  String get language => _s(settings['language']);
  String get country => _s(settings['country']);
  bool on(String setting) => settings[setting] == true;
}

/// Folders of the computer to choose from. [up] is '' at the top.
class Places {
  Places(Answer m) : path = _s(m['path']), up = _s(m['up']), folders = [for (final f in rowsOf(m['folders'])) (_s(f['name']), _s(f['path']))];
  final String path, up;
  final List<(String, String)> folders;
}

/// A title nobody is sure about.
class Unsure {
  Unsure(Answer m) : id = _s(m['id']), kind = _s(m['kind']), name = _s(m['name']), picture = _s(m['picture']), file = _s(m['file']).split('/').last, year = _n(m['year']), folder = _s(m['folder']);
  final String id, kind, name, picture, file, folder;
  final int year;
  String get called => year > 0 ? '$name $year' : name;
}

class FoundTitle {
  FoundTitle(Answer m) : from = _s(m['from']), key = _s(m['key']), name = _s(m['name']), about = _s(m['about']), picture = _s(m['picture']), year = _n(m['year']);
  final String from, key, name, about, picture;
  final int year;
}

/// One file of a title.
class LibFile {
  LibFile(Answer m) : id = _s(m['id']), way = _s(m['way']), label = _s(m['label']), edition = _s(m['edition']), size = _n(m['size']);
  final String id, way, label, edition;
  final int size;
  String get name => way.split('/').last;
}

/// All that is known of a title, and who said it: 'hand', 'nfo', 'outside' or 'name' for each field.
class Known {
  Known(this.raw) : id = _s(raw['id']), kind = _s(raw['kind']), picture = _s(raw['picture']), files = [for (final f in rowsOf(raw['files'])) LibFile(f)], from = rowOf(raw['from']);
  final Answer raw, from;
  final String id, kind, picture;
  final List<LibFile> files;
  String text(String field) => switch (raw[field]) { final List l => _words(l).join(', '), final num n => '${n.toInt()}', final String s => s, _ => '' };
  bool byHand(String field) => from[field] == 'hand';
}

class LibPicture {
  LibPicture(Answer m) : url = _s(m['url']), show = _s(m['show']), credit = _s(m['credit']), chosen = m['chosen'] == true;

  /// [url] chooses it, [show] is where to see it.
  final String url, show, credit;
  final bool chosen;
}

/// "Metropolis 1927": a year at the end is one, unless it is all there is.
(String, int) nameAndYear(String s) {
  final m = RegExp(r'^(.+?)[\s,(]+((?:18|19|20)\d\d)\)?$').firstMatch(s.trim());
  return m == null ? (s.trim(), 0) : (m[1]!, int.parse(m[2]!));
}

class LibraryAdmin {
  const LibraryAdmin(this.home);
  final Homes home;
  Future<Answer> _get(String path) async => rowOf(await home.request('GET', '/v1/library$path'));
  Future<Answer> _do(String method, String path, [Object? body]) async => rowOf(await home.request(method, '/v1/library$path', body ?? const <String, Object>{}));
  static String _in(String s) => Uri.encodeQueryComponent(s);

  Future<LibraryNow> now() async => LibraryNow(await _get(''));
  Future<Places> places([String path = '']) async => Places(await _get('/places?path=${_in(path)}'));
  Future<void> add(String name, String path, FolderKind kind) => _do('POST', '/folders', {'name': name, 'path': path, 'kind': kind.name});
  Future<void> change(LibFolder f, Map<String, Object?> to) => _do('PUT', '/folders/${f.id}', to);
  Future<void> remove(LibFolder f) => _do('DELETE', '/folders/${f.id}');
  Future<void> scan({String folder = '', bool all = false}) => _do('POST', '/scan', {if (folder.isNotEmpty) 'folder': folder, if (all) 'all': true});
  Future<void> set(Map<String, Object?> settings) => _do('PUT', '/settings', settings);

  Future<List<Unsure>> unsure() async => [for (final x in rowsOf((await _get('/unsure'))['items'])) Unsure(x)];
  Future<List<FoundTitle>> look(String id, String words) async {
    final (name, year) = nameAndYear(words);
    return [for (final x in rowsOf((await _get('/match/$id?q=${_in(name)}&year=$year'))['found'])) FoundTitle(x)];
  }

  Future<void> itIs(String id, FoundTitle t) => _do('POST', '/match/$id', {'from': t.from, 'key': t.key});

  /// None of them, and it is never asked again.
  Future<void> none(String id) => _do('POST', '/match/$id', const {'from': 'none', 'key': ''});

  Future<Known> item(String id) async => Known(await _get('/item/$id'));

  /// What somebody says about a title; null takes a field back.
  Future<void> say(String id, Map<String, Object?> fields) => _do('PUT', '/item/$id', fields);
  Future<List<LibPicture>> pictures(String id, String kind) async => [for (final x in rowsOf((await _get('/pictures/$id?kind=$kind'))['pictures'])) LibPicture(x)];
  Future<void> choose(String id, String kind, LibPicture p) => _do('PUT', '/pictures/$id', {'kind': kind, 'url': p.url});
  Future<void> bring(String id, String kind, Uint8List bytes) => _do('PUT', '/pictures/$id', {'kind': kind, 'data': base64Encode(bytes)});
  Future<void> join(List<String> ids) => _do('POST', '/join', {'ids': ids});

  /// The chosen files stand alone; without any, all of them do.
  Future<void> part(String id, [List<String> files = const []]) => _do('POST', '/part', {'id': id, if (files.isNotEmpty) 'files': files});
}

/// Where a picture that Home names can be fetched: from Home itself, or as it is. [base] is [Homes.base].
String pictureAt(String base, String at) => at.startsWith('/') ? '$base$at' : at;

/// Who sees a folder: it is a group of the library, among the films for all that is in it, and among the shows for its shows (docs/library.md).
extension FolderSeen on Limits {
  /// The library of the Home as a service of this device, or null when it is not there (yet).
  String? get librarySid { final s = services.where((s) => s.kind == 'home').firstOrNull; return s == null ? null : sidOf(s.id); }

  bool seesFolder(String who, LibFolder f) {
    final sid = librarySid, l = limitOf(who);
    if (sid == null) return true;
    bool ok(int kind) => switch (l.rule(sid, kind)) { null => true, final r => r.ids.contains(f.id) == r.only };
    return l.uses(sid) && ok(1) && (f.kind != FolderKind.shows || ok(2));
  }

  Limit withFolder(String who, LibFolder f, bool on) {
    final sid = librarySid;
    var l = limitOf(who);
    if (sid == null) return l;
    for (final kind in f.kind == FolderKind.shows || f.kind == FolderKind.mixed ? const [1, 2] : const [1]) {
      final r = l.rule(sid, kind), only = r?.only ?? false, ids = {...?r?.ids};
      on == only ? ids.add(f.id) : ids.remove(f.id);
      l = l.withRule(sid, kind, only, ids);
    }
    return l;
  }
}
