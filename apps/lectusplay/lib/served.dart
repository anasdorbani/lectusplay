import 'dart:async';

import 'data.dart';
import 'engine.dart';

/// Tells a media server what plays from it: when it starts, every ten seconds, at each pause, and when it ends.
/// It listens to the [deck], so no page has to think of it.
class Served {
  Served(this.tell);

  /// 0 starts, 1 goes on, 2 ends. The place is in ms.
  final Future<void> Function(Object session, int what, int ms, bool paused) tell;
  static const every = Duration(seconds: 10);

  Playing? _now;
  Duration _at = Duration.zero;
  bool _begun = false, _paused = false, _hears = false;
  Timer? _tick;
  final _since = Stopwatch();
  Future<void> _line = Future.value();

  /// Done when the server has heard everything so far.
  Future<void> get settled => _line;

  void watch() {
    if (_hears) return;
    _hears = true;
    deck.addListener(_look);
  }

  void _look() {
    final p = deck.playing, next = p?.more?.session == null ? null : p;
    // The same stream, opened again after a break, is the same session.
    if (identical(next?.more?.session, _now?.more?.session)) { _now = next; return; }
    _end();
    _now = next;
    if (next == null) return;
    _at = next.from;
    _tick = Timer.periodic(const Duration(milliseconds: 500), (_) => _see());
  }

  void _see() {
    final e = deck.engine;
    if (e == null || !deck.ready || _now == null) return;
    if (e.position > Duration.zero || _begun) _at = e.position;
    if (!_begun) {
      if (!e.playing || e.waiting) return;
      _begun = true; _paused = false;
      _since..reset()..start();
      return _say(0);
    }
    final paused = !e.playing;
    if (paused == _paused && (paused || _since.elapsed < every)) return;
    _paused = paused;
    _since.reset();
    _say(1);
  }

  void _end() {
    _tick?.cancel(); _tick = null;
    // What never began has no place: the server keeps the one it had.
    if (_now != null && _begun) _say(2);
    _begun = _paused = false;
  }

  void _say(int what) {
    final s = _now!, at = _at.inMilliseconds, paused = _paused;
    if (!s.more!.tell) return;
    _line = _line.then((_) => tell(s.more!.session!, what, at, paused)).catchError((_) {}); // it plays all the same
  }

  void stop() { if (_hears) deck.removeListener(_look); _hears = false; _end(); _now = null; }
}
