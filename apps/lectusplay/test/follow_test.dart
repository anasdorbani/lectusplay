import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/follow.dart';

void main() {
  test('it follows a room as Home means it', () {
    final l = (jsonDecode(File('${Platform.environment['LECTUSPLAY_ROOT'] ?? '../..'}/apps/home/together/tests/together.json').readAsStringSync()) as Map)['follow'] as List;
    expect(l.length, greaterThan(20));
    for (final x in l) {
      final r = x['room'], m = x['me'];
      final d = follow(Place(at: r['at'], when: r['when'], runs: r['runs'], step: r['step']), Me(ms: m['ms'], step: m['step'], plays: m['plays'], loads: m['loads'], speeds: m['speeds'], fixing: m['fixing'], cost: m['cost']), x['now']);
      expect(switch (d) { Plays(:final speed) => ['play', speed], Stands() => ['stand'], Jumps(:final to) => ['jump', to], Waits() => ['wait'] }, x['do'] is List ? x['do'] : [x['do']], reason: '${x['name']}');
    }
  });

  test('the quickest answer sets the clock', () {
    final c = HomeClock();
    expect((c.knows, c.ahead, c.trip), (false, 0, 0));
    c.heard(1000, 3601500, 2000);
    expect((c.ahead, c.trip), (3600000, 1000));
    c..heard(3000, 3603020, 3040)..heard(4000, 3604010, 5000);
    expect((c.ahead, c.trip), (3600000, 40));
    c.heard(5000, 0, 4000);
    for (var i = 0; i < 20; i++) { c.heard(1000000 + i, 7 + 1000050 + i, 1000100 + i); }
    expect(c.ahead, 7, reason: 'what is old does not count');
  });
}
