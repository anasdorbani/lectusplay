import 'dart:async';
import 'dart:convert';
import 'dart:js_interop';
import 'dart:js_interop_unsafe';
import 'dart:math';
import 'dart:typed_data';
import 'dart:ui_web' as ui_web;

import 'package:flutter/widgets.dart';
import 'package:web/web.dart' as web;

import '../engine.dart';
import '../subtitles.dart' show Said;
import 'steady.dart';

part 'web_fed.dart';

/// The browser's own <video>. hls.js takes HLS apart for it and mpegts.js a channel; both come with the app (apps/pack/web.sh) and are loaded when they are needed first.
/// Everything comes through Home, so an address here is a ticket such as /web/s/…/play.ts (apps/home/src/watch/stream.rs).
class WebEngine extends Steady {
  WebEngine() {
    _screen..append(_video)..append(_last);
    _screen.style.cssText = 'position:absolute;inset:0;overflow:hidden;pointer-events:none;background:#000';
    for (final e in <web.HTMLElement>[_video, _last]) { e.style.cssText = 'position:absolute;inset:0;width:100%;height:100%;display:block;pointer-events:none'; }
    _last.style.display = 'none';
    _video..playsInline = true..preload = 'auto'..disableRemotePlayback = true;
    void on(String what, void Function() f) => _video.addEventListener(what, ((web.Event _) { if (_loaded) f(); }).toJS);
    on('loadedmetadata', () { if (_from > Duration.zero) { _video.currentTime = _s(_from); _from = Duration.zero; } if (this.on) _go(); notifyListeners(); });
    on('loadeddata', () { pictured(); if (live && _ts != null) unawaited(_ofChannel(_load)); _tell(); });
    on('playing', () { pictured(); waits(false); });
    on('timeupdate', _tell);
    on('durationchange', _tell);
    on('progress', _tell);
    on('waiting', () => waits(true));
    on('seeking', () { if (shown) waits(true); });
    on('seeked', () => waits(false));
    on('canplay', () => waits(false));
    on('ended', finished);
    on('resize', notifyListeners);
    on('error', () { if (_hls == null && _ts == null) unawaited(_fell()); });
    on('enterpictureinpicture', notifyListeners);
  }

  static void start() {
    Engine.make = WebEngine.new;
    Engine.fullScreen = (on) async {
      try { on ? await web.document.documentElement!.requestFullscreen().toDart : await web.document.exitFullscreen().toDart; } catch (_) { /* an iPhone gives it to a film only */ }
    };
    ui_web.platformViewRegistry.registerViewFactory(_kind, (int id) => web.HTMLDivElement()..style.cssText = 'position:relative;width:100%;height:100%;pointer-events:none;background:#000');
  }
  static const _kind = 'lectusplay-video';

  final _screen = web.HTMLDivElement(), _video = web.HTMLVideoElement(), _last = web.HTMLCanvasElement();
  final _places = <web.HTMLElement>[];
  final _text = ValueNotifier('');
  Timer? _facts;
  _Hls? _hls;
  _Ts? _ts;
  bool _loaded = false, _gone = false;
  int _load = 0, _bits = 0, _code = 0;
  Duration _from = Duration.zero;
  web.TextTrack? _words;
  bool _chosen = false;
  _Fed? _fed;

  /// What is in the film or channel that [_known] names, the sound that was chosen in it, and whether the browser failed with it as it is.
  _Inside? _inside;
  String _known = '', _note = '';
  int _sound = 0;
  bool _failed = false;

  /// A channel in lists whose picture this browser does not play: Home makes one stream of it.
  bool _one = false;

  static double _s(Duration d) => d.inMilliseconds / 1000;
  static Duration _d(num s) => Duration(milliseconds: s.isFinite ? (s * 1000).round() : 0);

  // ---- the libraries

  static final _scripts = <String, Future<void>>{};
  static Future<void> _script(String name) => _scripts[name] ??= () {
    final done = Completer<void>(), s = web.HTMLScriptElement()..src = name;
    s..onload = ((web.Event _) => done.complete()).toJS..onerror = ((web.Event _) { _scripts.remove(name); done.completeError(StateError(name)); }).toJS;
    web.document.head!.append(s);
    return done.future;
  }();

