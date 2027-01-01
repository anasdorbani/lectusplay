import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart' show rootBundle;

import 'home_sync.dart' show alone;
import 'live_data.dart';
import 'pictures.dart';
import 'scores.dart';

/// What one match looks like. Any part can be missing.
class SportLook {
  const SportLook({this.home = '', this.away = '', this.back = '', this.one, this.two});
  final String home, away, back;
  final int? one, two;
}

/// Badges, colours and pictures for what is on in sport. The teams of the large leagues are known by heart (assets/sport/teams.json, written by apps/pack/teams.py), the others come from TheSportsDB. Only the name of a team leaves the device, slowly and once a month;
/// what is known stands there at once, the rest comes in. Series such as Formula 1 are known by heart (assets/sport/leagues.json). The same rules as in SportArt.java.
/// A browser may ask nobody but its Home, so there the letters stay.
class SportArt extends ChangeNotifier {
  static const _sports = {'Football': 'Soccer', 'American football': 'American Football', 'Basketball': 'Basketball', 'Ice hockey': 'Ice Hockey', 'Baseball': 'Baseball', 'Cricket': 'Cricket', 'Rugby': 'Rugby', 'Handball and volleyball': 'Handball Volleyball', '': ''};
  static const _gap = Duration(milliseconds: 6500), _month = 30 * 86400000, _week = 7 * 86400000;

  /// Where to ask; the tests say otherwise.
  String at = 'https://www.thesportsdb.com';
  bool on = !kIsWeb && !alone;
  /// What the sample service says its matches look like, by their names.
  final told = <String, SportLook>{};

  /// This person wants no badges.
  bool off = false;
  final _known = <String, Map<String, dynamic>>{};
  final _asked = <String>{};
  final _line = <(String, String, String)>[];
  List<(RegExp, String, List<String>)>? _leagues;
  bool _busy = false, _read = false;

  File? get _file => KeptPicture.folder == null ? null : File('${KeptPicture.folder!.parent.path}/sport.json');
  static String _key(String team, String sport) => '${teamKey(team)}/$sport';

  Map<String, dynamic> _teams = const {};
  Map<String, dynamic>? _team(String team, String sport) {
    final s = (_teams[sport.isEmpty ? 'Football' : sport] as Map<String, dynamic>?)?[teamKey(team)] as String?;
    if (s == null) return null;
    final [picture, one, two] = s.split('|');
    return {'badge': Scores.small(picture), 'tone': tone('#$one') ?? tone('#$two')};
  }

  Future<void> _begin() async {
    if (_read) return;
    _read = true;
    try {
      final f = _file;
      if (f != null && f.existsSync()) { for (final MapEntry(:key, :value) in (jsonDecode(await f.readAsString()) as Map<String, dynamic>).entries) { _known.putIfAbsent(key, () => value as Map<String, dynamic>); } }
    } catch (_) { /* then it is asked again */ }
    try {
      _leagues = [for (final o in jsonDecode(await rootBundle.loadString('assets/sport/leagues.json')) as List<dynamic>)
        (RegExp('(?<![\\p{L}\\p{N}])(?:${o['words']})(?![\\p{L}\\p{N}])', unicode: true), '${o['badge']}/small', [for (final b in o['backs'] as List<dynamic>) b as String])];
    } catch (_) { _leagues = const []; }
    try { _teams = jsonDecode(await rootBundle.loadString('assets/sport/teams.json')) as Map<String, dynamic>; } catch (_) { /* then each is asked for */ }
    notifyListeners();
  }

  /// What is known by now, without asking anybody.
  SportLook look(Game m) {
    if (told[m.name] case final l?) return l;
    // With the score of this very match its signs are sure; otherwise they come from the name of each team.
    final s = off ? null : scores.of(m);
    if (!on || off) return s == null ? const SportLook() : SportLook(home: s.homeSign, away: s.awaySign, one: s.one, two: s.two);
    final a = _team(m.home, m.sport) ?? _known[_key(m.home, m.sport)], b = m.away.isEmpty ? null : _team(m.away, m.sport) ?? _known[_key(m.away, m.sport)], words = '${s?.league ?? ''} ${m.league} ${m.home} ${m.away}'.toLowerCase();
    final g = (_leagues ?? const []).where((l) => l.$1.hasMatch(words)).firstOrNull;
    String of(Map<String, dynamic>? o, String k) => o?[k] as String? ?? '';
    var back = of(a, 'back');
    if (back.isEmpty) back = of(b, 'back');
    if (back.isEmpty && g != null && g.$3.isNotEmpty) back = g.$3[teamKey(m.home).length % g.$3.length];
    String sign(String? sure, Map<String, dynamic>? o) => sure == null || sure.isEmpty ? of(o, 'badge') : sure;
    return SportLook(home: m.away.isEmpty ? g?.$2 ?? '' : sign(s?.homeSign, a), away: sign(s?.awaySign, b), back: back, one: a?['tone'] as int? ?? s?.one, two: b?['tone'] as int? ?? s?.two);
  }

