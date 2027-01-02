import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../engine.dart';
import '../keys.dart';
import '../subtitles.dart' show Said;
import 'steady.dart';

/// Android: Media3 (ExoPlayer) in Players.kt, which decodes with what the phone has. It draws into a texture.
class Media3Engine extends Steady {
  Media3Engine() : _id = ++_last { _all[_id] = this; }

  static const _channel = MethodChannel('lectusplay/player'), _window = MethodChannel('lectusplay/float');
  static final _all = <int, Media3Engine>{};
  static int _last = 0;
  static bool _canFloat = false, _floating = false;

  static void start() {
    Engine.make = Media3Engine.new;
    _channel.setMethodCallHandler((c) async { final m = c.arguments as Map; _all[m['id']]?._told(c.method, m); });
    _window.setMethodCallHandler((c) async {
      if (c.method != 'changed') return;
      _floating = c.arguments == true;
      for (final e in _all.values) { e.notifyListeners(); }
      deck.stir();
    });
    _window.invokeMethod<bool>('can').then((v) => _canFloat = v ?? false, onError: (_) {});
  }

  final int _id;
  int? _texture;
  final _words = ValueNotifier<_Said>((text: '', above: '', pictures: const []));
  Size? _size;
  double _frames = 0;
  int _bits = 0, _dropped = 0;
  String _picture = '', _heard = '', _note = '', _decoder = '', _picked = '';
  List<_Media> _sounds = const [], _subtitles = const [], _pictures = const [];
  List<Chapter> _chapters = const [];
  bool _gone = false;

  Future<T?> _ask<T>(String what, [Map<String, Object?> more = const {}]) => _channel.invokeMethod<T>(what, {'id': _id, ...more});
  void _tell(String what, [Map<String, Object?> more = const {}]) { if (_texture != null && !_gone) unawaited(_ask<void>(what, more).catchError((_) {})); }

  void _told(String what, Map m) {
    if (_gone || url.isEmpty) return;
    Duration ms(Object? v) => Duration(milliseconds: (v as num?)?.toInt() ?? 0);
    List<_Media> list(Object? v) => [for (final t in (v as List).cast<Map>()) _Media(t)];
    switch (what) {
      case 'tick':
        _bits = m['bits'] as int;
        _dropped = m['dropped'] as int? ?? 0;
        measured(_bits, .25);
        at(position: ms(m['position']), length: live ? null : ms(m['length']), ahead: ms(m['ahead']), behind: ms(m['back'] ?? 0));
      case 'picture': pictured();
      case 'waits': waits(m['on'] as bool);
      case 'on': if (on != m['on']) { on = m['on'] as bool; notifyListeners(); }                  // headphones pulled out, a call, or the buttons of a headset
      case 'key': if (identical(deck.engine, this)) { Keys.press(m['what'] as String, m['on']); } else if (m['on'] case final bool b) { b ? play() : pause(); }
      case 'facts':
        final w = (m['width'] as num).toDouble(), h = (m['height'] as num).toDouble();
        _size = w > 0 && h > 0 ? Size(w, h) : null;
        _frames = (m['frames'] as num).toDouble(); _picture = m['picture'] as String; _heard = m['sound'] as String; _decoder = m['decoder'] as String? ?? '';
        notifyListeners();
      case 'tracks':
        _sounds = list(m['sounds']); _subtitles = list(m['subtitles']); _pictures = list(m['pictures'] ?? const <Object?>[]);
        _note = m['mute'] == true ? 'This phone can’t play the sound of this one. Another version may work.' : '';
        notifyListeners();
      case 'words':
        _words.value = (text: m['text'] as String, above: m['above'] as String, pictures: [for (final p in (m['pictures'] as List).cast<Map>()) (png: p['png'] as Uint8List, box: Rect.fromLTWH((p['x'] as num).toDouble(), (p['y'] as num).toDouble(), (p['w'] as num).toDouble(), (p['h'] as num).toDouble()))]);
      case 'chapters':
        _chapters = [for (final c in (m['all'] as List).cast<Map>()) Chapter(ms(c['at']), c['name'] as String)];
        notifyListeners();
      case 'ended': finished();
      case 'lost': lost(code: m['code'] as int, strange: m['strange'] as bool);
    }
  }

  @override
  Future<void> load(Duration from) async {
    _size = null; _frames = 0; _bits = 0; _dropped = 0; _picture = _heard = _note = _decoder = _picked = ''; _sounds = _subtitles = _pictures = const []; _chapters = const [];
    _words.value = (text: '', above: '', pictures: const []);
    _texture ??= await _ask<int>('make');
    final p = deck.playing;
    await _ask<void>('open', {'url': url, 'from': from.inMilliseconds, 'live': live, 'headers': headers, 'on': on, 'speed': live ? 1.0 : speed, 'volume': volume, 'gain': gain,
      'soundLanguage': Steady.soundLanguage, 'subtitleLanguage': Steady.subtitleLanguage, 'title': p?.title ?? 'LectusPlay', 'note': p?.note ?? '', 'soundDelay': soundDelay.inMilliseconds, 'wordsDelay': subtitleDelay.inMilliseconds});
  }