  // ---- the work
  @override
  Future<void> load(Duration from) async {
    final mine = ++_load;
    _code = 0; _bits = 0; _words = null; _text.value = '';
    _from = from;
    _loaded = true;
    if (_known != url) { _known = url; _chosen = false; _inside = null; _sound = 0; _failed = _one = false; _note = ''; }
    final at = Uri.base.resolve(url).toString();
    var kind = RegExp(r'\.([a-z0-9]+)$').firstMatch(Uri.parse(at).path)?[1] ?? 'any';
    if (kind == 'any' && live) kind = await _sort(at);
    if (mine != _load) return;
    switch (kind) {
      case 'm3u8' || 'm3u' when _one: await _asTs('${_beside('one')}?video=${_Inside.shown}', mine);
      case 'm3u8' || 'm3u': await _asHls(at, mine);
      case 'ts' when live: await _asTs('${_sound == 0 ? at : _beside('live/$_sound')}?video=${_Inside.shown}', mine);
      case _ when live: _video.src = at;
      default: await _asFilm(at, mine);
    }
    if (mine != _load) return;
    _video.playbackRate = speed;
    loudness(volume);
    if (on) _go();
    _facts ??= Timer.periodic(const Duration(milliseconds: 500), (_) => _measure());
  }

  /// What it is when its name does not say: by its first bytes.
  static Future<String> _sort(String at) async {
    final stop = web.AbortController();
    try {
      final r = await web.window.fetch(at.toJS, web.RequestInit(signal: stop.signal)).toDart;
      if ((r.headers.get('content-type') ?? '').contains('mpegurl')) return 'm3u8';
      final b = (await (r.body!.getReader() as web.ReadableStreamDefaultReader).read().toDart).value as JSUint8Array?, l = b?.toDart;
      return l == null || l.isEmpty ? '' : l.first == 0x47 ? 'ts' : l.first == 0x23 ? 'm3u8' : '';
    } catch (_) { return ''; } finally { stop.abort(); }
  }

  Future<void> _asHls(String at, int mine) async {
    await _script('hls.js');
    if (mine != _load) return;
    if (!_Hls.isSupported()) { _video.src = at; return; } // Safari takes it by itself
    final h = _hls = _Hls({
      'enableWorker': false, 'startPosition': _from > Duration.zero ? _s(_from) : -1, 'backBufferLength': live ? 300 : 60, 'maxBufferLength': 60, 'renderTextTracksNatively': true,
      'manifestLoadingMaxRetry': 1, 'levelLoadingMaxRetry': 2, 'fragLoadingMaxRetry': 3,
    }.jsify() as JSObject);
    _from = Duration.zero;
    h.on('hlsManifestParsed', ((JSAny _, JSObject _) => notifyListeners()).toJS);
    h.on('hlsAudioTracksUpdated', ((JSAny _, JSObject _) { _likeBefore(); notifyListeners(); }).toJS);
    h.on('hlsSubtitleTracksUpdated', ((JSAny _, JSObject _) => notifyListeners()).toJS);
    h.on('hlsError', ((JSAny _, JSObject d) {
      if (!identical(h, _hls)) return;
      final r = d['response'] as JSObject?, fatal = (d['fatal'] as JSBoolean?)?.toDart ?? false, type = (d['type'] as JSString?)?.toDart ?? '';
      if (r?['code'] case final JSNumber c when c.toDartInt >= 400) _code = c.toDartInt;
      if (!fatal) return;
      final strange = type == 'mediaError' || type == 'muxError' || (d['details'] as JSString?)?.toDart == 'manifestIncompatibleCodecsError';
      if (live && strange && !_one && _asked) { _one = true; afresh(); return; }
      _loaded = false;
      lost(code: _code, strange: strange);
    }).toJS);
    h..loadSource(at)..attachMedia(_video);
  }

