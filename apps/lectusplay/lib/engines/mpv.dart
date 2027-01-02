import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math' show pow;
import 'dart:ui' as ui;

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:media_kit/media_kit.dart' show MediaKit, MPVLogLevel, NativePlayer, Player, PlayerConfiguration, PlayerLog;
import 'package:media_kit_video/media_kit_video.dart' show PlatformVideoController, VideoController, VideoControllerConfiguration;
import 'package:wakelock_plus/wakelock_plus.dart';

import '../engine.dart';
import '../keys.dart';
import '../small.dart';
import '../subtitles.dart' show Said;
import 'apple.dart';
import 'steady.dart';

/// Computers, iPhone and iPad: libmpv through media_kit.
///
/// media_kit's own way of opening is not used. It writes the address, with the login in it, to a file, and it doesn't say why something failed.
class MpvEngine extends Steady {
  MpvEngine() {
    _hears = [
      player.stream.position.listen((d) { if (!_loaded) return; if (d > Duration.zero) pictured(); at(position: d); }),
      player.stream.duration.listen((d) { if (_loaded && !live) at(length: d); }),
      player.stream.log.listen(_heard),
    ];
    _ready = _prepare();
    _ready.ignore();
  }

  static void start() {
    MediaKit.ensureInitialized();                                  // on Linux linux/runner/main.cc says where the app's own libmpv is
    Engine.make = MpvEngine.new;
    _ear.stream.log.listen((l) => _asking?._heard(l));
    if (Platform.isLinux || Platform.isWindows || Platform.isMacOS) Engine.fullScreen = (on) => _window.invokeMethod<void>('Utils.${on ? 'Enter' : 'Exit'}NativeFullscreen');
    if (_computer) SmallWindow.start();
  }

  /// FFmpeg tells what the service answered only to the first mpv of the whole app. This one plays nothing, and is never closed.
  static final _ear = Player(configuration: const PlayerConfiguration(title: 'LectusPlay', logLevel: MPVLogLevel.warn));

  /// The one that opened something last. There is only one connection at a time.
  static MpvEngine? _asking;

  static final _computer = !Platform.isIOS && !Platform.isAndroid;
  static const _window = MethodChannel('com.alexmercerind/media_kit_video');

  final player = Player(configuration: const PlayerConfiguration(title: 'LectusPlay', libass: true, logLevel: MPVLogLevel.warn, bufferSize: 96 << 20));
  // Any failed try at a graphics card is reported as an error, though software then plays on. Errors only count when mpv gives up.
  late final video = VideoController(player, configuration: const VideoControllerConfiguration(hwdec: 'auto-safe'));
  NativePlayer get _mpv => player.platform! as NativePlayer;

  late final List<StreamSubscription<Object?>> _hears;
  late final Future<void> _ready;
  final _text = ValueNotifier('');
  Timer? _facts;

  /// mpv has something open, or tries to.
  bool _loaded = false;
  int _code = 0, _load = 0;
  bool _strange = false, _empty = false, _chosen = false, _gone = false;
  List<_Mpv> _tracks = const [];
  Size? _size;
  double _frames = 0;
  int _bits = 0, _bytes = 0, _needs = 0, _dropped = 0, _seen = 0;
  String _sound = '', _decoder = '', _picked = '';
  List<Chapter> _chapters = const [];

  /// The sizes of an HLS stream, which mpv calls editions, and the one that was chosen for this address.
  List<({String id, int high, int bits})> _sizes = const [];
  String _wanted = '', _wantedFor = '';
  ui.Image? _frozen;

