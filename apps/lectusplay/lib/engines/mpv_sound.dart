import 'dart:async';
import 'dart:io';
import 'dart:math';

import 'package:media_kit/media_kit.dart' show MPVLogLevel, NativePlayer, Player, PlayerConfiguration, PlayerLog;

import '../keys.dart';
import '../sound.dart';

/// Computers, iPhone and iPad: a libmpv of its own, without a picture. It gets the songs as a list, opens the next one early and goes on without a gap.
class MpvSounder extends Sounder {
  MpvSounder() { _ready = _prepare(); _ready.ignore(); }
  static void start() => Sounder.make = MpvSounder.new;

  final _player = Player(configuration: const PlayerConfiguration(title: 'LectusPlay', logLevel: MPVLogLevel.error, bufferSize: 32 << 20));
  NativePlayer get _mpv => _player.platform! as NativePlayer;
  late final Future<void> _ready;

  /// The lock screen, the media keys: each system has its own.
  late final _keys = Keys(onRun: (on) => run(on ?? !_on), onNext: () => onNext?.call(), onPrevious: () => onPrevious?.call(), onSeek: seek);

  /// What mpv has in its list, and which of them plays.
  List<Cue> _cues = const [];
  int _at = 0, _load = 0;
  bool _loaded = false, _on = false, _heard = false, _over = false;
  Duration _place = Duration.zero, _long = Duration.zero;
  double _pace = 1;

  /// Where the song that was just asked for begins.
  Duration? _from;

  /// Another place was asked for before the song was there.
  Duration? _wish;
  final _since = Stopwatch()..start();

  /// What mpv said last about something that went wrong.
  Fault _why = Fault.song;
  static final _line = RegExp('connection|timed out|unreachable|resolve', caseSensitive: false);
  void _said(PlayerLog l) {
    if (l.prefix.startsWith('ao') || l.text.contains('audio device') || l.text.contains('audio output')) { _why = Fault.silent; } else if (_line.hasMatch(l.text)) { _why = Fault.home; }
  }

  Future<void> _prepare() async {
    _player.stream.log.listen(_said);
    for (final (k, v) in [
      ('vid', 'no'), ('audio-display', 'no'), ('sid', 'no'), ('gapless-audio', 'yes'), ('prefetch-playlist', 'yes'), ('cache', 'yes'), ('cache-on-disk', 'no'), ('demuxer-readahead-secs', '60'), ('network-timeout', '15'), ('ytdl', 'no'),
      // On Windows mpv itself talks to the keys and the panel of the system. The names go to it with each song.
      if (Platform.isWindows) ('media-controls', 'yes'),
    ]) { try { await _mpv.setProperty(k, v); } catch (_) {} }
    if (Platform.isWindows) { for (final (k, c) in [('PLAYPAUSE', 'cycle pause'), ('PLAY', 'set pause no'), ('PLAYONLY', 'set pause no'), ('PAUSEONLY', 'set pause yes'), ('STOP', 'set pause yes'), ('NEXT', 'set $_key next'), ('PREV', 'set $_key previous')]) { try { await _mpv.command(['keybind', k, c]); } catch (_) {} } }
    if (Platform.isWindows) await _mpv.observeProperty(_key, (v) async { if (v.contains('next')) { _heardKey(onNext); } else if (v.contains('previous')) { _heardKey(onPrevious); } });
    await _mpv.observeProperty('time-pos', (v) async { if (double.tryParse(v) case final s?) _moved(s); });
    await _mpv.observeProperty('duration', (v) async { if (double.tryParse(v) case final s?) _long = _time(s); });
    await _mpv.observeProperty('playlist-playing-pos', (v) async { if (int.tryParse(v) case final n?) _turned(n); });
    await _mpv.observeProperty('pause', (v) async => _runs(v == 'no'));
    await _mpv.observeProperty('eof-reached', (v) async { if (v == 'yes' && _cues.isNotEmpty && _at == _cues.length - 1) { _over = true; _keys.runs(false, _place, _pace); onEnded?.call(); } });
    await _mpv.observeProperty('idle-active', (v) async { if (v == 'yes') unawaited(_fell()); });
  }

  /// Only the app knows the whole queue, so these two keys are for it: mpv leaves a word here.
  static const _key = 'user-data/lectus';
  void _heardKey(void Function()? what) { unawaited(_mpv.setProperty(_key, '')); what?.call(); }

  static Duration _time(double s) => Duration(microseconds: (max(0, s) * 1e6).round());

  /// mpv has nothing to play. It also says so at the start and between two lists, so it is asked again a moment later.
  Future<void> _fell() async {
    final mine = _load;
    if (!_loaded) return;
    await Future<void>.delayed(const Duration(milliseconds: 60));
    if (mine != _load || !_loaded || _cues.isEmpty || await _mpv.getProperty('idle-active') != 'yes' || mine != _load) return;
    _cues = const []; _loaded = false;
    onFailed?.call(_why);
  }

