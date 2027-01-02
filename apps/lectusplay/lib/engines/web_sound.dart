import 'dart:async';
import 'dart:js_interop';

import 'package:web/web.dart' as web;

import '../keys.dart';
import '../sound.dart';

/// The browser's own <audio>, two of them: while one plays, the next song loads in the other. Between two songs there can be a very short silence, as browsers offer no more.
class WebSounder extends Sounder {
  WebSounder() {
    for (final a in [_now, _next]) {
      a.preload = 'auto';
      void on(String what, void Function() f) => a.addEventListener(what, ((web.Event _) { if (identical(a, _now) && _cues.isNotEmpty) f(); }).toJS);
      on('timeupdate', _tell);
      on('durationchange', _tell);
      on('playing', () { _heard = true; _on = true; onRuns?.call(true); _state(); });
      on('pause', () { if (_now.ended) return; _on = false; onRuns?.call(false); _state(); });
      on('ended', _ended);
      on('error', () { if (_now.src.isNotEmpty) onFailed?.call(_now.error?.code == web.MediaError.MEDIA_ERR_NETWORK ? Fault.home : Fault.song); });
    }
  }
  static void start() => Sounder.make = WebSounder.new;

  /// What the browser shows, also outside its window, and its media keys.
  late final _keys = Keys(onRun: (on) => run(on ?? !_on), onNext: () => onNext?.call(), onPrevious: () => onPrevious?.call(), onSeek: seek);

  web.HTMLAudioElement _now = web.HTMLAudioElement(), _next = web.HTMLAudioElement();
  List<Cue> _cues = const [];
  bool _on = false, _heard = false;
  double _pace = 1;

  Duration get _length => _now.duration.isFinite ? Duration(milliseconds: (_now.duration * 1000).round()) : _cues.first.song.length;
  void _tell() { onAt?.call(Duration(milliseconds: (_now.currentTime * 1000).round()), _length); }

  void _load(web.HTMLAudioElement a, Cue c) { a..src = c.url..volume = c.volume..playbackRate = _pace; }
  void _empty(web.HTMLAudioElement a) { a..pause()..removeAttribute('src')..load(); }

  void _play() => _now.play().toDart.then((_) {}, onError: (Object _) {
    // Most browsers are silent until somebody pressed something on the page.
    if (_cues.isNotEmpty && !_heard && _now.error == null) { _on = false; onRuns?.call(false); }
  });

  @override
  Future<void> open(List<Cue> cues, Duration from, {required bool on}) async {
    _cues = [...cues]; _heard = false; _on = on;
    _load(_now, cues.first);
    if (from > Duration.zero) _now.currentTime = from.inMilliseconds / 1000;
    if (on) _play();
    onRuns?.call(on);
    _names();
    _ready();
  }

  void _ready() {
    if (_cues.length < 2) { _empty(_next); return; }
    if (_next.src != Uri.base.resolve(_cues[1].url).toString()) { _load(_next, _cues[1]); } else { _next.volume = _cues[1].volume; }
  }

  void _ended() {
    if (_cues.length < 2) { _on = false; onEnded?.call(); return; }
    final was = _now;
    _now = _next; _next = was;
    _cues = _cues.sublist(1); _heard = false;
    _play();
    _names();
    onWent?.call();
    _ready();
  }

  @override
  Future<void> follow(List<Cue> next) async { if (_cues.isEmpty) return; _cues = [_cues.first, ...next]; _ready(); }
  @override
  void run(bool on) { if (_cues.isEmpty) return; if (on) { _play(); } else { _now.pause(); } }
  @override
  void seek(Duration to) { if (_cues.isEmpty) return; _now.currentTime = to.inMilliseconds / 1000; _state(); }
  @override
  void speed(double v) { _pace = v; for (final a in [_now, _next]) { a..defaultPlaybackRate = v..playbackRate = v; } }
  @override
  Future<void> stop() async { _cues = const []; _on = false; _empty(_now); _empty(_next); _keys.gone(); }

  void _names() { _keys.shows(Now.song(_cues.first, _length)); _state(); }
  void _state() { if (_cues.isNotEmpty) _keys.runs(_on, Duration(milliseconds: (_now.currentTime * 1000).round()), _pace); }
}
