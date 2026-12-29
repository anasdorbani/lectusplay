import 'package:flutter/foundation.dart';

/// One step of an update: how much came, and how much there was the last time.
class Stage {
  Stage(this.name, this.icon, this.share, this.had);
  final String name, icon;
  final int share, had;
  int count = 0;
  bool running = false, done = false, failed = false;
  String why = '';

  /// 0 to 1, or null when nobody can tell.
  double? get part => done || failed ? 1 : !running ? 0 : count > 0 && had > 0 ? (count / had).clamp(0, .97).toDouble() : null;
}

class Run {
  Run(this.name, this.stages, this.began);
  final String name;
  final List<Stage> stages;
  final DateTime began;
  DateTime? ended;
  bool get over => ended != null;
  double get part => stages.fold(0.0, (a, s) => a + s.share * (s.part ?? 0)) / 100;
  Stage? get now => stages.where((s) => s.running && !s.done).lastOrNull;
  Stage? get wrong => over || stages.first.failed ? stages.where((s) => s.failed).firstOrNull : null;
}

/// What is being fetched from the services right now, for the loading mark of the menu. The library tells it, whoever began the update.
class Loading extends ChangeNotifier {
  static final one = Loading();
  final runs = <int, Run>{};

  Run? get _last => runs.values.isEmpty ? null : runs.values.reduce((a, b) => a.over && (!b.over || b.began.isAfter(a.began)) ? b : a);
  Run? get run => _last;
  bool get busy => runs.values.any((r) => !r.over);
  Run? get wrong => busy ? null : runs.values.where((r) => r.wrong != null).firstOrNull;

  /// It ended a moment ago.
  bool get fresh { final e = busy ? null : run?.ended; return e != null && DateTime.now().difference(e).inSeconds < 12; }

  void begin(int id, String name, {List<int> had = const [0, 0, 0, 0, 0]}) {
    const l = [('Sign in', 'key', 3), ('Channels', 'tv', 14), ('Movies', 'film', 43), ('Shows', 'shows', 22), ('TV guide', 'calendar', 18)];
    runs[id] = Run(name, [for (final (i, (n, icon, share)) in l.indexed) Stage(n, icon, share, had[i])], DateTime.now());
    notifyListeners();
  }

  void step(int id, int at, {int count = 0, bool done = false, bool failed = false, String why = ''}) {
    final r = runs[id];
    if (r == null || r.over) return;
    for (final s in r.stages.take(at)) { s.running = false; if (!s.failed) s.done = true; }
    final s = r.stages[at]..running = !done..done = done;
    if (count > 0) s.count = count;
    s..failed = failed..why = why;
    notifyListeners();
  }

  void end(int id) {
    final r = runs[id];
    if (r == null || r.over) return;
    r.ended = DateTime.now();
    notifyListeners();
  }
}
