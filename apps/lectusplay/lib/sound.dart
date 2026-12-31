import 'dart:async';
import 'dart:math';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart' show BuildContext;

import 'music.dart';

/// What the player of the system gets: an address, how loud, and what the lock screen says.
class Cue {
  const Cue(this.song, this.url, {this.picture = '', this.volume = 1});
  final Song song;
  final String url, picture;

  /// 0 to 1, so that all songs are about as loud.
  final double volume;
}

/// Why there is no sound: Home does not answer, the device has nothing to play sound with, or it is this one song.
enum Fault {
  home('LectusPlay Home does not answer.'), silent('This device has no sound output.'), song('This song cannot be read.');
  const Fault(this.words);
  final String words;
}

/// No address for a song. Home may have said why.
class NoSound implements Exception {
  const NoSound(this.why, [this.words = '']);
  final Fault why;
  final String words;
}

/// Plays sound without a page. It knows this song and the next few, so that nothing is silent between them, and goes on by itself.
///
/// It tells [Sound] what happens by the functions below; [Sound] sets them.
abstract class Sounder {
  /// The real one is plugged in here, in lib/main.dart.
  static Sounder Function() make = StillSounder.new;

  void Function(Duration at, Duration length)? onAt;
  void Function(bool on)? onRuns;

  /// It went on to the next one by itself.
  VoidCallback? onWent;
  VoidCallback? onEnded;

  /// This song does not come.
  void Function(Fault why)? onFailed;

  /// The buttons of the lock screen, of a headset and of a keyboard.
  VoidCallback? onNext, onPrevious;

  /// Plays the first of [cues] from [from]; the others come after it.
  Future<void> open(List<Cue> cues, Duration from, {required bool on});

  /// What comes after the one that plays is something else now.
  Future<void> follow(List<Cue> next);
  void run(bool on);
  void seek(Duration to);

  /// 1 is as it was recorded.
  void speed(double v) {}
  Future<void> stop();
}

/// Plays nothing, for tests and drawings.
class StillSounder extends Sounder {
  List<Cue> cues = const [];
  bool on = false;
  Duration at = Duration.zero;
  double pace = 1;
  int opened = 0;
  @override
  Future<void> open(List<Cue> cues, Duration from, {required bool on}) async { this.cues = cues; at = from; opened++; run(on); }
  @override
  Future<void> follow(List<Cue> next) async => cues = [...cues.take(1), ...next];
  @override
  void run(bool on) { this.on = on; onRuns?.call(on); }
  @override
  void seek(Duration to) { at = to; onAt?.call(to, cues.isEmpty ? Duration.zero : cues.first.song.length); }
  @override
  void speed(double v) => pace = v;
  @override
  Future<void> stop() async { cues = const []; run(false); }

  /// As if the song came to its end.
  void end() {
    if (cues.length > 1) { cues = cues.sublist(1); at = Duration.zero; onWent?.call(); } else { onEnded?.call(); }
  }
}

enum Again { off, all, one }

/// Where somebody is in a song, a chapter or an episode, for Home to keep.
class Heard {
  const Heard(this.song, this.at, this.length, {this.on = false, this.over = false});
  final Song song;
  final Duration at, length;

  /// It still plays; [over]: it was heard to its end.
  final bool on, over;
}

/// The one thing that sounds while people look around: the songs in their order, and where it is. It belongs to no page.
class Sound extends ChangeNotifier {
  Sound(this._tickets, {Random? dice, this._file, this._clock = DateTime.now}) : _dice = dice ?? Random();

  /// Asks Home for addresses.
  final Future<List<Ticket>> Function(List<Song> l) _tickets;
  final Random _dice;
  final DateTime Function() _clock;

  /// The address of a song that is on this device, or ''.
  final String Function(Song s)? _file;

  /// So many are ready behind the one that plays: with the screen off a phone may not let the app ask for a while.
  static const _ready = 4;

  /// Home's tickets are good for twelve hours after their last use; older ones are asked for anew.
  static const _good = Duration(hours: 10);