  Future<void> _asTs(String at, int mine) async {
    await _script('mpegts.js');
    if (mine != _load) return;
    _Ts.words.enableAll = false; // it would tell the console about every piece
    if (!_Ts.isSupported()) { _loaded = false; lost(strange: true); return; }
    final t = _ts = _Ts.createPlayer({'type': 'mpegts', 'isLive': true, 'url': at}.jsify() as JSObject,
      {'enableWorker': false, 'enableStashBuffer': true, 'stashInitialSize': 128 * 1024, 'lazyLoad': false, 'autoCleanupSourceBuffer': true, 'autoCleanupMaxBackwardDuration': 300, 'autoCleanupMinBackwardDuration': 240, 'liveBufferLatencyChasing': false}.jsify() as JSObject);
    t.on('error', ((JSString type, JSString _, JSObject? info) {
      if (!identical(t, _ts)) return;
      final code = info == null ? null : info['code'], n = code.isA<JSNumber>() ? (code as JSNumber).toDartInt : 0;
      _loaded = false;
      lost(code: n >= 400 ? n : 0, strange: type.toDart == 'MediaError');
    }).toJS);
    t.on('loading_complete', (() { if (identical(t, _ts) && _loaded) { _loaded = false; lost(); } }).toJS);
    t.on('statistics_info', ((JSObject i) { if (i['speed'] case final JSNumber n) _bits = (n.toDartDouble * 8192).round(); }).toJS);
    t.on('media_info', ((JSObject _) => notifyListeners()).toJS);
    t..attachMediaElement(_video)..load();
  }

  /// Whether it comes through Home, which can make another picture of it.
  bool get _asked => Uri.base.resolve(url).path.contains('/web/s/');
  String _beside(String what) => Uri.base.resolve('$url/../$what').normalizePath().toString();
  Future<_Inside?> _what() async {
    try { return _Inside(jsonDecode((await (await web.window.fetch(_beside('what').toJS).toDart).text().toDart).toDart) as Map<String, dynamic>); } catch (_) { return null; }
  }
  static const _silent = 'This browser can’t play the sound of this one. The LectusPlay apps can.';

  /// A browser plays a film without its sound, or the sound without the picture, and says nothing. So Home looks into it first.
  Future<void> _asFilm(String at, int mine) async {
    final i = _inside ??= await _what();
    if (mine != _load) return;
    if (i == null) { _video.src = at; return; }
    if (i.code != 200 && i.code != 206) { _inside = null; _loaded = false; lost(code: i.code); return; }
    if (i.kind.isEmpty && at.endsWith('.any') && await _sort(at) == 'm3u8') { if (mine == _load) await _asHls(at, mine); return; }
    if (mine != _load) return;
    if (!i.seen) { _loaded = false; lost(strange: true); return; }
    if (_sound == 0 && Steady.soundLanguage.isNotEmpty && i.fed != null && !_chosen) _sound = max(0, i.sounds.indexWhere((s) => _alike(s.lang, Steady.soundLanguage)));
    _chosen = true;
    final change = _sound > 0 || _failed || i.kind == 'ts' || !i.heard(_sound);
    if (change) {
      if (i.fed case final type?) {
        final n = _sound;
        final f = _fed = _Fed(_video, type, i.length, (from) => _beside('as/$n/${from.inMilliseconds}/${_Fed.turn()}'), failed: () { if (_loaded && mine == _load) unawaited(_fell()); });
        f.start(_from);
        notifyListeners();
        return;
      }
      if (i.kind == 'ts') return _asTs(at, mine);
      if (!i.heard(0)) _note = _silent;
    }
    _video.src = at;
    notifyListeners();
  }
  static bool _alike(String a, String b) => trackName(a, '', 0, 0) == trackName(b, '', 0, 0);

  /// A channel says what is in it once it has begun.
  Future<void> _ofChannel(int mine) async {
    final i = await _what();
    if (mine != _load || i == null || i.kind.isEmpty) return;
    _inside = i;
    if (!i.changes && !i.heard(0)) _note = _silent;
    if (!_chosen && i.changes && _sound == 0 && Steady.soundLanguage.isNotEmpty) {
      _chosen = true;
      final n = i.sounds.indexWhere((s) => _alike(s.lang, Steady.soundLanguage));
      if (n > 0) { _sound = n; return afresh(); }
    }
    notifyListeners();
  }

  @override
  String get note => _note;

  /// <video> says only that it did not work; Home knows what the service answered.
  Future<void> _fell() async {
    _loaded = false;
    final mine = _load, kind = _video.error?.code ?? 0;
    var code = 0;
    try { code = (jsonDecode((await (await web.window.fetch(_beside('why').toJS).toDart).text().toDart).toDart) as Map)['code'] as int; } catch (_) { /* Home is away */ }
    if (mine != _load || _gone) return;
    final came = code == 200 || code == 206;
    if (came && kind >= 3) _failed = true; // it may play with another box around it
    lost(code: came ? 0 : code, strange: came && kind >= 3);
  }

