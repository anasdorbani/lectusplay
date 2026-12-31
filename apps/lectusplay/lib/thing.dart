import 'data.dart';
import 'limits.dart' show Limits;

/// A title as other devices and Home know it: a room (docs/home.md, "Watching together") and another screen ("Other screens") get no address, everybody opens it with what their own device may use.
class Thing {
  const Thing({required this.key, required this.name, this.sub = '', this.year = 0, this.ms = 0, this.live = false, this.season = 0, this.number = 0, this.item, this.episode, this.channel, this.version});

  /// `<sid>:<kind>:<xid>`, an episode with `|<season>x<number>`, as in the records of Home. Empty for what only this device has.
  final String key;

  /// The film, the show or the channel; [sub] the name of the episode.
  final String name, sub;
  final int year, ms, season, number;
  final bool live;

  /// What it is here; null for one that came from another device.
  final Item? item;
  final Episode? episode;
  final Channel? channel;
  final Version? version;

  static Thing? of(Library lib, {Item? item, Episode? episode, Channel? channel, Version? version, Duration length = Duration.zero}) {
    if (channel == null && item == null) return null;
    final id = channel?.id ?? item!.id, minutes = episode?.minutes ?? (episode == null ? item?.minutes : null) ?? 0;
    final key = _key(lib, id) ?? [for (final v in item?.versions ?? const <Version>[]) ?_key(lib, v.id)].firstOrNull ?? '', at = episode == null || key.isEmpty ? '' : '|${episode.season}x${episode.number}';
    return Thing(key: '$key$at', name: channel?.name ?? item!.name, sub: episode?.name ?? '', year: item?.year ?? 0, live: channel != null, season: episode?.season ?? 0, number: episode?.number ?? 0,
      ms: channel != null ? 0 : length > Duration.zero ? length.inMilliseconds : minutes * 60000, item: item, episode: episode, channel: channel, version: version);
  }
  static Thing? playing(Library lib, Playing p, [Duration length = Duration.zero]) => of(lib, item: p.item, episode: p.episode, channel: p.channel, version: p.version, length: length);

  static String? _sid(Library lib, int? service) {
    if (service == null || lib is! Limits || !lib.services.any((s) => s.id == service)) return null;
    final sid = lib.sidOf(service);
    return sid.startsWith('here') ? null : sid; // a folder of this device
  }
  static String? _key(Library lib, String id) { final at = id.indexOf(':'), sid = at < 0 ? null : _sid(lib, int.tryParse(id.substring(0, at))); return sid == null ? null : '$sid${id.substring(at)}'; }

  bool get shared => key.isNotEmpty;
  bool same(Thing? o) => o != null && shared && o.key == key;

  Map<String, Object?> get json => {'key': key, 'name': name, if (sub.isNotEmpty) 'sub': sub, if (year > 0) 'year': year, 'ms': ms, 'live': live, if (season > 0 || number > 0) ...{'season': season, 'number': number}};
  static Thing? read(Object? j) {
    if (j is! Map) return null;
    int n(String k) => j[k] is num && (j[k] as num).isFinite ? (j[k] as num).toInt().clamp(0, 1 << 50) : 0;
    String s(String k) { final v = '${j[k] ?? ''}'; return v.length > 300 ? v.substring(0, 300) : v; }
    return Thing(key: s('key'), name: s('name'), sub: s('sub'), year: n('year'), ms: n('ms'), live: j['live'] == true, season: n('season'), number: n('number'));
  }

  /// "S1 E2, The lamp", the year, or nothing.
  String get line => number > 0 ? ['S$season E$number', if (sub.isNotEmpty) sub].join(', ') : year > 0 ? '$year' : '';

  /// As a call of Home names it for another screen; null when no screen can get it from there: a file of this device, or an episode of a service.
  Map<String, Object>? onScreen(Library lib) {
    if (!shared) return null;
    for (final id in [?version?.id, ?channel?.id, ?item?.id, for (final v in item?.versions ?? const <Version>[]) v.id]) {
      final p = id.split(':'), service = int.tryParse(p.first), sid = _sid(lib, service);
      if (p.length < 3 || sid == null) continue;
      if (lib.services.any((s) => s.id == service && s.kind == 'home')) { if (episode == null || episode!.id.isNotEmpty) return {'item': episode?.id ?? p.sublist(2).join(':')}; continue; }
      if (episode == null) return {'sid': sid, 'kind': live ? 0 : 1, 'id': p.sublist(2).join(':')};
    }
    return null;
  }

  /// Opens the same title with the services of this device: by its key, else by its exact name. Throws when it is not here.
  Future<Playing> open(Library lib) async {
    if (item != null || channel != null) return lib.open(item: item, episode: episode, channel: channel, version: version, fromStart: true);
    final p = key.split('|').first.split(':');
    final id = p.length < 3 || lib is! Limits ? null : [for (final s in lib.services) if (_sid(lib, s.id) == p.first) '${s.id}:${p.sublist(1).join(':')}'].firstOrNull;
    if (live) {
      final all = await lib.channels(), c = all.where((c) => c.id == id).firstOrNull ?? all.where((c) => c.name == name).firstOrNull;
      return c == null ? throw StateError('$name is not in your services.') : lib.open(channel: c);
    }
    Item? i;
    if (id != null) { try { i = await lib.item(id); } catch (_) { /* perhaps by its name */ } }
    if (i == null) {
      final f = await lib.find(name), l = [for (final x in number > 0 ? f.shows : f.movies) if (x.name == name) x], found = l.where((x) => year > 0 && x.year == year).firstOrNull ?? l.firstOrNull;
      i = found == null ? throw StateError('$name is not in your services.') : await lib.item(found.id);
    }
    if (number == 0) return lib.open(item: i, fromStart: true);
    final e = (await lib.episodes(i, season)).where((e) => e.number == number).firstOrNull;
    return e == null ? throw StateError('Your services do not have this episode.') : lib.open(item: i, episode: e, fromStart: true);
  }
}

/// The same, from another place.
Playing playingFrom(Playing s, Duration from) => Playing(s.url, title: s.title, note: s.note, live: s.live, from: s.live ? Duration.zero : from, item: s.item, episode: s.episode, channel: s.channel, version: s.version, headers: s.headers, more: s.more);
