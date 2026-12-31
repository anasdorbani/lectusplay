part of 'real.dart';

/// Tells LectusPlay Home what plays here, for the admins' "who watches now" and for programs that switch the lights (docs/home.md, "Looking after it"):
/// when it begins, every half minute, when it pauses or goes on, and when it ends. Home forgets by itself whoever says nothing for two minutes.
class Telling {
  Telling(this._r, this._say) { deck.addListener(_look); }
  final Library _r;

  /// Sends it. False when this Home does not know the call; then it is not asked again.
  final Future<bool> Function(Map<String, Object?> what) _say;
  static const every = Duration(seconds: 30);

  Playing? _now;
  Timer? _tick;
  String _who = '';
  bool _begun = false, _paused = false, _deaf = false;
  final _since = Stopwatch();
  Future<void> _line = Future.value();

  void _look() {
    final p = deck.playing, next = p == null || _deaf || p.item == null && !(p.live && p.channel != null) ? null : p;
    if (identical(next, _now)) return;
    // The same in another size is no new start.
    if (next != null && _now != null && _key(next) == _key(_now!)) { _now = next; return; }
    _end();
    _now = next;
    if (next != null) { _who = _r.me.id; _tick = Timer.periodic(const Duration(seconds: 1), (_) => _see()); }
  }
  static String _key(Playing p) => '${p.item?.id} ${p.episode?.id} ${p.channel?.id}';

  void _see() {
    final e = deck.engine;
    if (e == null || !deck.ready || _now == null) return;
    if (!_begun) { if (!e.playing || e.waiting) return; _begun = true; } else if (_paused == !e.playing && _since.elapsed < every) { return; }
    _paused = !e.playing;
    _since..reset()..start();
    _send(_of(_now!, e));
  }

  Map<String, Object?> _of(Playing p, Engine e) => {
    'who': _who, 'name': p.live ? p.channel!.name : p.item!.name, 'live': p.live, 'paused': _paused, 'way': p.more?.converted ?? false ? 'converted' : 'direct',
    if (p.episode case final x?) ...{'season': x.season, 'episode': x.number, 'sub': x.name},
    if (!p.live) ...{'at': e.position.inSeconds, 'length': e.length.inSeconds},
  };

  void _end() {
    _tick?.cancel(); _tick = null;
    if (_begun) _send(const {});
    _begun = _paused = false;
  }

  // One after the other, or an end could come before what it ends. It plays all the same without Home.
  void _send(Map<String, Object?> what) => _line = _line.then((_) async { if (!_deaf && !await _say(what)) _deaf = true; }).catchError((_) {});

  void stop() { deck.removeListener(_look); _end(); _now = null; }
}

/// Over Home, when this device has joined one.
Telling _tellHome(Real r) => Telling(r, (what) async {
  if (!r._home.joined || r.looking) return true;
  try { await r._home.request('POST', '/v1/playing', what); return true; } on NoHome catch (e) { return e.code != 'path'; }
});
