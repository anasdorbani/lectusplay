import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart' show AppLifecycleListener;

import 'data.dart' show Playing;
import 'engine.dart';
import 'sound.dart' show Cue;

/// What the system shows of what plays: on the lock screen, in the Control Center, on a watch.
@immutable
class Now {
  const Now(this.title, {this.by = '', this.album = '', this.picture = '', this.length = Duration.zero, this.live = false, this.film = false});
  Now.song(Cue c, Duration length) : this(c.song.name, by: c.song.artist, album: c.song.album, picture: c.picture, length: length);

  factory Now.of(Playing p, Duration length) {
    final ep = p.episode, i = p.item, c = p.channel;
    String first(List<String?> l) => l.firstWhere((s) => s != null && s.isNotEmpty, orElse: () => '') ?? '';
    return Now(first([ep?.name, i?.name, c?.name, p.title, 'LectusPlay']), film: true, live: p.live, length: p.live ? Duration.zero : length,
      by: ep == null ? '' : ['S${ep.season} E${ep.number}', if ((i?.name ?? '').isNotEmpty) i!.name].join(', '), picture: first([c?.picture, i?.poster, ep?.picture]));
  }

  final String title, by, album, picture;
  final Duration length;

  /// A channel has no end, and nothing to wind to. [film]: there is a picture, not only sound.
  final bool live, film;

  @override
  bool operator ==(Object other) => other is Now && other.title == title && other.by == by && other.album == album && other.picture == picture && other.length == length && other.live == live && other.film == film;
  @override
  int get hashCode => Object.hash(title, by, album, picture, length, live, film);
}

/// The one line to the system: the media keys, the buttons of a headset, and what is shown about what plays. Each system has its own, in lib/engines.
class SystemKeys {
  /// 'run' with true, false or null for the other way round; 'next'; 'previous'; 'seek' with a [Duration].
  void Function(String what, [Object? more])? pressed;
  void shows(Now n) {}
  void runs(bool on, Duration at, double pace) {}
  void gone() {}
}

/// The part of it that somebody who plays has. Music and films share the one line: it belongs to whoever began last, and goes back when that one ends.
class Keys {
  Keys({this.onRun, this.onNext, this.onPrevious, this.onSeek});

  /// Null: the other way round.
  void Function(bool? on)? onRun;
  VoidCallback? onNext, onPrevious;
  void Function(Duration to)? onSeek;

  /// The real one is plugged in here, in lib/main.dart.
  static SystemKeys Function() make = SystemKeys.new;
  static SystemKeys? _line;
  static SystemKeys get line => _line ??= make()..pressed = press;

  /// Who has something open; the last one has the line.
  static final _all = <Keys>[];
  static Keys? get front => _all.lastOrNull;

  static void press(String what, [Object? more]) {
    final k = front;
    switch (what) {
      case 'run': k?.onRun?.call(more as bool?);
      case 'next': k?.onNext?.call();
      case 'previous': k?.onPrevious?.call();
      case 'seek': if (more is Duration && !(k?._now?.live ?? true)) k?.onSeek?.call(more);
    }
  }

  @visibleForTesting
  static void reset() { _all.clear(); _line = null; }

  Now? _now;
  bool _on = false;
  Duration _at = Duration.zero;
  double _pace = 1;
  final _since = Stopwatch();
  bool get _first => identical(front, this);

  /// Where it must be by now, when nobody wound it.
  Duration get place => _at + (_on ? _since.elapsed * _pace : Duration.zero);

  void shows(Now n) { _now = n; _all..remove(this)..add(this); line.shows(n); }

  void runs(bool on, Duration at, double pace) {
    if (_now == null) return;
    _on = on; _at = at; _pace = pace; _since..reset()..start();
    // It was quiet while something else played, and goes on now.
    if (on && !_first) shows(_now!);
    if (_first) line.runs(on, at, pace);
  }

  void gone() {
    if (_now == null) return;
    final had = _first;
    _now = null; _on = false; _all.remove(this);
    if (!had) return;
    if (front case final k?) { line..shows(k._now!)..runs(k._on, k.place, k._pace); } else { line.gone(); }
  }
}