  void _moved(double s) {
    if (_cues.isEmpty) return;
    // Right after another song was asked for, the last word about the old one may still come.
    if (_from case final f?) { if ((_time(s) - f).abs() > const Duration(seconds: 1) && _since.elapsedMilliseconds < 3000) return; _from = null; }
    if (_wish case final w?) { _wish = null; seek(w); return; }
    _place = _time(s);
    if (s > 0) _heard = true;
    onAt?.call(_place, _long);
  }

  void _runs(bool on) {
    if (_cues.isEmpty || on == _on) return;
    _on = on;
    _keys.runs(on, _place, _pace);
    if (!_over) onRuns?.call(on);
  }

  void _turned(int n) {
    if (_cues.isEmpty || n < 0 || n == _at || n >= _cues.length) return;
    final heard = _heard;
    _heard = false; _place = Duration.zero;
    // One that made no sound was broken: mpv went over it.
    if (!heard) { onFailed?.call(_why); return; }
    _at = n;
    _keys.shows(Now.song(_cues[n], _long));
    onWent?.call();
  }

  /// The options of one song: how loud it is, what it is called for the system, and where it begins.
  static String _of(Cue c, [Duration from = Duration.zero]) => [
    if (c.volume < 1) 'volume-gain=${(20 * log(max(c.volume, .0001)) / ln10).toStringAsFixed(2)}',
    if (from > Duration.zero) 'start=${(from.inMilliseconds / 1000).toStringAsFixed(3)}',
    if (Platform.isWindows) 'force-media-title=${_quoted([c.song.artist, c.song.name].where((s) => s.isNotEmpty).join(' - '))}',
  ].join(',');

  /// mpv takes any text when its length in bytes stands before it.
  static String _quoted(String s) { final n = s.runes.fold(0, (a, r) => a + (r < 0x80 ? 1 : r < 0x800 ? 2 : r < 0x10000 ? 3 : 4)); return '%$n%$s'; }

  @override
  Future<void> open(List<Cue> cues, Duration from, {required bool on}) async {
    await _ready;
    _load++; _loaded = false; _why = Fault.song;
    _cues = [...cues]; _at = 0; _heard = _over = false; _place = _from = from; _wish = null; _since.reset(); _long = cues.first.song.length;
    await _mpv.setProperty('speed', '$_pace');
    await _mpv.setProperty('pause', on ? 'no' : 'yes');
    _loaded = true;
    await _mpv.command(['loadfile', cues.first.url, 'replace', '-1', _of(cues.first, from)]);
    for (final c in cues.skip(1)) { await _mpv.command(['loadfile', c.url, 'append', '-1', _of(c)]); }
    _on = on;
    onRuns?.call(on);
    _keys.shows(Now.song(cues.first, _long)); _keys.runs(on, from, _pace);
  }

  @override
  Future<void> follow(List<Cue> next) async {
    await _ready;
    if (_cues.isEmpty) return;
    final had = _cues.sublist(_at + 1);
    var same = 0;
    while (same < had.length && same < next.length && had[same].url == next[same].url && had[same].volume == next[same].volume) { same++; }
    final keep = _at + 1 + same, gone = _cues.length - keep;
    _cues = [..._cues.take(keep), ...next.skip(same)];
    for (var i = 0; i < gone; i++) { await _mpv.command(['playlist-remove', '${keep + gone - 1 - i}']); }
    for (final c in next.skip(same)) { await _mpv.command(['loadfile', c.url, 'append', '-1', _of(c)]); }
  }

  @override
  void run(bool on) {
    if (_cues.isEmpty) return;
    unawaited(() async {
      await _ready;
      if (on && _over) { _over = false; await _mpv.command(['seek', '0', 'absolute']); }
      await _mpv.setProperty('pause', on ? 'no' : 'yes');
    }());
  }

  @override
  void seek(Duration to) {
    if (_cues.isEmpty) return;
    _place = to;
    if (_from != null) { _wish = to; return; }
    _over = false;
    unawaited(_ready.then((_) => _mpv.command(['seek', (to.inMilliseconds / 1000).toStringAsFixed(3), 'absolute', 'exact'])));
    _keys.runs(_on, to, _pace);
  }

  @override
  void speed(double v) { _pace = v; unawaited(_ready.then((_) => _mpv.setProperty('speed', '$v'))); _keys.runs(_on, _place, v); }

  @override
  Future<void> stop() async {
    _cues = const []; _on = _loaded = false; _load++;
    _keys.gone();
    await _ready;
    await _mpv.command(['stop']);
    await _mpv.command(['playlist-clear']);
  }
}