  Sounder? _player;
  List<Song> _songs = const [];

  /// The places in [_songs], in the order they are played.
  List<int> _order = const [];
  int _at = 0, _asked = 0, _failed = 0;

  /// The first of those that failed one after the other.
  int? _chosen;
  final _have = <String, (Ticket, DateTime)>{};
  static String _key(Song s) => '${s.id} ${s.file}';
  bool _album = false, _on = false, _waits = false;
  Timer? _sleep;
  Duration? _until;
  DateTime _told = DateTime(0);

  /// Hears where people are: every ten seconds, and when it rests, ends or makes way for another one. Set in lib/main.dart, for everything that sounds.
  void Function(Heard h)? tell;

  /// Why nothing may sound now, such as the end of the evening for a child; null when it may.
  String? Function()? over;
  bool _halts() {
    final why = over?.call();
    if (why == null) return false;
    if (_on) _player?.run(false);
    _asked++; _on = _waits = false; problem = why;
    notifyListeners();
    return true;
  }

  /// An audiobook or a podcast: next and previous of a headset go 30 seconds on and 15 back, and nothing is left out when a part does not come.
  bool long = false;

  /// 1 is as it was recorded.
  double pace = 1;

  /// What the small bar at the bottom opens; null is the page of the song that plays.
  void Function(BuildContext context)? page;

  Song? get song => _at < _order.length ? _songs[_order[_at]] : null;
  bool get playing => _on;

  /// Asked for, and not heard yet.
  bool get waiting => _waits;
  Duration position = Duration.zero, length = Duration.zero;
  Again again = Again.off;
  bool mixed = false;

  /// One plain sentence when nothing can be played.
  String? problem;

  /// All in their order, and which of them plays.
  List<Song> get queue => [for (final i in _order) _songs[i]];
  int get place => _at;
  bool get hasNext => _at + 1 < _order.length || again != Again.off;

  /// Plays [songs] beginning with number [from], and that one from [at]. [album]: they belong together, so the loudness between them stays as it was made.
  Future<void> play(List<Song> songs, {int from = 0, Duration at = Duration.zero, bool mix = false, bool album = false, bool long = false, double pace = 1, void Function(BuildContext context)? page}) async {
    if (songs.isEmpty) return;
    _tell();
    _songs = [...songs]; _album = album; mixed = mix; _failed = 0; _chosen = null; this.long = long; this.pace = pace; this.page = page; _until = null;
    _order = [for (var i = 0; i < songs.length; i++) i];
    _at = from.clamp(0, songs.length - 1);
    if (mix) { _shuffle(first: from > 0 ? _order[_at] : null); _at = 0; }
    await _open(at);
  }

  /// Another order for those that come; the one that plays goes on.
  void mix(bool on) {
    if (on == mixed || _order.isEmpty) return;
    final now = _order[_at];
    mixed = on;
    if (on) { _shuffle(first: now); _at = 0; } else { _order.sort(); _at = _order.indexOf(now); }
    _follow(); notifyListeners();
  }

  void _shuffle({int? first}) {
    _order.shuffle(_dice);
    if (first != null) { _order..remove(first)..insert(0, first); }
  }

  void repeat(Again a) { again = a; _follow(); notifyListeners(); }

  /// Right after this one, or at the very end.
  Future<void> add(List<Song> l, {bool next = false}) async {
    if (_order.isEmpty) return play(l);
    final from = _songs.length;
    _songs = [..._songs, ...l];
    _order.insertAll(next ? _at + 1 : _order.length, [for (var i = 0; i < l.length; i++) from + i]);
    _follow(); notifyListeners();
  }

  /// Takes one out of the queue; the one that plays makes way for the next.
  void remove(int place) {
    if (place < 0 || place >= _order.length) return;
    if (_order.length == 1) { unawaited(stop()); return; }
    final now = place == _at;
    _order.removeAt(place);
    if (place < _at) _at--;
    if (now) { if (_at >= _order.length) _at = 0; unawaited(_open(Duration.zero)); } else { _follow(); }
    notifyListeners();
  }