  void _go() => _video.play().toDart.then<void>((_) {}, onError: (Object _) { if (_loaded && _video.paused && on && _video.readyState > 2) pause(); }); // a browser may want a click first

  @override
  Future<void> unload() async {
    _loaded = false; _load++;
    _facts?.cancel(); _facts = null;
    _hls?.destroy(); _hls = null;
    try { _ts?..unload()..detachMediaElement()..destroy(); } catch (_) { /* it was already over */ }
    _ts = null;
    _fed?.end(); _fed = null;
    if (_video.hasAttribute('src')) { _video..pause()..removeAttribute('src')..load(); }
    _text.value = '';
  }

  void _tell() {
    if (!_loaded) return;
    final now = _video.currentTime, b = _video.buffered;
    double? from, to;
    for (var i = 0; i < b.length; i++) { if (b.start(i) <= now + .3 && now <= b.end(i) + .3) { from = b.start(i); to = b.end(i); } }
    at(position: _from > Duration.zero ? null : _d(now), length: live ? null : _d(_video.duration), ahead: _d(to == null ? 0 : (to - now).clamp(0, 1e6)), behind: live ? _d(from == null ? 0 : (now - from).clamp(0, 1e6)) : null);
  }

  void _measure() {
    if (!_loaded) return;
    _tell();
    if (_hls?.bandwidthEstimate case final JSNumber n) _bits = n.toDartDouble.isFinite ? n.toDartDouble.round() : 0;
    if (_ts != null || _hls != null) measured(_bits, .5);
    _say();
  }

  @override
  void run(bool on) => on ? _go() : _video.pause();
  /// Before a film has begun, the last place that was asked for counts.
  @override
  void jump(Duration to) { if (_fed case final f?) { if (_video.readyState == 0) _from = to; f.seek(_s(to)); } else if (_video.readyState > 0) { _video.currentTime = _s(to); } else { _from = to; } }
  @override
  void loudness(double v) {
    final much = pow(10, gain / 20).toDouble();
    if (gain > 0) unawaited(_louder());
    _loud?.gain.value = max(1, much);
    _video.volume = v * min(1, much);
  }

  /// Louder than it comes needs the sound to go another way, which a browser allows only for what this page feeds it itself, and after somebody pressed something.
  web.GainNode? _loud;
  bool _asks = false;
  Future<void> _louder() async {
    if (_loud != null || _asks || !_video.src.startsWith('blob:')) return;
    _asks = true;
    final c = web.AudioContext();
    try { await c.resume().toDart.timeout(const Duration(seconds: 2)); } catch (_) {}
    _asks = false;
    if (c.state != 'running' || _loud != null) { unawaited(c.close().toDart); return; }
    final n = _loud = c.createGain();
    c.createMediaElementSource(_video).connect(n)?.connect(c.destination);
    loudness(volume);
  }
  @override
  void pace(double v) => _video.playbackRate = v;

  /// A browser shows black as soon as something else is loaded, so the last picture is painted over it.
  @override
  Future<void> keep() async {
    final w = _video.videoWidth, h = _video.videoHeight;
    if (w * h == 0) return;
    _last..width = w..height = h;
    (_last.getContext('2d') as web.CanvasRenderingContext2D).drawImage(_video, 0, 0, w, h);
    _last.style.display = 'block';
  }
  @override
  void pictured() { super.pictured(); if (shown) _last.style.display = 'none'; }

  // ---- sound and words

