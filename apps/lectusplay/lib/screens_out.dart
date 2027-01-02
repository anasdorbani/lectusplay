import 'dart:async';

import 'package:flutter/foundation.dart';

import 'home_sync.dart' show Homes, NoHome;
import 'thing.dart';

/// Another screen of the home: a Chromecast, a TV or a speaker.
class ScreenOut {
  ScreenOut.read(Map<dynamic, dynamic> j) : id = '${j['id']}', way = '${j['way']}', name = _name(j), model = '${j['model'] ?? ''}', soundOnly = j['sound_only'] == true, apple = j['apple'] == true, now = j['now'] is Map ? ScreenNow.read(j['now'] as Map) : null;
  static String _name(Map<dynamic, dynamic> j) => [for (final k in const ['name', 'model', 'maker']) if ('${j[k] ?? ''}'.trim().isNotEmpty) '${j[k]}'.trim()].firstOrNull ?? 'A screen';
  final String id, way, name, model;

  /// [apple]: plays only with Apple's own button.
  final bool soundOnly, apple;

  /// What plays there by Home.
  final ScreenNow? now;
  String get icon => soundOnly ? 'music' : switch (way) { 'chromecast' => 'cast', 'airplay' => 'airplay', _ => 'tv' };
  String get kind => soundOnly ? 'Only sound' : switch (way) { 'chromecast' => 'Chromecast', 'airplay' => 'AirPlay', _ => model == name ? '' : model };
}

/// One of what a screen has to play, and its subtitles as (name, language).
typedef ScreenItem = ({String id, String title, String line, int ms, String sort, List<String> words});

/// How it is over there, as Home says it.
class ScreenNow {
  ScreenNow.read(Map<dynamic, dynamic> j)
    : n = _n(j['n']), screen = '${j['screen'] ?? ''}', name = '${j['name'] ?? ''}', state = '${j['state'] ?? 'idle'}', away = j['away'] == true, hidden = j['hidden'] == true, muted = j['muted'] == true, who = '${j['who'] ?? ''}', why = '${j['why'] ?? ''}',
      volume = j['volume'] is num ? (j['volume'] as num).toDouble().clamp(0, 1).toDouble() : null, item = _n(j['item']), ms = _n(j['ms']), length = _n(j['length']), words = j['words'] is num ? _n(j['words']) : null,
      items = [for (final i in j['items'] as List? ?? const []) if (i is Map) (id: '${i['id'] ?? ''}', title: '${i['title'] ?? ''}', line: '${i['line'] ?? ''}', ms: _n(i['ms']), sort: '${i['sort'] ?? ''}', words: [for (final (k, w) in (i['words'] as List? ?? const []).indexed) if (w is Map) _word(w, k)])];
  static int _n(Object? v) => v is num && v.isFinite ? v.toInt().clamp(0, 1 << 50) : 0;
  static String _word(Map<dynamic, dynamic> w, int k) => [for (final x in const ['name', 'language']) if ('${w[x] ?? ''}'.isNotEmpty) '${w[x]}'].firstOrNull ?? 'Subtitles ${k + 1}';
  final int n, item, ms, length;
  final String screen, name, state, who, why;

  /// Null when it cannot be changed.
  final double? volume;

  /// The place in the subtitles of the item, null without.
  final int? words;
  final bool away, hidden, muted;
  final List<ScreenItem> items;
  final _since = Stopwatch()..start();

  ScreenItem? get one => item < items.length ? items[item] : null;
  bool get plays => state == 'playing';

  /// Something is there that can be stopped.
  bool get on => const {'loading', 'playing', 'paused'}.contains(state);
  bool get live => one?.sort == 'live';
  int get whole => length > 0 ? length : one?.ms ?? 0;

  /// The time goes by without news.
  Duration get at { final t = ms + (plays && !away ? _since.elapsedMilliseconds : 0); return Duration(milliseconds: whole > 0 && t > whole ? whole : t); }
}

/// The screens of the home, and the remote of one of them (docs/home.md, "Other screens"). Home plays there and writes down where somebody is; this only asks and tells.
class Screens extends ChangeNotifier {
  Screens(this.home, this.who);
  static final _all = Expando<Screens>();
  static Screens of(Object library, Homes home, String Function() who) => _all[library] ??= Screens(home, who);