  void move(int from, int to) {
    if (from < 0 || from >= _order.length || to < 0 || to >= _order.length || from == to) return;
    final now = _order[_at];
    _order.insert(to, _order.removeAt(from));
    _at = _order.indexOf(now);
    _follow(); notifyListeners();
  }

  void goTo(int place) { if (place >= 0 && place < _order.length) { _tell(); _at = place; _failed = 0; _chosen = null; unawaited(_open(Duration.zero)); } }
  void next() {
    if (_at + 1 < _order.length) { goTo(_at + 1); } else if (again != Again.off) { goTo(0); }
  }

  /// In the first seconds the one before, later the beginning of this one.
  void previous() => position > const Duration(seconds: 4) || _at == 0 ? seek(Duration.zero) : goTo(_at - 1);
  void toggle() => run(!_on);
  void run(bool on) {
    if (song == null || on && _halts()) return;
    if (on && problem != null) { _failed = 0; _chosen = null; unawaited(_open(position)); return; }
    _player?.run(on);
  }

  void seek(Duration to) { position = to < Duration.zero ? Duration.zero : to; _player?.seek(position); notifyListeners(); }

  /// [seconds] on, or back when it is less than 0, within this one.
  void skip(int seconds) {
    final to = position + Duration(seconds: seconds);
    seek(length > Duration.zero && to > length ? length : to);
  }

  void speed(double v) { pace = v.clamp(.5, 3); _player?.speed(pace); notifyListeners(); }

  /// Silence after [after]; null takes it back.
  void sleep(Duration? after) {
    _sleep?.cancel(); _until = null;
    _sleep = after == null ? null : Timer(after, () { _sleep = null; run(false); notifyListeners(); });
    notifyListeners();
  }

  /// Silence when this one reaches [at], such as the end of a chapter.
  void sleepAt(Duration at) { _sleep?.cancel(); _sleep = null; _until = at; notifyListeners(); }
  bool get sleeps => _sleep != null || _until != null;

  void _tell({bool over = false}) {
    final s = song;
    if (s == null || _waits || !over && position == Duration.zero) return;
    _told = DateTime.now();
    tell?.call(Heard(s, over ? length : position, length, on: _on && !over, over: over));
  }

  void _moved(Duration at, Duration l) {
    position = at; _failed = 0; _chosen = null;
    if (l > Duration.zero) length = l;
    if (_waits && at > Duration.zero) _waits = false;
    if (_on && _halts()) return;
    if (_until case final u? when at >= u) { _until = null; run(false); }
    if (_on && DateTime.now().difference(_told) >= const Duration(seconds: 10)) _tell();
    notifyListeners();
  }

  Future<void> stop() async {
    _tell();
    _asked++; _sleep?.cancel(); _sleep = null; _until = null;
    _songs = const []; _order = const []; _at = 0; _on = _waits = false; position = length = Duration.zero; problem = null;
    notifyListeners();
    await _player?.stop();
  }

  // ---- the player

  /// Home's numbers lead to -18 LUFS. Ordinary songs of today are about here, and stay as they are; only louder ones are lowered to it.
  static const _usual = 4.0; // -14 LUFS

  /// A quiet song stays as it is: making it louder than it was recorded could distort it.
  static double loudness(Song s, {required bool album}) {
    final g = (album ? s.albumGain : null) ?? s.gain ?? s.albumGain;
    return g == null || g + _usual >= 0 ? 1 : pow(10, max(g + _usual, -40) / 20).toDouble();
  }

  /// Those after the one that plays, as many as are kept ready.
  List<Song> _coming() {
    if (again == Again.one) return [?song];
    final l = [for (var i = _at + 1; i < _order.length && i <= _at + _ready; i++) _songs[_order[i]]];
    if (again == Again.all) { for (var i = 0; l.length < _ready && i < _order.length; i++) { l.add(_songs[_order[i]]); } }
    return l;
  }