  List<JSObject> _of(JSArray<JSObject>? l) => l?.toDart ?? const [];
  static String _str(JSObject o, String k) => o[k].isA<JSString>() ? (o[k] as JSString).toDart : '';
  List<JSObject> get _heard => _of(_hls?.audioTracks);
  @override
  List<Track> get sounds => _hls == null ? [if (_inside case final i? when i.sounds.length > 1 && (live ? i.changes : i.fed != null)) for (final (n, s) in i.sounds.indexed) Track('$n', trackName(s.lang, s.name, s.channels, n + 1))] : [for (final (i, t) in _heard.indexed) Track('$i', trackName(_str(t, 'lang'), _str(t, 'name'), 0, i + 1))];
  @override
  Track? get sound => sounds.where((t) => t.id == '${_hls?.audioTrack ?? _sound}').firstOrNull;
  @override
  void chooseSound(Track track) {
    final i = int.parse(track.id);
    if (_hls == null) { if (i != _sound) { _sound = i; _chosen = true; Steady.soundLanguage = _inside!.sounds[i].lang; notifyListeners(); afresh(); } return; }
    Steady.soundLanguage = _str(_heard[i], 'lang'); _hls?.audioTrack = i; notifyListeners();
  }
  void _likeBefore() {
    if (_chosen || Steady.soundLanguage.isEmpty) return;
    final i = _heard.indexWhere((t) => _str(t, 'lang') == Steady.soundLanguage);
    if (i >= 0) { _chosen = true; _hls!.audioTrack = i; }
  }

  List<web.TextTrack> get _said => [for (var i = 0; i < _video.textTracks.length; i++) if (_video.textTracks[i] case final t when const {'subtitles', 'captions'}.contains(t.kind)) t];
  @override
  List<Track> get subtitles => [for (final (i, t) in _said.indexed) Track('in$i', trackName(t.language, t.label, 0, i + 1, sound: false)), ...added];
  @override
  Track? get subtitle => addedOn ? addedNow : _words == null ? null : subtitles.where((t) => t.id == 'in${_said.indexWhere((x) => identical(x, _words) || x == _words)}').firstOrNull;
  @override
  void chooseSubtitle(Track? track) {
    _words = null; _text.value = '';
    for (final t in _said) { t.mode = 'disabled'; }
    if (choseAdded(track)) return;
    if (track != null && track.id.startsWith('in')) {
      final i = int.parse(track.id.substring(2));
      _words = _said[i]..mode = 'hidden'; // the app says them itself, as they are chosen in Settings
      Steady.subtitleLanguage = _words!.language;
      _hls?.subtitleTrack = i;
    } else { Steady.subtitleLanguage = ''; _hls?.subtitleTrack = -1; }
    notifyListeners();
  }

  void _say() {
    final cues = _words?.cues, now = _video.currentTime - _s(subtitleDelay), l = <String>[];
    if (cues != null) for (var i = 0; i < cues.length; i++) { final c = cues[i]; if (c.startTime <= now && now < c.endTime) l.add((c as web.VTTCue).text.replaceAll(RegExp('<[^>]*>'), '')); }
    _text.value = l.join('\n');
  }

  // ---- pictures of several sizes in one stream
  List<JSObject> get _levels => _of(_hls?.levels);
  static int _int(JSObject o, String k) => o[k].isA<JSNumber>() ? (o[k] as JSNumber).toDartDouble.round() : 0;
  @override
  List<Track> get qualities { final l = _levels; return l.length < 2 ? const [] : [for (var i = l.length - 1; i >= 0; i--) Track('$i', sizeName(_int(l[i], 'height'), _int(l[i], 'bitrate')))]; }
  @override
  Track? get quality { final h = _hls; return h == null || h.autoLevelEnabled ? null : qualities.where((t) => t.id == '${h.currentLevel}').firstOrNull; }
  @override
  void chooseQuality(Track? track) { _hls?.nextLevel = track == null ? -1 : int.parse(track.id); notifyListeners(); }
  @override
  List<Chapter> get chapters => chaptersOr(const []);

  @override
  int get dropped { try { return _video.getVideoPlaybackQuality().droppedVideoFrames; } catch (_) { return 0; } }
  @override
  Size? get size => _video.videoWidth > 0 && _loaded ? Size(_video.videoWidth.toDouble(), _video.videoHeight.toDouble()) : null;
  @override
  double get frames { final i = _ts?.mediaInfo; return i != null && i['fps'].isA<JSNumber>() ? (i['fps'] as JSNumber).toDartDouble : 0; }
  @override
  int get bits => _bits;
  String _codec(String level, String ts) {
    if (_inside case final i? when _hls == null) { final c = level == 'videoCodec' ? i.picture : i.sounds.elementAtOrNull(_sound)?.codec ?? ''; if (c.isNotEmpty) return codecName(c); }
    final h = _hls, l = _levels, i = _ts?.mediaInfo;
    final raw = h != null && h.currentLevel >= 0 && h.currentLevel < l.length ? _str(l[h.currentLevel], level) : i == null ? '' : _str(i, ts);
    return raw.isEmpty ? '' : codecName(raw);
  }
  @override
  String get pictureCodec => _codec('videoCodec', 'videoCodec');
  @override
  String get soundCodec => _codec('audioCodec', 'audioCodec');
  @override
  String get server => '';

