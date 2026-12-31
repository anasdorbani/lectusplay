import 'data.dart';
import 'shelf.dart';

/// Podcasts, as LectusPlay Home has them (docs/library.md): it follows them and fetches an episode when somebody wants to hear it.

String _s(Object? v) => v is String ? v : '';
int _n(Object? v) => v is num && v.isFinite ? v.toInt() : 0;
Duration _ticks(Object? v) => Duration(microseconds: _n(v) ~/ 10);

class Podcast {
  const Podcast({required this.id, required this.name, this.by = '', this.cover = '', this.about = '', this.count = 0});
  final String id, name, by, cover, about;
  final int count;
}

class CastEpisode {
  const CastEpisode({required this.id, required this.name, this.podcast = '', this.podcastId = '', this.cover = '', this.about = '', this.date, this.length = Duration.zero, this.at = Duration.zero, this.done = false, this.here = false, this.chapters = const []});
  final String id, name, podcast, podcastId, cover, about;
  final DateTime? date;
  final Duration length, at;

  /// Heard to its end; [here]: Home has the file.
  final bool done, here;
  final List<(String, Duration)> chapters;
  bool get begun => !done && at > Duration.zero;
  double get part => length > Duration.zero ? (at.inSeconds / length.inSeconds).clamp(0, 1).toDouble() : 0;
}

/// How far an episode is on its way to Home.
class OnItsWay {
  const OnItsWay({this.here = false, this.part, this.why = ''});
  final bool here;

  /// Null while nobody knows.
  final double? part;

  /// Why it does not come, or ''.
  final String why;
}

/// A podcast as an admin sees it. The address may hold a key: it is shown to admins only.
class Followed {
  const Followed({required this.id, required this.name, required this.url, this.trouble = ''});
  final String id, name, url, trouble;
}

extension Casts on AtHome {
  static Podcast _podcast(MediaMap m, String at) => Podcast(id: _s(m['Id']), name: _s(m['Name']), cover: AtHome.cover(m, at), about: _s(m['Overview']), count: _n(m['ChildCount']), by: ((m['Studios'] as List?) ?? const []).map((x) => x is Map ? _s(x['Name']) : _s(x)).where((s) => s.isNotEmpty).join(', '));
  static CastEpisode episode(MediaMap m, String at) {
    final u = m['UserData'] is Map ? m['UserData'] as Map : const <String, Object?>{}, day = _s(m['PremiereDate']);
    return CastEpisode(id: _s(m['Id']), name: _s(m['Name']), podcast: _s(m['SeriesName']), podcastId: _s(m['SeriesId']), cover: AtHome.cover(m, at), about: _s(m['Overview']), date: DateTime.tryParse(day.length >= 10 ? day.substring(0, 10) : ''),
      length: _ticks(m['RunTimeTicks']), at: _ticks(u['PlaybackPositionTicks']), done: u['Played'] == true, here: m['LectusHere'] == true, chapters: AtHome.chapters(m));
  }

  static const _episodes = {'includeItemTypes': 'PodcastEpisode', 'recursive': 'true'};
  Future<List<Podcast>> podcasts() async => (await items(const {'includeItemTypes': 'Podcast', 'recursive': 'true', 'sortBy': 'SortName', 'fields': 'ChildCount,Studios', 'limit': '500'}, _podcast)).$1;
  Future<Podcast> podcast(String id) async => _podcast(await about(id), await home.base());

  /// The newest first; of one podcast, of all, or only those that have some words in their name.
  Future<(List<CastEpisode>, int)> episodes({String of = '', int from = 0, int count = 100, bool oldest = false}) => items({
    ..._episodes, if (of.isNotEmpty) 'parentId': of, 'startIndex': '$from', 'limit': '$count', 'sortBy': 'PremiereDate,SortName', 'sortOrder': oldest ? 'Ascending' : 'Descending'}, episode);
  Future<List<CastEpisode>> hearing() async => (await items(const {..._episodes, 'filters': 'IsResumable', 'sortBy': 'DatePlayed', 'sortOrder': 'Descending', 'limit': '30'}, episode)).$1;
  Future<CastEpisode> theEpisode(String id) async => episode(await about(id), await home.base());
  Future<List<CastEpisode>> keptEpisodes() async { final at = await home.base(); return [for (final m in ((await ask('/Podcasts/Kept'))['Items'] as List?) ?? const []) if (m is Map) episode(m.cast<String, dynamic>(), at)]; }
  Future<void> keepEpisode(String id, bool on) => home.request(on ? 'POST' : 'DELETE', way('/Audio/$id/Keep'));

  /// [now]: somebody wants to hear it. Home then fetches it first, and does not clear it away for a while.
  Future<OnItsWay> coming(String id, {bool now = false}) async {
    final a = await home.request(now ? 'POST' : 'GET', way('/Audio/$id/Fetch')), m = a is Map ? a : const <String, Object?>{}, of = _n(m['Of']);
    return OnItsWay(here: m['State'] == 'here', part: of > 0 ? (_n(m['Done']) / of).clamp(0, 1).toDouble() : null, why: m['State'] == 'failed' ? (_s(m['Why']).isEmpty ? 'The episode cannot be fetched.' : _s(m['Why'])) : '');
  }

  /// Heard to its end, or as if nobody had begun it.
  Future<void> heard(String id, bool on) => home.request(on ? 'POST' : 'DELETE', way('/UserPlayedItems/$id'));

  // ---- for admins

  Future<List<Followed>> followed() async {
    final a = await home.request('GET', '/v1/library/podcasts');
    return [for (final m in ((a as Map?)?['podcasts'] as List?) ?? const []) if (m is Map) Followed(id: _s(m['id']), name: _s(m['name']), url: _s(m['url']), trouble: _s(m['trouble']))];
  }
  Future<void> follow(String url) => home.request('POST', '/v1/library/podcasts', {'url': url});

  /// All of an OPML file; gives how many are new.
  Future<int> followAll(String opml) async => _n(((await home.request('POST', '/v1/library/podcasts', {'opml': opml})) as Map?)?['new']);
  Future<void> moveTo(String id, String url) => home.request('PUT', '/v1/library/podcasts/$id', {'url': url});
  Future<void> unfollow(String id) => home.request('DELETE', '/v1/library/podcasts/$id');
}

/// "28 Dec", with the year when it is another one.
String dateOf(DateTime? d, DateTime now) => d == null ? '' : d.year == now.year ? day(d).replaceFirst(' ${d.year}', '') : day(d);
