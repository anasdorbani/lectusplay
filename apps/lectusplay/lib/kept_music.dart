import 'dart:convert';

import 'package:flutter/foundation.dart';

import 'loads.dart';
import 'music.dart';

/// A song that somebody wants on this device. Its cover is a file here.
class KeptSong {
  const KeptSong({required this.id, required this.about, required this.song, this.state = DownState.waits, this.part = 0, this.bytes = 0, this.waits = '', this.words = ''});

  /// Its number in the queue.
  final String id;
  final KeptAbout about;
  final Song song;
  final DownState state;
  final double part;
  final int bytes;

  /// As in [Down].
  final String waits, words;
  bool get here => state == DownState.here;
  bool get moves => state == DownState.coming || state == DownState.made;
}

/// What is written down with a song, so that its album and its playlists are there without Home.
class KeptAbout {
  const KeptAbout(this.song, {this.picture = '', this.by = const [], this.year, this.own = false, this.lists = const {}});
  final Song song;

  /// Its cover, without where Home is.
  final String picture;

  /// Who made the album.
  final List<By> by;
  final int? year;

  /// It was taken itself or with its album, and not only with a playlist.
  final bool own;

  /// The playlists it was taken with: their names, and its place in them.
  final Map<String, (String, int)> lists;
  bool get wanted => own || lists.isNotEmpty;
  KeptAbout but({bool? own, Map<String, (String, int)>? lists}) => KeptAbout(song, picture: picture, by: by, year: year, own: own ?? this.own, lists: lists ?? this.lists);

  static List<List<String>> _out(List<By> l) => [for (final b in l) [b.name, b.id]];
  static List<By> _in(Object? v) => [if (v is List) for (final b in v) if (b is List && b.length == 2) By('${b[0]}', '${b[1]}')];
  String write() => jsonEncode({
    'name': song.name, if (song.by.isNotEmpty) 'by': _out(song.by), 'album': song.album, 'in': song.albumId, 'long': song.length.inMilliseconds, 'number': ?song.number, 'disc': ?song.disc,
    if (song.words) 'words': true, 'gain': ?song.gain, 'gains': ?song.albumGain, 'picture': picture, if (by.isNotEmpty) 'made': _out(by), 'year': ?year, if (own) 'own': true,
    if (lists.isNotEmpty) 'lists': {for (final MapEntry(:key, value: (n, i)) in lists.entries) key: [n, i]},
  });

  /// [cover] is the file of the cover here.
  static KeptAbout read(String id, String text, String cover) {
    Object? j;
    try { j = jsonDecode(text); } on FormatException { /* then only its number is known */ }
    final m = j is Map ? j : const <String, Object?>{}, l = m['lists'];
    String s(String k) => m[k] is String ? m[k] as String : '';
    int? n(String k) => m[k] is num ? (m[k] as num).toInt() : null;
    double? d(String k) => m[k] is num ? (m[k] as num).toDouble() : null;
    return KeptAbout(Song(id: id, name: s('name'), by: _in(m['by']), album: s('album'), albumId: s('in'), cover: cover, length: Duration(milliseconds: n('long') ?? 0), number: n('number'), disc: n('disc'), words: m['words'] == true, gain: d('gain'), albumGain: d('gains')),
      picture: s('picture'), by: _in(m['made']), year: n('year'), own: m['own'] == true,
      lists: {if (l is Map) for (final e in l.entries) if (e.value case [final String n, final int i]) '${e.key}': (n, i)});
  }
}

/// Songs, albums and playlists on this device, over the same queue as films. [KeptMusic] itself keeps nothing, as in a browser; lib/real_songs.dart does.
class KeptMusic extends ChangeNotifier {
  static final none = KeptMusic();

  /// The favourites in place of a playlist.
  static const hearts = '*';

  bool get there => false;
  List<KeptSong> get all => const [];

  /// Wants these as [about] says, in this order.
  Future<void> want(List<KeptAbout> l) async {}
  Future<void> away(List<KeptSong> l) async {}

  /// The address of the file of a song, or '' when it is not here.
  String file(Song s) => '';
  Future<List<SungLine>> words(Song s) async => const [];

  /// Heard while Home was not there: it is told later.
  void heard(Song s) {}

  // ---- worked out from the above

  KeptSong? at(String song) => all.where((k) => k.song.id == song).firstOrNull;
  static String Function(String cover) pictureOut = (c) => c;