  @override
  Future<void> unload() async {
    _words.value = (text: '', above: '', pictures: const []);
    if (_texture != null) await _ask<void>('stop');
  }

  /// The texture shows its last picture until there is another one; only its shape has to be remembered.
  Size? _before;
  @override
  Future<void> keep() async => _before = _size ?? _before;
  @override
  void run(bool on) => _tell('run', {'on': on});
  @override
  void jump(Duration to) => _tell('seek', {'to': to.inMilliseconds});
  @override
  void loudness(double v) => _tell('volume', {'v': v, 'gain': gain});
  @override
  void pace(double v) => _tell('speed', {'v': v});
  @override
  void shiftSound(Duration by) => _tell('delay', {'sound': by.inMilliseconds, 'words': subtitleDelay.inMilliseconds});
  @override
  void shiftWords(Duration by) => _tell('delay', {'sound': soundDelay.inMilliseconds, 'words': by.inMilliseconds});

  List<Track> _named(List<_Media> l, bool sound) => [for (final (i, t) in l.indexed) Track(t.key, trackName(t.language, t.title, t.channels, i + 1, sound: sound))];
  Track? _now(List<_Media> l, bool sound) { final i = l.indexWhere((t) => t.on); return i < 0 ? null : _named(l, sound)[i]; }
  @override
  List<Track> get sounds => _named(_sounds, true);
  @override
  List<Track> get subtitles => [..._named(_subtitles, false), ...added];
  @override
  Track? get sound => _now(_sounds, true);
  @override
  Track? get subtitle => addedOn ? addedNow : _now(_subtitles, false);
  @override
  void chooseSound(Track track) { Steady.soundLanguage = _sounds.where((t) => t.key == track.id).firstOrNull?.language ?? ''; _tell('sound', {'key': track.id}); }
  @override
  void chooseSubtitle(Track? track) { if (choseAdded(track)) return _tell('subtitle', {'key': null}); Steady.subtitleLanguage = _subtitles.where((t) => t.key == track?.id).firstOrNull?.language ?? ''; _tell('subtitle', {'key': track?.id}); }

  @override
  List<Track> get qualities { final l = [..._pictures]..sort((a, b) => b.high != a.high ? b.high - a.high : b.bits - a.bits); return l.length < 2 ? const [] : [for (final t in l) Track(t.key, sizeName(t.high, t.bits))]; }
  @override
  Track? get quality => qualities.where((t) => t.id == _picked).firstOrNull;
  @override
  void chooseQuality(Track? track) { _picked = track?.id ?? ''; _tell('quality', {'key': track?.id}); notifyListeners(); }
  @override
  List<Chapter> get chapters => chaptersOr(_chapters);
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
  String get pictureCodec => _picture.isEmpty ? '' : codecName(_picture);
  @override
  String get soundCodec => _heard.isEmpty ? '' : codecName(_heard);
  @override
  String get note => _note;
  @override
  bool get canFloat => _canFloat;
  @override
  bool get floating => _floating;
  @override
  Future<void> float() => _window.invokeMethod<bool>('float');

  @override
  Widget view({BoxFit? fit}) => ListenableBuilder(listenable: this, builder: (_, _) {
    final id = _texture, real = _size ?? _before ?? const Size(16, 9), ratio = fit == null ? this.fit.ratio : null, size = ratio == null ? real : Size(real.height * ratio, real.height);
    if (id == null || !shown && !held) return const SizedBox.expand();
    return Stack(fit: StackFit.expand, children: [
      ClipRect(child: FittedBox(fit: fit ?? this.fit.box, clipBehavior: Clip.hardEdge, child: SizedBox.fromSize(size: size, child: Texture(textureId: id)))),
      ValueListenableBuilder(valueListenable: _words, builder: (_, said, _) => Stack(fit: StackFit.expand, children: [
        if (said.pictures.isNotEmpty) FittedBox(child: SizedBox.fromSize(size: size, child: Stack(children: [
          for (final p in said.pictures) Positioned(left: p.box.left * size.width, top: p.box.top * size.height, width: p.box.width * size.width, height: p.box.height * size.height, child: Image.memory(p.png, fit: BoxFit.fill, gaplessPlayback: true)),
        ]))),
        Spoken([if (said.above.isNotEmpty) Said(0, 1, said.above, above: true), if (said.text.isNotEmpty) Said(0, 1, said.text)]),
      ])),
      addedWords(),
    ]);
  });

  @override
  void dispose() {
    _tell('free');
    _gone = true;
    _all.remove(_id);
    super.dispose();
    _words.dispose();
  }
}

typedef _Said = ({String text, String above, List<({Uint8List png, Rect box})> pictures});

class _Media {
  _Media(Map m) : key = m['key'] as String, language = m['language'] as String, title = m['title'] as String, channels = m['channels'] as int, high = m['high'] as int? ?? 0, bits = m['bits'] as int? ?? 0, on = m['on'] as bool;
  final String key, language, title;
  final int channels, high, bits;
  final bool on;
}
