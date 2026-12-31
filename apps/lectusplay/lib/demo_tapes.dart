import 'demo_home.dart';
import 'tapes.dart';

/// A Home that records, for the sample app and the tests (lib/tapes.dart). The service "1" of the sample has the channels.
class DemoTapes {
  DemoTapes(this.home, this.now) {
    final a = home.answers, h = const Duration(hours: 1);
    Tapes.known = (_, c) => (sid, c.id);
    done = [
      tape('r3', 'Harbour Life', now.subtract(const Duration(minutes: 20)), state: 'now', bytes: 700000000),
      tape('r1', 'The Tide Report', now.subtract(h * 26), sub: 'Low water', item: '34088c9357d2c4ea0000000000000000', bytes: 3100000000),
      tape('r2', 'Night Ferry', now.subtract(h * 50), state: 'failed', words: 'The service gave no picture', mine: false),
    ];
    planned = [
      tape('p1', 'The Lighthouse Keeper', now.add(h * 5), state: '', will: 'lost', rule: 's1', more: {'head': 'Three at once', 'words': 'Your service allows two at a time.',
        'clash': {'wanted': 3, 'most': 2, 'others': ['p2'], 'again': [{'sid': sid, 'channel': 'c2', 'name': 'Harbour Two', 'start': now.add(h * 29).millisecondsSinceEpoch, 'stop': now.add(h * 30).millisecondsSinceEpoch}]}}),
      tape('p2', 'Boats of the North', now.add(h * 6), state: '', will: 'record', rule: 'o2'),
      tape('p3', 'Left alone', now.add(h * 7), state: '', will: 'skip'),
    ];
    a['GET /v1/recordings'] = (_) => {'recordings': done, 'planned': planned, 'series': series, 'needs': needs, 'space': {'used': 3800000000, 'limit': 500 << 30, 'free': 900 << 30, 'spare': 20 << 30}};
    a['POST /v1/recordings'] = (b) {
      final m = (b! as Map).cast<String, Object?>(), start = DateTime.fromMillisecondsSinceEpoch(m['start']! as int);
      final t = tape('n${planned.length}', '${m['title']}', start, state: '', will: 'record', rule: 'n', channel: '${m['channel']}');
      if (start.isAfter(now)) { planned.add(t); } else { done.insert(0, tape('d${done.length}', '${m['title']}', start, state: 'now', channel: '${m['channel']}')); }
      if (m['kind'] == 'series') series.add({...t, 'id': 'n', 'kind': 'series', 'only_new': true, 'any_channel': false, 'keep': 0});
      return {'id': 'n', 'planned': [t]};
    };
    a['POST /v1/recordings/take/p1'] = (b) { planned.first..['will'] = 'record'..['start'] = (b! as Map)['start']..remove('clash')..['words'] = ''; return const <String, Object>{}; };
    a['POST /v1/recordings/skip/p1'] = (_) { planned.first['will'] = 'skip'; return const <String, Object>{}; };
    a['POST /v1/recordings/skip/p2'] = (_) { planned[1]['will'] = 'skip'; return const <String, Object>{}; };
    a['POST /v1/recordings/stop/r3'] = (_) { done.firstWhere((t) => t['id'] == 'r3')['state'] = 'packing'; return const <String, Object>{}; };
    a['DELETE /v1/recordings/rule/o2'] = (_) { planned.removeWhere((t) => t['id'] == 'p2'); return const <String, Object>{}; };
    a['PUT /v1/recordings/r1'] = (_) => const <String, Object>{};
    a['DELETE /v1/recordings/r1'] = (_) { done.removeWhere((t) => t['id'] == 'r1'); return const <String, Object>{}; };
    a['PUT /v1/recordings/rule/s1'] = (b) { series.first.addAll((b! as Map).cast()); return const <String, Object>{}; };
    a['DELETE /v1/recordings/rule/s1'] = (_) { series.clear(); return const <String, Object>{}; };
    a['GET /v1/recordings/settings'] = (_) => settings;
    a['PUT /v1/recordings/settings'] = (b) { settings.addAll((b! as Map).cast()); return settings; };
    a['POST /v1/recordings/tuners'] = (_) => {'found': [{'id': 't', 'name': 'HDHomeRun FLEX', 'model': 'x', 'url': 'http://192.168.1.40/lineup.m3u', 'screens': 4, 'channels': ['a', 'b']}]};
  }
  final DemoHome home;
  final DateTime now;
  static const sid = '1';
  late List<Map<String, Object?>> done, planned;
  late final series = <Map<String, Object?>>[{...tape('s1', 'The Lighthouse Keeper', now.add(const Duration(hours: 5))), 'kind': 'series', 'only_new': true, 'any_channel': false, 'keep': 5, 'before': null, 'after': null}];
  List<Map<String, Object?>> needs = [];
  final settings = <String, Object?>{'folder': null, 'limit': 500, 'free': 20, 'before': 1, 'after': 5, 'adverts': true, 'screens': <String, Object>{}};

  static Map<String, Object?> tape(String id, String title, DateTime start, {String state = 'done', String will = '', String rule = '', String sub = '', String item = '', String words = '', String channel = 'c1', bool mine = true, int bytes = 0, Map<String, Object?> more = const {}}) => {
    'id': id, 'rule': rule, 'state': state, 'will': will, 'mine': mine, 'title': title, 'sub': sub, 'sid': sid, 'channel': channel, 'name': 'Harbour News', 'start': start.millisecondsSinceEpoch, 'stop': start.add(const Duration(hours: 1)).millisecondsSinceEpoch,
    'seconds': state == 'done' ? 3600 : 0, 'bytes': bytes, 'missing': 0, 'keep': false, 'item': item, 'words': words, ...more};
}
