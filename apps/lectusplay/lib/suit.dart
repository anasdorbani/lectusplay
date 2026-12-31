import 'dart:math';

/// Which size of the picture suits the line. Automatic goes down when the picture stops for loading, and up again once there has been plenty for a good while.
/// The TV app does the same with the same numbers (Fit.java), and both are tested with the same cases.
class Suit {
  /// The heights a server can bring a film down to, and the bits a second that go with them.
  static const high = [1080, 720, 480], most = [8000000, 4000000, 1500000];

  /// How long the picture may stand still, in milliseconds: in the middle, at the beginning, and when it did so a moment ago.
  static const _stop = 2500, _begin = 10000, _again = 500, _lately = 60000;
  static const _calm = 180000, _longest = 1800000, _ahead = 20000;

  bool auto = true;

  /// The height it is made in now; 0 for the film as it is.
  int now = 0;

  /// The film as it is does not open here, so that is no way up.
  bool broken = false;

  /// The server could not make it smaller, so that is no way down.
  bool stuck = false;
  int _since = -1, _stood = -1, _last = -_longest, _rose = -_longest, _wait = _calm;
  bool _fresh = false;

  static String name(int high) => high == 0 ? 'As it is' : high >= 1080 ? 'Full HD' : high >= 720 ? 'HD' : 'Small';
  static int bits(int high) { var b = 0; for (var i = 0; i < Suit.high.length; i++) { if (high > 0 && high <= Suit.high[i]) b = most[i]; } return b; }
  static String speed(int bits) => bits >= 9500000 ? '${(bits / 1e6).round()} Mbit/s' : '${(bits / 1e6).toStringAsFixed(1).replaceFirst(RegExp(r'\.0$'), '')} Mbit/s';

  /// Whether this size is of use for a film of that height and that many bits a second; 0 is not known.
  static bool helps(int size, int high, int bits) {
    if (high > 0 && size > high * 1.05) return false;
    final less = high == 0 || size < high * .95;
    return bits <= 0 ? less : bits > Suit.bits(size) * (less ? 1.1 : 1.5);
  }

  /// What the viewer picks.
  void pick(int high, {required bool auto}) { now = high; this.auto = auto; stuck = false; _since = _stood = -1; }

  /// Asked twice a second while a film plays; says the size that suits now, which is most often the one it has.
  /// [begins]: nothing has been shown since it was opened or wound. [speed]: what comes in at this moment. [line]: what the line gives when it is used. [ahead]: milliseconds that are here already. [high] and [bits]: of the film as it is.
  int look(int t, {required bool waits, bool begins = false, int speed = 0, int line = 0, int ahead = 0, required int high, required int bits}) {
    if (!auto || stuck) return now;
    if (_since < 0) _since = t;
    if (!waits) {
      if (_stood >= 0 && !_fresh) _last = t;
      _stood = -1;
      return _up(t, line, ahead, high, bits);
    }
    if (_stood < 0) { _stood = t; _fresh = begins; }
    // With nothing at all coming in, a smaller picture would not come either.
    if (speed <= 0 || t - _stood < (_fresh ? _begin : t - _last < _lately ? _again : _stop)) return now;
    var to = now;
    for (final h in Suit.high) { if ((now == 0 || h < now) && helps(h, high, bits)) { to = h; if (Suit.bits(h) * 1.3 <= speed) break; } }
    if (to == now) return now;
    if (t - _rose < _lately * 2) _wait = min(_longest, _wait * 2); // it went up too early
    _moved(t, to);
    return to;
  }

  int _up(int t, int line, int ahead, int high, int bits) {
    if (now == 0 || t - _since < _wait || ahead < _ahead) return now;
    var to = !broken && line > (bits > 0 ? bits : 20000000) * 1.6 ? 0 : now;
    for (final h in Suit.high) { if (to == now && h > now && helps(h, high, bits) && line > Suit.bits(h) * 1.6) to = h; }
    if (to == now) return now;
    _rose = t;
    _moved(t, to);
    return to;
  }

  void _moved(int t, int to) { now = to; _since = t; _stood = -1; }

  /// Why its server works on it, for people. [cause]: a sentence of the server, or ''. [who]: "Home" or "your server". [what]: "movie" or "episode".
  String why(String cause, String who, String what) {
    final begins = '${who[0].toUpperCase()}${who.substring(1)}';
    if (now > 0 && broken) return 'This device does not play the $what as it is, so $who converts it.';
    if (now > 0) return auto ? 'The connection is slow just now, so $who makes the $what smaller.' : '$begins makes the $what smaller, as you chose.';
    return '${cause.isEmpty ? 'This device does not play the $what as it is.' : cause} $begins converts it.';
  }
}