/// What a page does when a button is pressed while its picture plays; what it leaves out is done here.
class Hands {
  const Hands({this.toggle, this.step, this.seek});
  final VoidCallback? toggle;

  /// The next one, or the one before. False: there is none.
  final bool Function(int by)? step;
  final void Function(Duration to)? seek;
}

/// The buttons for what plays with a picture: films, episodes and channels, on whatever page they are seen.
class Buttons {
  Buttons._() {
    deck.addListener(_look);
    _look();
    // A film rests as soon as an iPhone is locked or shows another app, unless it is in the small window or on a TV. iOS may not draw it then, so the buttons are for others.
    if (defaultTargetPlatform == TargetPlatform.iOS && !kIsWeb) _life = AppLifecycleListener(onPause: () { final e = deck.engine; if (e != null && !e.floating && e.elsewhere.isEmpty) _rest(true); }, onResume: () => _rest(false));
  }
  AppLifecycleListener? _life;
  void _rest(bool on) { if (_resting != on) { _resting = on; _tell(); } }
  static Buttons? _one;
  static void start() => _one ??= Buttons._();

  @visibleForTesting
  static void stop() { _one?._close(); _one = null; _last = null; _hands.clear(); }

  static final _hands = <Hands>[];
  static void hold(Hands h) => _hands.add(h);
  static void let(Hands h) => _hands.remove(h);

  /// Some systems send one press twice: to the app, and to the window that is in front.
  static final _since = Stopwatch()..start();
  static (String, bool)? _last;
  static bool fresh(String what, {required bool window}) {
    final twice = _last == (what, !window) && _since.elapsedMilliseconds < 400;
    if (!twice) { _last = (what, window); _since.reset(); }
    return !twice;
  }

  /// How far it goes where there is no next one.
  static const _far = Duration(seconds: 10);

  void _run(bool? on) {
    final e = deck.engine;
    if (e == null || on == e.playing || !fresh('run', window: false)) return;
    if (_hands.lastOrNull?.toggle case final t?) { t(); } else { e.playing ? e.pause() : e.play(); }
  }

  void _step(int by) {
    final e = deck.engine;
    if (e == null || !fresh(by > 0 ? 'next' : 'previous', window: false) || (_hands.lastOrNull?.step?.call(by) ?? false) || (deck.playing?.live ?? true)) return;
    _seek(e.position + _far * by);
  }

  void _seek(Duration to) {
    final e = deck.engine;
    if (e == null) return;
    final d = to < Duration.zero ? Duration.zero : e.length > Duration.zero && to > e.length ? e.length : to;
    if (_hands.lastOrNull?.seek case final s?) { s(d); } else { e.seek(d); }
  }

  late final _keys = Keys(onRun: _run, onNext: () => _step(1), onPrevious: () => _step(-1), onSeek: _seek);
  Engine? _heard;
  Now? _shown;
  bool _on = false, _resting = false;
  double _pace = 1;

  void _look() {
    final e = deck.engine;
    if (!identical(e, _heard)) { _heard?.removeListener(_tell); _heard = e; e?.addListener(_tell); }
    _tell();
  }

  /// The player tells four times a second where it is; the system counts by itself and hears only what is new.
  void _tell() {
    final p = deck.playing, e = deck.engine;
    if (p == null || e == null || _resting) { if (_shown != null) { _shown = null; _keys.gone(); } return; }
    final n = Now.of(p, Duration(seconds: e.length.inSeconds)), fresh = n != _shown, on = e.playing && !e.ended, at = e.position, pace = p.live ? 1.0 : e.speed;
    if (fresh) { _shown = n; _keys.shows(n); }
    if (!fresh && on == _on && pace == _pace && (p.live || (at - _keys.place).abs() < const Duration(seconds: 2))) return;
    _on = on; _pace = pace;
    _keys.runs(on, at, pace);
  }

  void _close() { _life?.dispose(); deck.removeListener(_look); _heard?.removeListener(_tell); _keys.gone(); }
}