  Future<void> _prepare() async {
    video.notifier.addListener(notifyListeners);
    for (final (k, v) in [
      ('demuxer-lavf-o', 'seg_max_retry=2,strict=experimental,allowed_extensions=ALL,http_multiple=0'),       // one connection for HLS as well
      ('volume-max', '200'), ('cache-on-disk', 'no'), ('demuxer-readahead-secs', '120'), ('cache-secs', '180'), ('network-timeout', '15'),
      ('deinterlace', 'auto'), ('sub-visibility', 'no'), ('sub-ass', 'yes'), ('sid', 'no'), ('subs-fallback', 'no'), ('subs-with-matching-audio', 'yes'), ('ytdl', 'no'), ('tls-verify', 'no'),
    ]) { await _mpv.setProperty(k, v); }
    await _mpv.observeProperty('eof-reached', (v) async { if (v == 'yes' && _loaded) finished(); });
    await _mpv.observeProperty('idle-active', (v) async { if (v == 'yes' && _loaded) _fell(); });
    await _mpv.observeProperty('paused-for-cache', (v) async { if (_loaded) waits(v == 'yes'); });
    await _mpv.observeProperty('seeking', (v) async { if (_loaded && shown) waits(v == 'yes'); });
    await _mpv.observeProperty('sub-text', (v) async => _text.value = v.trim());
    await _mpv.observeProperty('track-list', (v) async => _list(v));
    await _mpv.observeProperty('chapter-list', (v) async => _parts(v));
    await _mpv.observeProperty('edition-list', (v) async { _sizes = sizesOf(v); if (_loaded) notifyListeners(); });
    Engine.look.addListener(_look);
    _look();
    if (!Platform.isWindows) return;
    // On Windows mpv itself talks to the media keys, the buttons of a headset and the panel of the system. What is pressed it leaves here, as only the app knows what comes next.
    for (final (k, what) in const [('PLAYPAUSE', 'turn'), ('PLAY', 'on'), ('PLAYONLY', 'on'), ('PAUSEONLY', 'off'), ('STOP', 'off'), ('NEXT', 'next'), ('PREV', 'previous')]) { try { await _mpv.command(['keybind', k, 'set $_key $what']); } catch (_) {} }
    await _mpv.observeProperty(_key, (v) async {
      final what = const ['turn', 'on', 'off', 'next', 'previous'].where(v.contains).firstOrNull;
      if (what == null) return;
      unawaited(_mpv.setProperty(_key, ''));
      if (identical(deck.engine, this)) switch (what) { case 'turn': Keys.press('run'); case 'on': Keys.press('run', true); case 'off': Keys.press('run', false); default: Keys.press(what); }
    });
  }
  static const _key = 'user-data/lectus';

  /// The system gets one of them: several channels at once would fight for the keys.
  Future<void> _toSystem() async {
    final mine = identical(deck.engine, this), n = switch (deck.playing) { final p? when mine => Now.of(p, Duration.zero), _ => null };
    try { await _mpv.setProperty('media-controls', mine ? 'yes' : 'no'); if (n != null) await _mpv.setProperty('force-media-title', [n.title, n.by].where((s) => s.isNotEmpty).join(' - ')); } catch (_) { /* then without */ }
  }

  /// The reason comes by another way than the news, and may be a moment later.
  Future<void> _fell() async {
    _loaded = false;
    final mine = _load;
    await Future<void>.delayed(const Duration(milliseconds: 60));
    if (mine == _load && !_gone) lost(code: _empty ? 204 : _code, strange: _strange && !_empty);
  }

  void _heard(PlayerLog l) {
    if (RegExp(r'HTTP error (\d{3})').firstMatch(l.text) case final m?) _code = int.parse(m[1]!);
    if (l.text.contains(RegExp('Failed to recognize file format|No video or audio streams selected'))) _strange = true;
    if (l.text.contains('Stream ends prematurely at 0,')) _empty = true;
  }

