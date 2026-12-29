import 'dart:convert';

import 'setup.dart';

/// One file with everything the person set up: that of the TV app (Backup.java), which it can read, and with it all of this app under "lectusplay".
/// It has the passwords in it.

/// What of the person's file is in it. The name of this device and its place at LectusPlay Home are not: they belong to one device.
const backed = {'services', 'saved', 'history', 'recent', 'searches', 'bells', 'choices', 'keys', 'people', 'who', 'own', 'pins', 'logins', 'pin', 'salt', 'pinOf', 'hidden', 'limits', 'used', 'more'};

const _languages = {'Any': '', 'English': 'en', 'French': 'fr', 'Arabic': 'ar', 'Spanish': 'es', 'German': 'de', 'Italian': 'it', 'Portuguese': 'pt', 'Turkish': 'tr'};
const _often = {'Every day': 'day', 'Every week': 'week', 'Off': 'never'};

/// Here and on the TV: the name, and other words for its values.
const _named = {'language': ('audiolang', _languages), 'subtitles': ('subsize', null), 'often': ('refresh', _often)};

String makeBackup(Map<String, dynamic> mine) {
  final choices = (mine['choices'] as Map).cast<String, dynamic>(), tv = <String, dynamic>{};
  for (final e in {...choices, ...?(mine['keys'] as Map?)?.cast<String, dynamic>()}.entries) {
    if (e.key.startsWith('start') || e.key.startsWith('later')) continue;
    final n = _named[e.key], v = n?.$2 == null ? e.value : n!.$2![e.value];
    if (v != null) tv[n?.$1 ?? e.key] = v == 'true' ? true : v == 'false' ? false : v;
  }
  final people = (mine['people'] as List?)?.cast<Map>() ?? const [{'id': '0', 'name': 'Me', 'face': '', 'color': '', 'kids': false}];
  tv['people'] = jsonEncode([for (final p in people) {...p, 'id': int.tryParse('${p['id']}') ?? 0}]);
  tv['who'] = '${mine['who'] ?? '0'}';
  // A PIN from before, in the TV's older form.
  for (final k in const ['pin', 'salt']) { if (mine[k] != null) tv[k] = mine[k]; }
  final services = [
    for (final s in (mine['services'] as List).cast<Map>()) if (s['other'] == null) () {
      final list = (s['playlist'] as String? ?? '').isNotEmpty, all = (s['addresses'] as List).cast<String>();
      return {
        'id': s['id'], 'kind': list ? 'm3u' : 'xtream', 'name': s['name'], 'server': list ? s['playlist'] : all.firstOrNull ?? '', 'user': s['user'] ?? '', 'pass': s['password'] ?? '', 'guide': s['guide'] ?? '', 'foundguide': '',
        'zone': s['zone'] ?? '', 'status': '', 'expires': s['ends'] ?? 0, 'screens': s['screens'] ?? 0, 'used': 0, 'updated': 0, 'hls': s['hls'] == true ? 1 : 0, 'more': all.skip(1).join('\n'), 'way': s['address'] ?? '', 'off': s['on'] == true ? 0 : 1,
      };
    }(),
  ];
  final saved = <Map<String, dynamic>>[], watched = <Map<String, dynamic>>[];
  for (final p in people) {
    final who = int.tryParse('${p['id']}') ?? 0, own = who == 0 ? mine : (mine['own'] as Map?)?['$who'] as Map? ?? const {};
    var n = 0;
    for (final e in ((own['saved'] as Map?) ?? const {}).entries) {
      final m = e.value as Map, live = '${e.key}'.split(':').elementAtOrNull(1) == '0';
      saved.add({'who': who, 'list': live ? 'fav' : 'mine', 'key': e.key, 'name': m['name'] ?? '', 'icon': m['poster'] ?? '', 'time': ++n});
    }
    for (final e in ((own['history'] as Map?) ?? const {}).entries) {
      final m = e.value as Map, ep = m['episode'] as Map?;
      if ('${e.key}'.split(':').elementAtOrNull(1) == '2' && ep == null) continue;
      watched.add({
        'who': who, 'key': ep == null ? e.key : '${e.key}:${ep['id']}', 'parent': ep == null ? '' : e.key, 'title': m['name'] ?? '', 'sub': ep == null ? '' : 'Season ${ep['season']}, episode ${ep['number']}', 'icon': m['poster'] ?? '',
        'kind': ep == null ? 1 : 2, 'pos': m['at'] ?? 0, 'len': m['length'] ?? 0, 'time': m['when'] ?? 0, 'done': m['done'] == true ? 1 : 0, 'ver': m['version'],
      });
    }
  }
  final hidden = [
    for (final k in (mine['hidden'] as List? ?? const []).cast<String>()) if (k.split(':') case [final s, final kind, ...final id] when id.isNotEmpty)
      {'service': int.parse(s), 'kind': int.parse(kind), 'id': id.join(':'), 'name': '', 'lang': 0, 'genres': 0, 'adult': 0, 'hidden': 1, 'ord': 0, 'n': 0},
  ];
  return jsonEncode({
    'app': 'couch-browser', 'version': 1, 'couch': <String, dynamic>{}, 'tv': tv, 'service': services, 'saved': saved, 'watched': watched, 'hidden': hidden,
    'lectusplay': {for (final k in backed) if (mine[k] != null) k: mine[k]},
  });
}

