import 'dart:async';
import 'dart:convert';

import 'demo_home.dart';

/// Other screens and one room, as a Home would tell of them, for the sample app and the tests (lib/screens_out.dart, lib/together.dart). Whoever is asked is there at once. All names are invented or free.
class DemoOthers {
  DemoOthers(this.home, this.who, {int Function()? now}) : now = now ?? (() => DateTime.now().millisecondsSinceEpoch) { home.others = answer; }
  final DemoHome home;

  /// Three people: this one, and two others.
  final List<String> who;
  final int Function() now;
  late final screens = <Map<String, Object?>>[
    {'id': 'tv', 'way': 'dlna', 'name': 'Living room', 'maker': 'Umber', 'model': 'Umber Q7', 'sound_only': false, 'apple': false, 'now': null},
    {'id': 'bed', 'way': 'dlna', 'name': 'Bedroom', 'maker': 'Umber', 'model': '', 'sound_only': false, 'apple': false,
      'now': {'state': 'playing', 'who': who.last, 'item': 0, 'ms': 1000, 'items': [{'id': 'x', 'title': 'The General', 'line': '1926', 'ms': 4500000, 'sort': 'film'}]}},
    {'id': 'kitchen', 'way': 'chromecast', 'name': 'Kitchen', 'maker': '', 'model': 'Chromecast', 'sound_only': false, 'apple': false, 'now': null},
    {'id': 'study', 'way': 'airplay', 'name': 'Study', 'maker': '', 'model': '', 'sound_only': false, 'apple': true, 'now': null},
    {'id': 'bath', 'way': 'dlna', 'name': 'Speaker in the bath', 'maker': '', 'model': '', 'sound_only': true, 'apple': false, 'now': null},
  ];
  Map<String, Object?>? plays, room;
  List<Map<String, Object?>> asks = [];
  int _mark = 0, _n = 0, _since = 0;
  var _news = Completer<void>();

  /// What was asked for, with what was sent.
  final told = <(String, Object?)>[];

  /// Something is new, and whoever waits hears it.
  void push() { _mark++; _n++; final c = _news; _news = Completer(); c.complete(); }
  Object _view() => {'mark': _mark, 'now': now(), 'room': room, 'asks': asks};
  Object _there() => {...?plays, 'n': _n};

  Future<Object?> answer(String method, Uri at, Object? body) async {
    final p = at.pathSegments, b = body is Map ? jsonDecode(jsonEncode(body)) as Map : const <String, Object?>{};
    if (method == 'POST') told.add((at.path, b));
    home.fail();
    if (p.last == 'now' && p[1] == 'together') return {'now': now()};
    if (p[1] == 'screens') {
      if (p.length == 2) return {'screens': screens, 'looking': false};
      if (p.last == 'play') _play(p[2], b);
      if (p.last == 'tell') _tell(b['do'], b['to']);
      if (method == 'GET' && at.queryParameters['since'] == '$_n') await _news.future;
      return _there();
    }
    if (method == 'GET') { if (at.queryParameters['mark'] == '$_mark') await _news.future; return _view(); }
    if (p.length > 2 && p.last == 'am') return _view();
    if (p.length == 2) { room = one(b['title'] as Map, at: b['at'] as int, people: [who.first, for (final w in b['ask'] as List) '$w']); } else { _change(p.last, b); }
    _mark++;
    return _view();
  }

  void _play(String id, Map<dynamic, dynamic> b) {
    _since = now(); _n++;
    plays = {'screen': id, 'name': screens.firstWhere((s) => s['id'] == id)['name'], 'state': 'playing', 'volume': .45, 'who': who.first, 'item': 0, 'ms': b['from'], 'length': 8940000, 'words': null, 'items': [
      for (final i in b['items'] as List) {'id': (i as Map)['item'] ?? i['id'], 'title': 'Metropolis', 'line': '1927', 'ms': 8940000, 'sort': 'film', 'words': [{'name': 'English', 'language': 'eng'}]},
    ]};
  }

  void _tell(Object? what, Object? to) {
    final p = plays;
    if (p == null) return;
    if (p['state'] == 'playing') p['ms'] = (p['ms'] as int? ?? 0) + now() - _since;
    _since = now(); _n++;
    switch (what) {
      case 'pause': p['state'] = 'paused';
      case 'go': p['state'] = 'playing';
      case 'to': p['ms'] = to;
      case 'item': p['item'] = to; p['ms'] = 0;
      case 'volume' || 'words': p['$what'] = to;
      case 'stop': p['state'] = 'ended';
    }
  }

  void _change(String what, Map<dynamic, dynamic> b) {
    final r = room, when = now();
    if (what == 'in' && asks.isNotEmpty) room = one(asks.first['title']! as Map);
    if (what == 'in' || what == 'no') asks = [];
    if (r == null) return;
    room = switch (what) {
      'pause' => {...r, 'want': false, 'runs': false, 'at': b['at']},
      'go' => {...r, 'want': true, 'runs': true, 'when': when},
      'to' => {...r, 'at': b['at'], 'when': when, 'step': (r['step']! as int) + 1},
      'title' => {...r, 'title': b['title'], 'at': b['at'], 'when': when, 'step': (r['step']! as int) + 1},
      'ask' => {...r, 'asked': b['ask']},
      'out' => null,
      _ => r,
    };
  }

  /// A room as Home tells of it; who is in [waits] still loads.
  Map<String, Object?> one(Map<dynamic, dynamic> title, {int at = 0, bool runs = true, List<String> waits = const [], List<String>? people}) => {
    'id': 'r1', 'title': title, 'want': true, 'at': at, 'when': now(), 'runs': runs, 'step': 1, 'waits': waits, 'asked': const <String>[], 'said': {'n': 1, 'who': who.first, 'what': 'in'},
    'people': [for (final (i, w) in (people ?? who).indexed) {'who': w, 'device': 'd$i', 'name': const ['Living room', 'Phone', 'Tablet'][i % 3], 'is': waits.contains(w) ? 'loading' : 'in'}],
  };
}
