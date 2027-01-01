import 'dart:async';

import 'timeline.dart';

/// One film or channel that was added by its address.
class Link {
  const Link(this.name, this.url, {this.live = false});
  final String name, url;
  final bool live;
  Map<String, dynamic> get json => {'name': name, 'url': url, 'live': live};
  static Link of(Map<dynamic, dynamic> m) => Link(m['name'] as String, m['url'] as String, live: m['live'] == true);

  static const _ways = {'http', 'https', 'rtsp', 'rtsps', 'rtmp', 'rtmps', 'udp', 'rtp', 'srt', 'mms'};

  /// What is wrong with an address, or null.
  static String? wrong(String url) {
    final u = Uri.tryParse(url.trim());
    if (url.trim().isEmpty) return 'Paste the address of a film or channel';
    if (u == null || !u.hasScheme || u.host.isEmpty) return 'An address begins with http:// or https://';
    return _ways.contains(u.scheme.toLowerCase()) ? null : 'LectusPlay can’t open addresses that begin with ${u.scheme}:';
  }

  /// The best guess before anybody says it.
  static bool likeLive(String url) {
    final u = Uri.tryParse(url.trim());
    if (u == null || !u.hasScheme) return false;
    final p = u.path.toLowerCase();
    return !const {'http', 'https'}.contains(u.scheme.toLowerCase()) || p.contains('live') || p.endsWith('.m3u8') && !p.contains('vod') || p.endsWith('.ts');
  }

  /// "https://films.example.org/old/The%20General.mp4" is "The General".
  static String named(String url) {
    final u = Uri.tryParse(url.trim());
    if (u == null) return url;
    var n = '';
    try { n = u.pathSegments.where((p) => p.isNotEmpty).lastOrNull ?? ''; } catch (_) { /* a broken % in it */ }
    n = n.replaceFirst(RegExp(r'\.\w{2,4}$'), '');
    if (n.length < 3 || const {'index', 'master', 'playlist', 'live', 'stream', 'manifest', 'chunklist', 'video'}.contains(n.toLowerCase())) return u.host;
    return (n.contains(' ') ? n : n.replaceAll(RegExp('[._]+'), ' ')).trim();
  }
}

/// What a service is when it is no login of a TV service and no link of a playlist. Printing it never shows the token.
class Source {
  const Source._(this.kind, {this.name = '', this.address = '', this.server = '', this.user = '', this.userId = '', this.token = '', this.path = '', this.mark = '', this.links = const [], this.ways = const []});

  /// Plex, Jellyfin or Emby, after signing in there. [ways]: all its addresses, when more than one is known.
  factory Source.media(MediaPlaceOf p, MediaPassOf who, {List<String> ways = const []}) => Source._(p.plex ? 'plex' : p.emby ? 'emby' : 'jellyfin', ways: ways, name: p.name, address: p.address, server: p.id, user: who.user, userId: who.userId, token: who.token);

  /// [mark] is what macOS needs to open the folder again later.
  factory Source.folder(String path, {String mark = ''}) => Source._('folder', name: _last(path), path: path, mark: mark);

  /// The films on LectusPlay Home.
  factory Source.home(String name) => Source._('home', name: name);

  /// A playlist that is a file here.
  factory Source.file(String path, {String name = ''}) => Source._('file', name: (name.isEmpty ? _last(path) : name).replaceFirst(RegExp(r'\.(m3u8?|txt)$', caseSensitive: false), ''), path: path);
  factory Source.links(List<Link> links) => Source._('link', name: 'Links', links: links);

  /// "plex", "jellyfin", "emby", "folder", "home", "file" or "link".
  final String kind;
  final String name, address, server, user, userId, token, path, mark;
  final List<Link> links;
  final List<String> ways;
  bool get media => kind == 'plex' || kind == 'jellyfin' || kind == 'emby';
  static String _last(String path) => path.split(RegExp(r'[/\\]')).where((p) => p.isNotEmpty).lastOrNull ?? path;
  @override
  String toString() => 'Source($kind, $name)';
}

/// A media server that answered.
class MediaPlaceOf {
  const MediaPlaceOf({required this.address, required this.id, required this.name, this.version = '', this.emby = false, this.plex = false});
  final String address, id, name, version;
  final bool emby, plex;
  String get kind => plex ? 'Plex' : emby ? 'Emby' : 'Jellyfin';
}

class MediaPersonOf {
  const MediaPersonOf(this.name, {this.picture = '', this.password = true});
  final String name, picture;
  final bool password;
}

class MediaPassOf {
  const MediaPassOf(this.user, this.userId, this.token);
  final String user, userId, token;
  @override
  String toString() => 'MediaPassOf($user)';
}

/// A Plex server somebody may use; [there] when it answers now.
class PlexServerOf {
  const PlexServerOf(this.place, this.pass, {this.ways = const []});
  final MediaPlaceOf place;
  final MediaPassOf pass;
  final List<String> ways;
  bool get there => place.address.isNotEmpty;
}

/// Finding a media server and signing in to it. Each question fails with one plain sentence, a [String].
abstract class MediaDoor {
  /// Servers in the home network, one after the other as they answer.
  Stream<MediaPlaceOf> find();
  Future<MediaPlaceOf> look(String address);
  Future<List<MediaPersonOf>> people(MediaPlaceOf place);
  Future<MediaPassOf> signIn(MediaPlaceOf place, String name, String password);
  Future<bool> quickThere(MediaPlaceOf place);

  /// The code to type on a device that is signed in; then [quickWait] waits until that was done. Null when it was stopped.
  Future<String> quickStart(MediaPlaceOf place);
  Future<MediaPassOf?> quickWait(MediaPlaceOf place);

  /// The code to type at plex.tv/link; then [plexWait] waits until that was done and gives the people of their Plex Home, nobody when they are alone. Null when it was stopped.
  Future<String> plexStart();
  Future<List<MediaPersonOf>?> plexWait();

  /// The servers of who signed in, or of one of those people by their number there.
  Future<List<PlexServerOf>> plexServers({int? person, String pin = ''});

  /// Ends whatever still runs.
  void stop();
}

/// Subtitles beside a film.
class BesideOf {
  const BesideOf(this.url, {this.language = '', this.name = ''});
  final String url, language, name;
}

/// What came with the address of a film: subtitles beside it, its chapters, small pictures along it, and what its server wants to be told with.
class Extras {
  const Extras({this.subtitles = const [], this.chapters = const [], this.stills = const [], this.timeline, this.bits = 0, this.high = 0, this.makes = false, this.converted = false, this.why = '', this.who = 'your server', this.session, this.tell = true});
  final List<BesideOf> subtitles;

  /// Milliseconds and a name.
  final List<(int, String)> chapters;

  /// Milliseconds and the picture of a chapter, where the server has one.
  final List<(int, String)> stills;
  final Timeline? timeline;

  /// Of the film as it is: bits a second and height, 0 when nobody knows.
  final int bits, high;

  /// [who] can make it smaller ([Library.inSize]); whether this one is made anew already, and why, in one sentence or ''.
  final bool makes, converted;
  final String why, who;
  final Object? session;

  /// False when somebody watches whose places the server does not keep.
  final bool tell;
}
