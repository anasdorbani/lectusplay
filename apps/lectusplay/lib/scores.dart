import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';

import 'home_sync.dart' show alone;
import 'live_data.dart';
import 'sport_art.dart';

/// How a match stands, in which minute and in which competition, with the signs of both sides.
class Score {
  const Score({this.state = '', this.minute = '', this.league = '', this.home = '', this.away = '', this.homeSign = '', this.awaySign = '', this.one, this.two, this.start, this.names = const ([], []), this.of});

  /// The same match the other way round.
  final Score? of;

  /// One and the same for every name that a match has.
  Score get match => of ?? this;

  /// "pre", "in" or "post".
  final String state;
  final String minute, league, home, away, homeSign, awaySign;
  final int? one, two;
  final DateTime? start;
  final (List<String>, List<String>) names;
  bool get live => state == 'in';
  bool get over => state == 'post';
  bool get begun => state != 'pre' && home.isNotEmpty && away.isNotEmpty;
  Score get turned => Score(state: state, minute: minute, league: league, home: away, away: home, homeSign: awaySign, awaySign: homeSign, one: two, two: one, start: start, names: (names.$2, names.$1), of: this);
}

/// Read from the scoreboard that ESPN's own pages use: it needs no key, but nobody promises that it stays, so everything works without it.
/// It is asked for a sport and never for a team. The same rules as in Scores.java. A browser may ask nobody but its Home.
class Scores extends ChangeNotifier {
  static const _from = {
    'Football': ['soccer/all'], 'American football': ['football/nfl', 'football/college-football'], 'Basketball': ['basketball/nba', 'basketball/mens-college-basketball'],
    'Ice hockey': ['hockey/nhl'], 'Baseball': ['baseball/mlb'], 'Tennis': ['tennis/atp', 'tennis/wta'], 'Fighting': ['mma/ufc'],
  };
  static const _near = Duration(hours: 3, minutes: 30);
  String at = 'https://site.api.espn.com';
  bool on = !kIsWeb && !alone;

  /// What the sample service says, by the names of its matches.
  final told = <String, Score>{};
  final by = <String, List<Score>>{};
  final _read = <String, DateTime>{};

  /// What is known by now, without asking anybody. A repeat at another hour gets none: nobody wants to hear the end of it.
  Score? of(Game m) {
    if (told[m.name] case final s?) return s;
    if (m.away.isEmpty || by.isEmpty) return null;
    final t = m.start ?? DateTime.now(), a = teamKey(m.home), b = teamKey(m.away), from = m.sport.isEmpty ? by.keys : _from[m.sport] ?? const <String>[];
    for (final s in from.expand((f) => by[f] ?? const <Score>[])) {
      if (s.start!.difference(t).abs() > _near) continue;
      if (same(a, s.names.$1) && same(b, s.names.$2)) return s;
      if (same(b, s.names.$1) && same(a, s.names.$2)) return s.turned;
    }
    return null;
  }
  static bool same(String key, List<String> names) => names.any((n) => n == key || n.length > 3 && key.length > 3 && (n.contains(key) || key.contains(n)));

  /// Reads the scoreboards of the sports that are on by now or within hours.
  Future<void> load(List<Game> all, {bool allowed = true}) async {
    if (!allowed) { if (by.isNotEmpty) { by.clear(); _read.clear(); notifyListeners(); } return; }
    if (!on) return;
    final now = DateTime.now(), want = {for (final m in all) if (m.away.isNotEmpty && (m.start == null || m.start!.isBefore(now.add(const Duration(hours: 12))))) ...?_from[m.sport.isEmpty ? 'Football' : m.sport]};
    var any = false;
    for (final f in want) {
      final live = (by[f] ?? const []).any((s) => s.live || s.state == 'pre' && s.start!.isBefore(now.add(const Duration(minutes: 2))) && s.start!.isAfter(now.subtract(_near)));
      if (_read[f] case final had? when now.difference(had) < (live ? const Duration(seconds: 55) : const Duration(minutes: 10))) continue;
      _read[f] = now;
      final c = HttpClient()..connectionTimeout = const Duration(seconds: 12)..userAgent = 'LectusPlay';
      try {
        final r = await (await c.getUrl(Uri.parse('$at/apis/site/v2/sports/$f/scoreboard'))).close().timeout(const Duration(seconds: 15));
        if (r.statusCode != 200) continue;
        by[f] = await compute(_parsed, (await r.transform(utf8.decoder).join(), f.startsWith('soccer')));
        any = true;
      } catch (_) { /* then the cards stand without it */ } finally { c.close(force: true); }
    }
    if (any) notifyListeners();
  }
  static List<Score> _parsed((String, bool) x) => parse(jsonDecode(x.$1) as Map<String, dynamic>, x.$2);