/// The person's file out of a backup of this app or of the TV app.
Map<String, dynamic> readBackup(String text) {
  const no = FormatException('This is not a backup of LectusPlay.');
  final Object? j;
  try { j = jsonDecode(text); } on FormatException { throw no; }
  if (j is! Map<String, dynamic> || j['app'] != 'couch-browser') throw no;
  if (j['lectusplay'] case final Map<String, dynamic> own) return {for (final k in backed) if (own[k] != null) k: own[k]};
  try { return _ofTv(j); } on Object { throw const FormatException('This backup is damaged.'); }
}

Map<String, dynamic> _ofTv(Map<String, dynamic> j) {
  final tv = j['tv'] as Map<String, dynamic>, choices = <String, dynamic>{}, keys = <String, dynamic>{}, own = <String, dynamic>{};
  final out = <String, dynamic>{'services': <dynamic>[], 'saved': <String, dynamic>{}, 'history': <String, dynamic>{}, 'choices': choices, 'keys': keys, 'own': own, 'who': '${tv['who'] ?? 0}'};
  final back = {for (final e in _named.entries) e.value.$1: (e.key, e.value.$2)};
  for (final MapEntry(:key, value: v) in tv.entries) {
    if (const {'people', 'who', 'pin', 'salt'}.contains(key) || v is! String && v is! bool && v is! num) continue;
    if (secrets.contains(key)) { keys[key] = '$v'; continue; }
    final n = back[key], word = n?.$2 == null ? '$v' : n!.$2!.entries.where((e) => e.value == v).firstOrNull?.key;
    if (word != null) choices[n?.$1 ?? key] = word;
  }
  for (final k in const ['pin', 'salt']) { if (tv[k] case final String v when v.isNotEmpty) out[k] = v; }
  final people = jsonDecode(tv['people'] as String? ?? '[]') as List;
  if (people.isNotEmpty) out['people'] = [for (final p in people.cast<Map>()) {'id': '${p['id']}', 'name': p['name'] ?? 'Me', 'face': p['face'] ?? '', 'color': p['color'] ?? '', 'kids': p['kids'] == true, if (p['admin'] == true) 'admin': true}];
  Map<String, dynamic> of(Object? who, String name) => ('$who' == '0' ? out : own.putIfAbsent('$who', () => <String, dynamic>{}) as Map<String, dynamic>).putIfAbsent(name, () => <String, dynamic>{}) as Map<String, dynamic>;

  for (final s in (j['service'] as List).cast<Map>()) {
    final m3u = s['kind'] == 'm3u';
    if (!m3u && s['kind'] != 'xtream') continue; // a media server or Home is joined anew: the TV's place there is its own
    final more = [for (final a in '${s['more'] ?? ''}'.split('\n')) if (a.trim().isNotEmpty) a.trim()];
    (out['services'] as List).add(<String, dynamic>{
      'id': s['id'], 'name': s['name'] ?? 'My TV', 'on': s['off'] != 1, 'addresses': m3u ? <String>[] : <String>[s['server'] as String, ...more], 'user': s['user'] ?? '', 'password': s['pass'] ?? '', 'playlist': m3u ? s['server'] : '',
      'address': s['way'] ?? '', 'zone': s['zone'] ?? '', 'hls': s['hls'] == 1, 'screens': s['screens'] ?? 0, 'ends': s['expires'] ?? 0, 'guide': s['guide'] ?? '',
    });
  }
  // Only one TV service is used at a time here.
  var on = false;
  for (final s in out['services'] as List) { if (s['on'] == true) { if (on) s['on'] = false; on = true; } }

  final ids = {for (final s in out['services'] as List) '${s['id']}'};
  bool there(String key) => ids.contains(key.split(':').first);
  Map<String, dynamic> card(String key, Map r, String name) => {'kind': key.split(':')[1] == '2' ? 1 : 0, 'name': name, 'poster': r['icon'] ?? '', 'wide': '', 'year': null, 'genre': ''};
  final saved = (j['saved'] as List).cast<Map>().toList()..sort((a, b) => ((a['time'] ?? 0) as num).compareTo((b['time'] ?? 0) as num));
  for (final r in saved) {
    final key = r['key'] as String;
    if (!there(key) || r['list'] != 'fav' && r['list'] != 'mine') continue;
    of(r['who'], 'saved')[key] = key.split(':')[1] == '0' ? <String, dynamic>{} : card(key, r, r['name'] as String? ?? '');
  }
  final place = RegExp(r'^Season (\d+), episode (\d+)', caseSensitive: false);
  final watched = (j['watched'] as List).cast<Map>().toList()..sort((a, b) => ((a['time'] ?? 0) as num).compareTo((b['time'] ?? 0) as num));
  for (final r in watched) {
    final key = r['key'] as String, show = r['parent'] as String? ?? '', at = r['pos'] as int? ?? 0, len = r['len'] as int? ?? 0, done = r['done'] == 1;
    if (!there(key) || key.contains('@') || r['kind'] == 0) continue;
    final h = of(r['who'], 'history'), when = r['time'] as int? ?? 0;
    if (show.isEmpty) {
      h[key] = {...card(key, r, r['title'] as String? ?? ''), 'at': at, 'length': len, 'when': when, 'version': r['ver'], 'parts': <String, dynamic>{}, 'done': done};
      continue;
    }
    final m = place.firstMatch(r['sub'] as String? ?? '');
    if (m == null || !key.startsWith('$show:')) continue;
    final s = int.parse(m[1]!), n = int.parse(m[2]!), parts = <String, dynamic>{...?(h[show] as Map?)?['parts'] as Map?, '${s}x$n': done ? 1 : len == 0 ? 0 : at / len};
    // The last one that was watched is where the show stands.
    h[show] = {...card(show, r, r['title'] as String? ?? ''), 'at': at, 'length': len, 'when': when, 'version': r['ver'], 'parts': parts, 'done': done,
      'episode': {'id': key.substring(show.length + 1), 'season': s, 'number': n, 'name': 'Episode $n', 'picture': ''}};
  }
  out['hidden'] = [for (final c in (j['hidden'] as List? ?? const []).cast<Map>()) if (c['hidden'] == 1) '${c['service']}:${c['kind']}:${c['id']}'];
  return out;
}
