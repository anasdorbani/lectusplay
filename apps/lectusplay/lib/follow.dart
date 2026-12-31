/// What a device does to stay with its room: apps/home/together/src/follow.rs in Dart, with the same examples (together.json).
/// All times are milliseconds; those with a date are by the clock of Home.
library;

import 'dart:math';

/// Where a room is, as Home says it. Another [step]: somebody moved in time, or it is another title.
class Place {
  const Place({this.at = 0, this.when = 0, this.runs = false, this.step = 0});
  final int at, when, step;
  final bool runs;
  int now(int now) => runs ? at + max(0, now - when) : at;
}

/// How it is with this device: [ms] where its player is, [loads] nothing to show or still on its way after a jump, [speeds] its player can go a little faster and slower,
/// [fixing] it does that now, [cost] how long it takes from a jump until it plays.
class Me {
  const Me({this.ms = 0, this.step = 0, this.plays = false, this.loads = false, this.speeds = false, this.fixing = false, this.cost = 1000});
  final int ms, step, cost;
  final bool plays, loads, speeds, fixing;
}

sealed class Do { const Do(); }
/// 100 is as fast as it is meant.
class Plays extends Do { const Plays(this.speed); final int speed; }
class Stands extends Do { const Stands(); }
/// Goes there, and plays when the room runs.
class Jumps extends Do { const Jumps(this.to); final int to; }
/// Nothing, until it has loaded.
class Waits extends Do { const Waits(); }

/// A few times a second. Nobody hears a twentieth more or less speed, a jump everybody sees.
Do follow(Place r, Me m, int now) {
  final to = r.now(now), cost = r.runs ? m.cost.clamp(0, 5000) : 0;
  if (m.step != r.step) return Jumps(to + cost);
  if (m.loads) return const Waits();
  // More than 0: it is ahead of the others.
  final d = m.ms - to;
  if (!r.runs || now < r.when) return d.abs() > 2000 ? Jumps(to) : const Stands();
  if (d > 5000 || d < (m.speeds ? -1000 : -2000)) return Jumps(to + cost);
  // Whoever is ahead and stands lets the others come.
  if (d > 1000 || !m.plays && d > 25) return const Stands();
  if (!m.speeds) return d > 500 ? const Stands() : const Plays(100);
  if (d.abs() <= (m.fixing ? 25 : 80)) return const Plays(100);
  // One in a hundred for each tenth of a second, at most five.
  final n = min((d.abs() + 99) ~/ 100, 5);
  return Plays(d > 0 ? 100 - n : 100 + n);
}

/// How far the clock of Home is ahead of the one here.
class HomeClock {
  final _heard = <({int got, int trip, int ahead})>[];

  /// [sent] and [got] by the clock here, [home] is what Home said.
  void heard(int sent, int home, int got) {
    if (got < sent) return;
    if (_heard.length >= 8) _heard.removeAt(0);
    final trip = got - sent;
    _heard.add((got: got, trip: trip, ahead: home - (sent + trip ~/ 2)));
  }

  /// The quickest answer of the last ten minutes is the best one.
  ({int got, int trip, int ahead})? get _best {
    ({int got, int trip, int ahead})? b;
    for (final h in _heard) { if (_heard.last.got - h.got < 600000 && (b == null || h.trip < b.trip)) b = h; }
    return b;
  }

  bool get knows => _heard.isNotEmpty;
  int get ahead => _best?.ahead ?? 0;

  /// There and back.
  int get trip => _best?.trip ?? 0;
}