  static List<Score> parse(Map<String, dynamic> o, bool football) {
    List<Map<String, dynamic>> list(dynamic l) => l is List ? l.whereType<Map<String, dynamic>>().toList() : const [];
    final of = list(o['leagues']).firstOrNull, name = '${of?['abbreviation'] ?? of?['name'] ?? ''}', out = <Score>[];
    for (final e in list(o['events'])) {
      final tours = list(e['groupings']);
      for (final (c, league) in tours.isEmpty ? [for (final c in list(e['competitions'])) (c, football ? '${c['altGameNote'] ?? ''}'.split(',').first : name)] : [for (final g in tours) for (final c in list(g['competitions'])) (c, '${e['name'] ?? ''}')]) {
        var two = list(c['competitors']);
        final type = (c['status'] as Map<String, dynamic>?)?['type'] as Map<String, dynamic>?, start = DateTime.tryParse('${c['date']}')?.toLocal();
        if (two.length != 2 || type == null || start == null) continue;
        if (two[0]['homeAway'] == 'away' && two[1]['homeAway'] == 'home') two = [two[1], two[0]];
        final [a, b] = two;
        final names = (_names(a), _names(b)), state = '${type['state']}';
        if (names.$1.isEmpty || names.$2.isEmpty) continue;
        var minute = state == 'post' ? 'Ended' : state == 'in' ? '${type['shortDetail'] ?? ''}'.replaceFirstMapped(RegExp(r'^(.*) - (.*)$'), (m) => '${m[2]} ${m[1]}') : '';
        if (minute.length > 14) minute = '';
        out.add(Score(state: state, minute: minute, league: league, start: start, names: names, home: _points(a), away: _points(b), homeSign: _sign(a), awaySign: _sign(b), one: _tone(a), two: _tone(b)));
      }
    }
    return out;
  }
  static List<String> _names(Map<String, dynamic> side) {
    final t = side['team'], p = side['athlete'];
    return {if (t is Map) for (final k in const ['displayName', 'shortDisplayName', 'name', 'location']) teamKey('${t[k] ?? ''}'), if (p is Map) for (final k in const ['displayName', 'fullName']) teamKey('${p[k] ?? ''}')}.difference(const {'', 'tbd'}).toList();
  }

  /// Points and goals; in tennis the sets won.
  static String _points(Map<String, dynamic> side) {
    if ('${side['score'] ?? ''}' case final s when s.isNotEmpty) return s;
    final sets = side['linescores'];
    return sets is List ? '${sets.where((s) => s is Map && s['winner'] == true).length}' : '';
  }

  /// The badge of a team, or the flag of a player, no larger than a card needs it.
  static String _sign(Map<String, dynamic> side) {
    const at = 'https://a.espncdn.com/i/';
    final t = side['team'], p = side['athlete'], flag = p is Map ? p['flag'] : null, s = '${(t is Map ? t['logo'] : flag is Map ? flag['href'] : null) ?? ''}';
    return s.startsWith(at) ? small(s.substring(at.length)) : s.startsWith('http') ? s : '';
  }
  static String small(String picture) => 'https://a.espncdn.com/combiner/i?img=/i/$picture&w=200&h=200';
  static int? _tone(Map<String, dynamic> side) { final t = side['team']; return t is! Map ? null : SportArt.tone('#${t['color']}') ?? SportArt.tone('#${t['alternateColor']}'); }
}

final scores = Scores();