  /// Asks for the teams nobody asked for yet, one after the other.
  void want(Iterable<Game> all, {bool allowed = true}) {
    if (allowed == off) { off = !allowed; notifyListeners(); }
    if (!on || off) return;
    unawaited(_begin().then((_) {
      final now = DateTime.now().millisecondsSinceEpoch;
      for (final m in all) {
        if (m.away.isEmpty || !_sports.containsKey(m.sport)) continue;
        for (final t in [m.home, m.away]) {
          if (_team(t, m.sport) != null) continue;
          final k = _key(t, m.sport), had = _known[k];
          if (had != null && now - (had['at'] as int) < (had.containsKey('badge') ? _month : _week) || !_asked.add(k)) continue;
          _line.add((t, m.sport, k));
        }
      }
      unawaited(_run());
    }));
  }

  Future<void> _run() async {
    if (_busy) return;
    _busy = true;
    while (_line.isNotEmpty) {
      final (team, sport, k) = _line.removeAt(0);
      try {
        final o = pick((await _ask('$at/api/v1/json/123/searchteams.php?t=${Uri.encodeQueryComponent(team)}'))['teams'], team, _sports[sport]!), now = DateTime.now().millisecondsSinceEpoch;
        _known[k] = o == null ? {'at': now} : {'at': now, 'badge': (o['strBadge'] as String? ?? '').isEmpty ? '' : '${o['strBadge']}/small', 'back': o['strFanart1'] as String? ?? '', 'tone': tone(o['strColour1'] as String?) ?? tone(o['strColour2'] as String?)};
        if (o != null) notifyListeners();
        await _file?.writeAsString(jsonEncode(_known));
      } catch (e) {
        _asked.remove(k);                                            // with the next look at the page
        if (e is! HttpException) { _line.clear(); _asked.clear(); break; }
        await Future<void>.delayed(const Duration(seconds: 61));
      }
      if (_line.isNotEmpty) await Future<void>.delayed(at.startsWith('https') ? _gap : Duration.zero);
    }
    _busy = false;
  }

  Future<Map<String, dynamic>> _ask(String url) async {
    final c = HttpClient()..connectionTimeout = const Duration(seconds: 12)..userAgent = 'LectusPlay';
    try {
      final r = await (await c.getUrl(Uri.parse(url))).close().timeout(const Duration(seconds: 15));
      if (r.statusCode != 200) throw HttpException('${r.statusCode}');
      return jsonDecode(await r.transform(utf8.decoder).join()) as Map<String, dynamic>;
    } finally { c.close(force: true); }
  }

  /// A team's own colour, dark enough for its badge and white words; null for one that is nearly white or black.
  static int? tone(String? hex) {
    final n = hex == null || hex.length != 7 ? null : int.tryParse(hex.substring(1), radix: 16);
    if (n == null) return null;
    final r = n >> 16 & 255, g = n >> 8 & 255, b = n & 255, light = (r * 3 + g * 6 + b) ~/ 10;
    if (light > 205 || light < 14) return null;
    final k = light > 130 ? .5 : .75;
    return 0xFF000000 | (r * k).round() << 16 | (g * k).round() << 8 | (b * k).round();
  }

  /// The team that is meant: of this sport, and called like that, also by one of its other names. Better none than another one.
  static Map<String, dynamic>? pick(Object? l, String team, String sport) {
    if (l is! List) return null;
    final k = teamKey(team);
    Map<String, dynamic>? near, same;
    for (final o in l.whereType<Map<String, dynamic>>()) {
      final of = o['strSport'] as String? ?? '?';
      if (sport.isNotEmpty && !sport.contains(of)) continue;
      if (teamKey(o['strTeam'] as String? ?? '') == k) { if (sport.isNotEmpty || of == 'Soccer') return o; same ??= o; }
      if (sport.isEmpty) continue;
      if ('${o['strTeamAlternate'] ?? ''},${o['strTeamShort'] ?? ''},${o['strKeywords'] ?? ''}'.split(',').any((s) => s.trim().isNotEmpty && teamKey(s) == k)) near ??= o;
    }
    return same ?? near;
  }
}

final sportArt = SportArt();