  @override
  bool get canFloat => web.document.pictureInPictureEnabled;
  @override
  Future<void> float() async { try { await _video.requestPictureInPicture().toDart; } catch (_) { /* not before there is a picture */ } }

  // ---- where it is seen

  /// The same <video> goes from page to page; the browser goes on playing while it moves.
  void _put(web.HTMLElement place) { _places..remove(place)..add(place); place.append(_screen); }
  void _leave(web.HTMLElement place) { _places.remove(place); if (!_gone && _places.isNotEmpty && place.contains(_screen)) _places.last.append(_screen); }

  @override
  Widget view({BoxFit? fit}) => ListenableBuilder(listenable: this, builder: (_, _) {
    final ratio = fit == null ? this.fit.ratio : null, how = ratio != null ? BoxFit.fill : fit ?? this.fit.box;
    final picture = _Place(this, how);
    return Stack(fit: StackFit.expand, children: [
      if (ratio == null) picture else Center(child: AspectRatio(aspectRatio: ratio, child: picture)),
      if (shown && addedOn) addedWords()
      else if (shown) ValueListenableBuilder(valueListenable: _text, builder: (_, s, _) => Spoken([if (s.isNotEmpty) Said(0, 1, s)])),
    ]);
  });

  @override
  void dispose() {
    _gone = true;
    unawaited(unload());
    _screen.remove();
    super.dispose();
    _text.dispose();
  }
}

class _Place extends StatefulWidget {
  const _Place(this.engine, this.fit);
  final WebEngine engine;
  final BoxFit fit;
  @override
  State<_Place> createState() => _PlaceState();
}

class _PlaceState extends State<_Place> {
  web.HTMLElement? _at;
  void _look() {
    final f = switch (widget.fit) { BoxFit.cover => 'cover', BoxFit.fill => 'fill', _ => 'contain' };
    widget.engine._video.style.objectFit = f; widget.engine._last.style.objectFit = f;
  }
  @override
  void didUpdateWidget(_Place old) {
    super.didUpdateWidget(old);
    if (!identical(old.engine, widget.engine)) { if (_at case final a?) { old.engine._leave(a); widget.engine._put(a); } }
    _look();
  }
  @override
  void dispose() { if (_at case final a?) widget.engine._leave(a); super.dispose(); }
  @override
  Widget build(BuildContext context) => IgnorePointer(child: HtmlElementView(viewType: WebEngine._kind, onPlatformViewCreated: (id) {
    if (!mounted) return;
    widget.engine._put(_at = ui_web.platformViewRegistry.getViewById(id) as web.HTMLElement);
    _look();
  }));
}

@JS('Hls')
extension type _Hls._(JSObject _) implements JSObject {
  external _Hls(JSObject config);
  external static bool isSupported();
  external void on(String event, JSFunction f);
  external void loadSource(String url);
  external void attachMedia(web.HTMLVideoElement v);
  external void destroy();
  external JSArray<JSObject>? get audioTracks;
  external int get audioTrack;
  external set audioTrack(int i);
  external set subtitleTrack(int i);
  external JSArray<JSObject>? get levels;
  external int get currentLevel;
  external set nextLevel(int i);
  external bool get autoLevelEnabled;
  external JSNumber? get bandwidthEstimate;
}

extension type _Words._(JSObject _) implements JSObject { external set enableAll(bool v); }

@JS('mpegts')
extension type _Ts._(JSObject _) implements JSObject {
  @JS('LoggingControl')
  external static _Words get words;
  external static bool isSupported();
  external static _Ts createPlayer(JSObject source, JSObject config);
  external void on(String event, JSFunction f);
  external void attachMediaElement(web.HTMLVideoElement v);
  external void detachMediaElement();
  external void load();
  external void unload();
  external void destroy();
  external JSObject? get mediaInfo;
}