  Future<List<Cue>> _cues(List<Song> l) async {
    final here = {for (final s in l) if (_file?.call(s) case final f? when f.isNotEmpty) _key(s): f};
    final now = _clock(), missing = <String, Song>{for (final s in l) if (!here.containsKey(_key(s)) && switch (_have[_key(s)]) { final h? => now.difference(h.$2) > _good, _ => true }) _key(s): s};
    if (missing.isNotEmpty) {
      final t = await _tickets([...missing.values]);
      for (final (i, id) in missing.keys.indexed) { _have[id] = (t[i], now); }
    }
    final cues = [for (final s in l) if (here[_key(s)] case final f?) Cue(s, f, picture: s.cover, volume: loudness(s, album: _album)) else Cue(s, _have[_key(s)]!.$1.url, picture: _have[_key(s)]!.$1.picture, volume: loudness(s, album: _album))];
    final keep = {for (final s in [...l, ?song]) _key(s)};
    if (_have.length > 60) _have.removeWhere((k, _) => !keep.contains(k));
    return cues;
  }

  Sounder _made() => _player ??= Sounder.make()
    ..onAt = _moved
    ..onRuns = (on) { final was = _on; _on = on; if (was && !on) _tell(); notifyListeners(); }
    ..onWent = _went
    ..onEnded = () { _tell(over: true); _on = false; position = Duration.zero; notifyListeners(); }
    ..onFailed = _lost
    ..onNext = (() => long ? skip(30) : next())
    ..onPrevious = (() => long ? skip(-15) : previous());

  Future<void> _open(Duration from) async {
    final mine = ++_asked, s = song!;
    position = from; length = s.length; _waits = true; problem = null;
    if (_halts()) { _player?.run(false); return; }
    notifyListeners();
    try {
      final first = await _cues([s]);
      if (mine != _asked) return;
      _made().speed(pace);
      await _made().open(first, from, on: true);
      if (mine == _asked) await _follow();
    } catch (e) { if (kDebugMode) debugPrint('sound: $e'); if (mine == _asked) e is NoSound ? _lost(e.why, e.words) : _lost(Fault.song); }
  }

  /// Some songs came to this device, or went from it.
  void moved() { if (song != null) unawaited(_follow()); }

  /// Tells the player what comes. A mistake here is no news: it is tried again with the next song.
  Future<void> _follow() async {
    final mine = _asked, p = _player, l = _coming(), now = song;
    if (p == null) return;
    try {
      final cues = await _cues(l);
      // Something else was asked for meanwhile, and asks by itself.
      if (mine == _asked && identical(now, song) && listEquals(l, _coming())) await p.follow(cues);
    } catch (_) {}
  }

  void _went() {
    _waits = false; _tell(over: true);
    if (again != Again.one) _at = _at + 1 < _order.length ? _at + 1 : 0;
    position = Duration.zero; length = song?.length ?? Duration.zero;
    if (_until != null) { _until = null; run(false); }
    unawaited(_follow()); notifyListeners();
  }

  /// One song that cannot be read is left out. When the next ones fail as well, or for a reason that is the same for all, it stays with the one that was chosen, and says why.
  void _lost(Fault why, [String words = '']) {
    final s = song, had = s == null ? null : _have.remove(_key(s));
    // Its ticket may have ended before its time, as when the file or a limit is another one now.
    if (why == Fault.song && had != null && _clock().difference(had.$2) > const Duration(minutes: 1)) { unawaited(_open(position)); return; }
    _chosen ??= _at;
    if (++_failed < 3 && why == Fault.song && !long && _at + 1 < _order.length) { _at++; unawaited(_open(Duration.zero)); return; }
    _on = _waits = false;
    if (_at != _chosen && _chosen! < _order.length) { _at = _chosen!; position = Duration.zero; length = song!.length; }
    problem = words.isEmpty ? why.words : words;
    notifyListeners();
  }

  @override
  void dispose() { _sleep?.cancel(); super.dispose(); }
}

/// The one of the app; lib/main.dart gives it Home. Like [deck] for films.
Sound sound = Sound((_) async => throw const NoSound(Fault.home));