  /// Takes songs by themselves, with their [album], or with a playlist.
  Future<void> take(List<Song> l, {Album? album, (String, String)? list}) {
    final had = {for (final k in all) k.song.id: k.about};
    return want([for (final (i, s) in l.indexed) switch (had[s.id]) {
      final h? => h.but(own: h.own || list == null, lists: list == null ? null : {...h.lists, list.$1: (list.$2, i)}),
      _ => KeptAbout(s, picture: pictureOut(s.cover), by: album?.by ?? const [], year: album?.year, own: list == null, lists: {if (list != null) list.$1: (list.$2, i)}),
    }]);
  }

  /// Takes songs away, or with [list] only a playlist: a song stays as long as something else wants it.
  Future<void> drop(List<KeptSong> l, {String? list}) async {
    final stay = <KeptAbout>[], go = <KeptSong>[];
    for (final k in l) {
      final a = list == null ? k.about.but(own: false) : k.about.but(lists: {...k.about.lists}..remove(list));
      if (a.wanted) { stay.add(a); } else { go.add(k); }
    }
    if (go.isNotEmpty) await away(go);
    if (stay.isNotEmpty) await want(stay);
  }

  /// What belongs to one album, or to one playlist, in its order.
  List<KeptSong> ofAlbum(String id) => [for (final k in all) if (k.about.own && k.song.albumId == id) k]..sort((a, b) => _number(a.song).compareTo(_number(b.song)));
  static int _number(Song s) => (s.disc ?? 1) * 10000 + (s.number ?? 0);
  List<KeptSong> ofList(String id) => [for (final k in all) if (k.about.lists.containsKey(id)) k]..sort((a, b) => a.about.lists[id]!.$2.compareTo(b.about.lists[id]!.$2));

  /// A playlist as it is now: when it was taken, new songs come and others go.
  Future<void> listed(String id, String name, List<Song> now) async {
    final had = ofList(id);
    if (had.isEmpty || listEquals([for (final k in had) k.song.id], [for (final s in now) s.id]) && had.every((k) => k.about.lists[id]!.$1 == name)) return;
    final ids = {for (final s in now) s.id};
    await drop([for (final k in had) if (!ids.contains(k.song.id)) k], list: id);
    await take(now, list: (id, name));
  }

  // ---- for the pages when Home is not there: only what can be played

  Iterable<KeptSong> get _here => all.where((k) => k.here);
  Album _album(KeptSong k) => Album(id: k.song.albumId, name: k.song.album, by: k.about.by.isEmpty ? k.song.by : k.about.by, cover: k.song.cover, year: k.about.year);
  List<Album> albums() => ({for (final k in _here) if (k.about.own && k.song.albumId.isNotEmpty) k.song.albumId: _album(k)}.values.toList())..sort((a, b) => a.name.toLowerCase().compareTo(b.name.toLowerCase()));
  List<Artist> artists() => ({for (final k in _here) for (final b in k.about.by.isEmpty ? k.song.by : k.about.by) if (b.id.isNotEmpty) b.id: Artist(id: b.id, name: b.name)}.values.toList())..sort((a, b) => a.name.toLowerCase().compareTo(b.name.toLowerCase()));

  /// The taken playlists with their names, without the favourites.
  Map<String, String> get lists => {for (final k in all) for (final MapEntry(:key, :value) in k.about.lists.entries) if (key != hearts) key: value.$1};
  List<Song> inList(String id) => [for (final k in ofList(id)) if (k.here) k.song];
  List<Song> songs(String album) => [for (final k in ofAlbum(album)) if (k.here) k.song];
  List<Song> songsBy(String artist) => [for (final k in _here) if (k.song.by.any((b) => b.id == artist) || k.about.by.any((b) => b.id == artist)) k.song];
}

/// Knows when a song counts as heard: after half of it, or four minutes. Home counts by the same rule (apps/home/src/media/sessions.rs).
class Ear {
  Ear({DateTime Function()? now}) : _now = now ?? DateTime.now;
  final DateTime Function() _now;
  String _song = '';
  Duration _at = Duration.zero, _sum = Duration.zero;
  DateTime? _when;
  bool _counted = false;

  /// True once for each time a song is played.
  bool hears(String song, Duration at, Duration length, {required bool over}) {
    final now = _now(), before = _when, on = at - _at;
    if (before == null || song != _song) {
      _counted = false; _sum = at <= const Duration(seconds: 15) ? at : Duration.zero;
    } else if (on > Duration.zero) {
      // A jump is not listening.
      final past = now.difference(before);
      _sum += on < past ? on : past;
    }
    _song = song; _at = at; _when = over ? null : now;
    final half = length ~/ 2, enough = half < const Duration(minutes: 4) ? half : const Duration(minutes: 4);
    if (_counted || length <= Duration.zero || _sum < enough) return false;
    return _counted = true;
  }
}
