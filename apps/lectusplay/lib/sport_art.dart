import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart' show rootBundle;

import 'live_data.dart';
import 'scores.dart';

/// What one match looks like: the colours of its sides. Either can be missing.
class SportLook {
  const SportLook({this.one, this.two});
  final int? one, two;
}

/// The colours of who plays, and the symbol of each sport. No badge of a club or a league and no photo of an event is shown or asked for: they belong to others.
/// The colours of the large leagues' teams are known by heart (assets/sport/teams.json, written by apps/pack/teams.py), others come with the score or from the name.
/// The same rules as in SportArt.java.
class SportArt extends ChangeNotifier {
  /// What the sample service says its matches look like, by their names.
  final told = <String, SportLook>{};
  Map<String, dynamic>? _teams;

  Future<void> _begin() async {
    _teams = const {};
    try { _teams = jsonDecode(await rootBundle.loadString('assets/sport/teams.json')) as Map<String, dynamic>; notifyListeners(); } catch (_) { /* then the names give the colours */ }
  }
  int? _tone(String team, String sport) {
    if (_teams == null) unawaited(_begin());
    final s = (_teams![sport.isEmpty ? 'Football' : sport] as Map<String, dynamic>?)?[teamKey(team)] as String?;
    return s?.split('|').map((c) => tone('#$c')).nonNulls.firstOrNull;
  }

  SportLook look(Game m) {
    if (told[m.name] case final l?) return l;
    final s = scores.of(m);
    return SportLook(one: _tone(m.home, m.sport) ?? s?.one, two: m.away.isEmpty ? null : _tone(m.away, m.sport) ?? s?.two);
  }

  /// A team's own colour, dark enough for white words; null for one that is nearly white or black.
  static int? tone(String? hex) {
    final n = hex == null || hex.length != 7 ? null : int.tryParse(hex.substring(1), radix: 16);
    if (n == null) return null;
    final r = n >> 16 & 255, g = n >> 8 & 255, b = n & 255, light = (r * 3 + g * 6 + b) ~/ 10;
    if (light > 205 || light < 14) return null;
    final k = light > 130 ? .5 : .75;
    return 0xFF000000 | (r * k).round() << 16 | (g * k).round() << 8 | (b * k).round();
  }

  /// What stands for a race, a fight night or a tournament: the name of an icon.
  static String symbol(String sport) => 'sport_${const {'American football': 'american', 'Baseball': 'baseball', 'Basketball': 'basketball', 'Cricket': 'cricket', 'Cycling': 'cycling', 'Fighting': 'fighting', 'Football': 'football', 'Golf': 'golf', 'Handball and volleyball': 'volleyball', 'Ice hockey': 'hockey', 'Racing': 'racing', 'Rugby': 'rugby', 'Tennis': 'tennis'}[sport] ?? 'any'}';
}

final sportArt = SportArt();