  final Homes home;
  final String Function() who;
  List<ScreenOut> all = const [];
  bool looking = false;
  String problem = '';

  /// The screen this device is the remote of, and how it is there.
  String on = '';
  ScreenNow? now;

  /// What was sent there from this device, in the order of the items; empty for what somebody else began.
  List<Thing> things = const [];
  Thing? get thing => now != null && now!.item < things.length ? things[now!.item] : null;

  /// The page of the remote is open.
  final open = ValueNotifier(false);
  int _turn = 0;
  Timer? _again;
  bool _looks = false, _front = true;

  String _at(String path, [String more = '']) => '/v1/screens$path?${more.isEmpty ? '' : '$more&'}who=${Uri.encodeQueryComponent(who())}';

  /// Looks for them, and keeps looking while the list is open.
  void look() { if (_looks) return; _looks = true; looking = true; problem = ''; _ask(); }
  void rest() { _looks = false; _again?.cancel(); }

  /// Asks Home one time, for a watch. An open list asks by itself.
  Future<void> once() async {
    if (_looks) return;
    try { final j = await home.request('GET', _at('')) as Map; if (!_looks) { all = [for (final s in j['screens'] as List? ?? const []) if (s is Map) ScreenOut.read(s)].where((s) => !s.apple).toList(); notifyListeners(); } } catch (_) { /* then those known before */ }
  }
  Future<void> _ask() async {
    try {
      final j = await home.request('GET', _at('')) as Map;
      all = [for (final s in j['screens'] as List? ?? const []) if (s is Map) ScreenOut.read(s)].where((s) => !s.apple).toList();
      looking = j['looking'] == true; problem = '';
    } on NoHome catch (e) { looking = false; problem = e.words; } catch (_) { looking = false; }
    if (!_looks) return;
    notifyListeners();
    _again?.cancel();
    _again = Timer(Duration(seconds: looking ? 1 : 5), _ask);
  }

  /// Plays there; [items] are those of the calls, the one to begin with first. Throws a [NoHome] with words for people.
  Future<void> play(ScreenOut s, List<Map<String, Object>> items, {Duration from = Duration.zero, List<Thing> things = const []}) async {
    final j = await home.request('POST', _at('/${s.id}/play'), {'items': items, 'from': from.inMilliseconds});
    _take(s.id, ScreenNow.read(j is Map ? j : const {}), things);
  }

  /// Becomes the remote of one that plays already.
  void take(ScreenOut s) => _take(s.id, s.now, const []);
  void _take(String id, ScreenNow? n, List<Thing> l) { on = id; now = n; things = l; _turn++; notifyListeners(); _listen(); }
  void stir() => notifyListeners();
  void leave() { on = ''; now = null; things = const []; _turn++; notifyListeners(); }

  Future<void> tell(String what, [Object? to]) async {
    final id = on;
    if (id.isEmpty) return;
    final j = await home.request('POST', _at('/$id/tell'), {'do': what, 'to': ?to});
    if (id == on && j is Map && j['state'] != null) { now = ScreenNow.read(j); notifyListeners(); }
  }

  /// The app is in front, or no longer: what plays goes on by itself.
  void front(bool yes) { if (_front == yes) return; _front = yes; _turn++; if (yes) _listen(); }

  Future<void> _listen() async {
    final mine = _turn;
    bool here() => mine == _turn && _front && on.isNotEmpty;
    while (here()) {
      try {
        final j = await home.request('GET', _at('/$on/now', 'since=${now?.n ?? 0}'));
        if (!here()) return;
        final n = ScreenNow.read(j is Map ? j : const {});
        if (n.n != now?.n || n.state != now?.state) { now = n; notifyListeners(); }
        // Nothing comes any more; the page still says how it ended.
        if (!n.on && !open.value) return leave();
        if (!n.on) await Future<void>.delayed(const Duration(seconds: 1));
      } catch (e) {
        if (!here()) return;
        if (e is NoHome && const {'idle', 'screen'}.contains(e.code)) return leave();
        await Future<void>.delayed(const Duration(seconds: 3));
      }
    }
  }
}