  // ---- the work
  @override
  Future<void> load(Duration from) async {
    await _ready;
    _asking = this; _load++; _code = 0; _strange = _empty = _chosen = false; _size = null; _frames = 0; _bits = _bytes = _needs = _dropped = 0; _sound = _decoder = _picked = ''; _tracks = const []; _chapters = const []; _text.value = '';
    if (_wantedFor != url) { _wantedFor = url; _wanted = ''; _sizes = const []; }
    String safe(String s) => s.replaceAll(r'\', r'\\').replaceAll(',', r'\,');
    final agent = headers['User-Agent'] ?? 'LectusPlay', from_ = headers['Referer'] ?? '';
    for (final (k, v) in [
      ('user-agent', agent), ('referrer', from_),
      ('http-header-fields', [for (final h in headers.entries) if (h.key != 'User-Agent' && h.key != 'Referer') safe('${h.key}: ${h.value}')].join(',')),
      ('start', from > Duration.zero ? (from.inMilliseconds / 1000).toStringAsFixed(3) : 'none'),
      // A channel that is paused goes on coming in: on a computer some minutes of it fit, before and after.
      ('cache-secs', live ? '3600' : '180'), if (_computer) for (final k in ['demuxer-max-bytes', 'demuxer-max-back-bytes']) (k, '${(live ? 256 : 96) << 20}'),
      ('sid', 'no'), ('aid', 'auto'), ('vid', 'auto'), ('edition', _wanted.isEmpty ? 'auto' : _wanted), ('audio-delay', _seconds(soundDelay)), ('sub-delay', _seconds(subtitleDelay)), ('alang', Steady.soundLanguage), if (_computer) ('audio-spdif', Engine.untouched ? 'ac3,eac3,dts,dts-hd,truehd' : ''), ('speed', live ? '1' : '$speed'), ('volume', '${volume * 100}'), ('pause', on ? 'no' : 'yes'),
    ]) { await _mpv.setProperty(k, v); }
    if (Platform.isWindows) await _toSystem();
    _loaded = true;
    _facts ??= Timer.periodic(const Duration(milliseconds: 500), (_) => _measure());
    unawaited(WakelockPlus.toggle(enable: on).catchError((_) {}));
    await _mpv.command(['loadfile', url, 'replace']);
  }

  @override
  Future<void> unload() async {
    _loaded = false; _load++;
    _facts?.cancel(); _facts = null;
    unawaited(WakelockPlus.disable().catchError((_) {}));
    if (_gone) return;
    await _ready;
    await _mpv.command(['stop']);
    // It calls itself idle at once; the address is gone only when the file is closed. Before that media_kit still takes away the start and the headers.
    for (final w = Stopwatch()..start(); w.elapsedMilliseconds < 6000 && !_gone && (await _mpv.getProperty('path')).isNotEmpty;) { await Future<void>.delayed(const Duration(milliseconds: 10)); }
    _text.value = '';
  }

  Future<void> _measure() async {
    if (!_loaded || _gone) return;
    Future<double> n(String k) async => double.tryParse(await _mpv.getProperty(k)) ?? 0;
    final ahead = await n('demuxer-cache-duration'), w = await n('video-out-params/dw'), h = await n('video-out-params/dh'), said = await n('container-fps');
    _frames = said > 0 ? said : await n('estimated-vf-fps');
    _bits = (await n('cache-speed') * 8).round();
    _sound = await _mpv.getProperty('audio-codec-name');
    measured(_bits, .5);
    // media_kit says nothing when the next file is exactly as long as the one before.
    if (!live && length == Duration.zero) { final all = await n('duration'); if (all > 0 && _loaded) at(length: Duration(milliseconds: (all * 1000).round())); }
    if (_seen++ % 4 == 0) {
      _bytes = live || await _mpv.getProperty('file-format') == 'hls' ? 0 : (await n('file-size')).round(); // of HLS it is the size of the list
      _needs = length > Duration.zero && _bytes > 0 ? _bytes * 8000 ~/ length.inMilliseconds : (await n('video-bitrate') + await n('audio-bitrate')).round();
      _dropped = (await n('frame-drop-count') + await n('decoder-frame-drop-count')).round();
      final how = await _mpv.getProperty('hwdec-current');
      _decoder = _size == null ? '' : how.isEmpty || how == 'no' ? 'software' : 'hardware';
    }
    if (!_loaded || _gone) return;
    _size = w > 0 && h > 0 ? Size(w, h) : null;
    at(ahead: Duration(milliseconds: (ahead * 1000).round()), behind: live ? await _kept() : null);
  }

  /// How much of a channel before this moment is still in memory.
  Future<Duration> _kept() async {
    try {
      final here = double.tryParse(await _mpv.getProperty('time-pos')) ?? 0, all = (jsonDecode(await _mpv.getProperty('demuxer-cache-state')) as Map)['seekable-ranges'] as List? ?? const [];
      for (final r in all.cast<Map<String, dynamic>>()) { final from = (r['start'] as num).toDouble(); if (from <= here && here <= (r['end'] as num) + 1) return Duration(milliseconds: ((here - from) * 1000).round()); }
    } catch (_) { /* nothing is kept yet */ }
    return Duration.zero;
  }

  void _list(String json) {
    _tracks = [for (final t in (jsonDecode(json.isEmpty ? '[]' : json) as List).cast<Map<String, dynamic>>()) _Mpv(t)];
    if (_loaded && !_chosen && _tracks.isNotEmpty) {
      _chosen = true;
      final want = Steady.subtitleLanguage;
      if (want.isNotEmpty) { if (_tracks.where((t) => t.kind == 'sub' && t.language == want).firstOrNull case final t?) _show(t); }
    }
    notifyListeners();
  }

  void _parts(String json) {
    final l = jsonDecode(json.isEmpty ? '[]' : json) as List;
    _chapters = [for (final c in l.cast<Map<String, dynamic>>()) Chapter(Duration(milliseconds: ((c['time'] as num? ?? 0) * 1000).round()), '${c['title'] ?? ''}')];
    if (_loaded) notifyListeners();
  }

  static String _seconds(Duration d) => (d.inMilliseconds / 1000).toStringAsFixed(3);

  void _set(String k, String v) { if (!_gone) unawaited(_mpv.setProperty(k, v).catchError((_) {})); }
  @override
  void run(bool on) { _set('pause', on ? 'no' : 'yes'); unawaited(WakelockPlus.toggle(enable: on).catchError((_) {})); }
  @override
  void jump(Duration to) { if (!_gone) unawaited(_mpv.command(['seek', (to.inMilliseconds / 1000).toStringAsFixed(3), 'absolute']).catchError((_) {})); }
  @override
  void loudness(double v) => _set('volume', '${v * 100 * pow(10, gain / 60)}'); // its numbers go by the third power
  @override
  void pace(double v) => _set('speed', '$v');
  @override
  void shiftSound(Duration by) => _set('audio-delay', _seconds(by));
  @override
  void shiftWords(Duration by) => _set('sub-delay', _seconds(by));

  /// For words that mpv draws itself.
  void _look() { _set('sub-scale', '${Engine.look.value.scale}'); _set('sub-pos', Engine.look.value.place == 'High' ? '90' : '100'); }

  /// mpv shows black as soon as it is stopped, so the last picture is taken from it.
  @override
  Future<void> keep() async {
    if (_gone || !_loaded || _frozen != null) return;
    final raw = await player.screenshot(format: null), w = int.tryParse(await _mpv.getProperty('video-out-params/dw')) ?? 0, h = int.tryParse(await _mpv.getProperty('video-out-params/dh')) ?? 0;
    if (raw == null || _gone || w * h == 0 || raw.length != w * h * 4) return;
    final done = Completer<ui.Image>();
    ui.decodeImageFromPixels(raw, w, h, ui.PixelFormat.bgra8888, done.complete);
    final picture = await done.future;
    if (_gone) return picture.dispose();
    _frozen = picture;
    notifyListeners();
  }

  void _melt() { final f = _frozen; if (f == null) return; _frozen = null; WidgetsBinding.instance.addPostFrameCallback((_) => f.dispose()); }
  @override
  void pictured() { super.pictured(); if (shown) _melt(); }

  // ---- sound and words
  List<_Mpv> _of(String kind) => [for (final t in _tracks) if (t.kind == kind) t];
  List<Track> _named(String kind) => [for (final (i, t) in _of(kind).indexed) Track(t.id, trackName(t.language, t.title, t.channels, i + 1, sound: kind == 'audio'))];
  Track? _now(String kind) { final id = _of(kind).where((t) => t.on).firstOrNull?.id; return _named(kind).where((t) => t.id == id).firstOrNull; }
  @override
  List<Track> get sounds => _named('audio');
  @override
  List<Track> get subtitles => [..._named('sub'), ...added];
  @override
  Track? get sound => _now('audio');
  @override
  Track? get subtitle => addedOn ? addedNow : _now('sub');
  @override
  void chooseSound(Track track) {
    Steady.soundLanguage = _of('audio').where((t) => t.id == track.id).firstOrNull?.language ?? '';
    _set('aid', track.id);
  }

  @override
  void chooseSubtitle(Track? track) {
    if (choseAdded(track)) { _set('sid', 'no'); _text.value = ''; return; }
    final t = _of('sub').where((t) => t.id == track?.id).firstOrNull;
    Steady.subtitleLanguage = t?.language ?? '';
    if (t == null) { _set('sid', 'no'); _text.value = ''; } else { _show(t); }
  }

  void _show(_Mpv t) { _set('sub-visibility', t.drawn ? 'yes' : 'no'); _set('sid', t.id); }

  // ---- pictures of several sizes in one stream
  List<_Mpv> get _pictures => [for (final t in _of('video')) if (t.high > 0 && !t.cover) t]..sort((a, b) => b.high != a.high ? b.high - a.high : b.bits - a.bits);
  @override
  List<Track> get qualities { if (_sizes.length > 1) return [for (final s in _sizes) Track(s.id, sizeName(s.high, s.bits))]; final l = _pictures; return l.length < 2 ? const [] : [for (final t in l) Track(t.id, sizeName(t.high, t.bits))]; }
  @override
  Track? get quality => qualities.where((t) => t.id == (_sizes.length > 1 ? _wanted : _picked)).firstOrNull;
  @override
  void chooseQuality(Track? track) {
    if (_sizes.length > 1) { if (_wanted != (track?.id ?? '')) { _wanted = track?.id ?? ''; notifyListeners(); afresh(); } return; }
    _picked = track?.id ?? ''; _set('vid', track?.id ?? 'auto'); notifyListeners();
  }
  @override
  List<Chapter> get chapters => chaptersOr(_chapters);
  @override
  int get needs => _needs;
  @override
  int get bytes => _bytes;
  @override
  int get dropped => _dropped;
  @override
  String get decoder => _decoder;

  @override
  Size? get size => _size;
  @override
  double get frames => _frames;
  @override
  int get bits => _bits;
  @override
  String get pictureCodec => switch (_of('video').where((t) => t.on).firstOrNull) { final t? => codecName(t.codec), _ => '' };
  @override
  String get soundCodec => _sound.isEmpty ? '' : codecName(_of('audio').where((t) => t.on).firstOrNull?.codec ?? _sound);

  @override
  bool get canFloat => SmallWindow.can || AppleEngine.floats;
  @override
  bool get floating => SmallWindow.on.value;
  @override
  Future<void> float() => SmallWindow.set(true);

  @override
  Widget view({BoxFit? fit}) => ListenableBuilder(listenable: this, builder: (_, _) {
    final v = video.notifier.value, drawn = _of('sub').any((t) => t.on && t.drawn);
    return v == null ? const SizedBox.expand() : Stack(fit: StackFit.expand, children: [
      _Picture(v, fit ?? this.fit.box, fit == null ? this.fit.ratio : null, shown),
      if (held && !shown) if (_frozen case final f?) RawImage(image: f.clone(), fit: fit ?? this.fit.box),
      if (shown && addedOn) addedWords()
      else if (shown && !drawn) ValueListenableBuilder(valueListenable: _text, builder: (_, s, _) => Spoken([if (s.isNotEmpty) Said(0, 1, s)])),
    ]);
  });

  @override
  void dispose() {
    _gone = true;
    _facts?.cancel();
    for (final h in _hears) { h.cancel(); }
    video.notifier.removeListener(notifyListeners);
    Engine.look.removeListener(_look);
    _frozen?.dispose();
    unawaited(_ready.whenComplete(player.dispose).catchError((_) {}));
    super.dispose();
    _text.dispose();
  }
}

/// "Bitrate: 1.800 Mbps (h264 [High] 1280x720 25 fps)", the largest first. The editions of a Matroska file are none.
List<({String id, int high, int bits})> sizesOf(String json) => [
  for (final m in (jsonDecode(json.isEmpty ? '[]' : json) as List).cast<Map<String, dynamic>>())
    if (int.tryParse('${(m['metadata'] as Map?)?['variant_bitrate']}') case final bits?) if (RegExp(r'\b\d{3,5}x(\d{3,5})\b').firstMatch('${m['title']}') case final size?) (id: '${m['id']}', high: int.parse(size[1]!), bits: bits),
]..sort((a, b) => b.high != a.high ? b.high - a.high : b.bits - a.bits);

class _Mpv {
  _Mpv(Map<String, dynamic> m) : id = '${m['id']}', kind = '${m['type']}', language = '${m['lang'] ?? ''}', title = '${m['title'] ?? ''}', codec = '${m['codec'] ?? ''}', on = m['selected'] == true, channels = (m['demux-channel-count'] as num?)?.toInt() ?? 0, high = (m['demux-h'] as num?)?.toInt() ?? 0, bits = ((m['hls-bitrate'] ?? m['demux-bitrate']) as num?)?.toInt() ?? 0, cover = m['albumart'] == true || m['image'] == true;
  final String id, kind, language, title, codec;
  final bool on, cover;
  final int channels, high, bits;

  /// Placed and styled by their maker, or pictures: mpv draws them into the film. The rest is plain words.
  bool get drawn => codec == 'ass' || codec == 'ssa' || codec.contains(RegExp('pgs|dvb|dvd|xsub|arib'));
}

/// The texture. It stays in place while there is nothing to see, in one corner: mpv only begins to draw once somebody looks.
class _Picture extends StatelessWidget {
  const _Picture(this.video, this.fit, this.ratio, this.shown);
  final PlatformVideoController video;
  final BoxFit fit;
  final double? ratio;
  final bool shown;
  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: Listenable.merge([video.id, video.rect]), builder: (_, _) {
    final id = video.id.value, r = video.rect.value;
    if (id == null || r == null) return const SizedBox.expand();
    final there = shown && r.width > 1 && r.height > 1;
    return ClipRect(child: FittedBox(fit: there ? fit : BoxFit.none, alignment: there ? Alignment.center : Alignment.topLeft, clipBehavior: Clip.hardEdge,
      child: SizedBox(width: there ? (ratio == null ? r.width : r.height * ratio!) : 1, height: there ? r.height : 1, child: Texture(textureId: id, filterQuality: FilterQuality.medium))));
  });
}
