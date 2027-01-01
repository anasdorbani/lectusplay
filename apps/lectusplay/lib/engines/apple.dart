import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../engine.dart';
import '../look.dart';
import '../parts.dart' show Ic;
import 'steady.dart';

/// Apple's own player (Away.swift), only while it is needed: for AirPlay, and for the small window of an iPhone. The deck gives it what plays with [Deck.over], and takes it back when the picture is here again.
class AppleEngine extends Steady {
  AppleEngine() { _now = this; }
  static const _line = MethodChannel('lectusplay/apple');
  static AppleEngine? _now;
  static AppLifecycleListener? _life;

  /// Whether this device has AirPlay, and a small window by Apple.
  static bool can = false, floats = false;
  static bool get _apple => !kIsWeb && const {TargetPlatform.iOS, TargetPlatform.macOS}.contains(defaultTargetPlatform);
  static void start() {
    if (!_apple) return;
    _line.setMethodCallHandler((c) async => _now?._told(c.method, c.arguments as Map? ?? const {}));
    _line.invokeMethod<Map>('can').then((m) { can = m?['air'] == true; floats = m?['float'] == true; deck.stir(); }, onError: (_) {});
  }

  /// Opens Apple's list of screens. Without a choice it all goes back to the usual player.
  static void pick() => _line.invokeMethod<void>('pick').ignore();

  Size? _size;
  double _frames = 0;
  int _bits = 0;
  String _picture = '', _heard = '', _name = '';
  bool _floating = false, _gone = false, _was = false;
  List<({String key, String language, String title, bool on})> _sounds = const [], _words = const [];
  Timer? _patience;

  void _told(String what, Map<dynamic, dynamic> m) {
    if (_gone || url.isEmpty && what != 'picked') return;
    Duration s(Object? v) => Duration(milliseconds: (((v as num?) ?? 0) * 1000).round());
    List<({String key, String language, String title, bool on})> list(Object? v) => [for (final t in (v as List).cast<Map>()) (key: t['key'] as String, language: t['language'] as String, title: t['title'] as String, on: t['on'] as bool)];
    switch (what) {
      case 'tick':
        _bits = (m['bits'] as num).clamp(0, 1 << 40).toInt();
        measured(_bits, .25);
        at(position: s(m['position']), length: live ? null : s(m['length']), ahead: s(m['ahead']), behind: s(m['back']));
      case 'picture': _patience?.cancel(); pictured();
      case 'waits': waits(m['on'] as bool);
      case 'on': if (on != m['on']) { on = m['on'] as bool; notifyListeners(); }
      case 'facts':
        final w = (m['width'] as num).toDouble(), h = (m['height'] as num).toDouble();
        if (w > 0 && h > 0) _size = Size(w, h);
        _frames = (m['frames'] as num).toDouble(); _picture = m['picture'] as String; _heard = m['sound'] as String;
        notifyListeners();
      case 'tracks': _sounds = list(m['sounds']); _words = list(m['words']); notifyListeners();
      case 'ended': finished();
      case 'lost': if (shown) { lost(code: m['code'] as int, strange: m['strange'] as bool); } else { _cannot(); }
      case 'away':
        final was = _name;
        _name = m['name'] as String;
        if (_name.isNotEmpty) _was = true;
        if (_name != was) { notifyListeners(); deck.stir(); }
        if (_name.isEmpty && was.isNotEmpty) _return();
      case 'picked': _return();
      case 'float':
        _floating = m['on'] as bool;
        if (_floating) _was = true;
        notifyListeners(); deck.stir();
        if (!_floating) _return(m['failed'] == true ? 'The small window did not open.' : '');
    }
  }

  void _cannot() => _back(_was ? 'This one cannot be played there. It goes on here.' : 'This one only plays here, not over AirPlay or in the small window.');

  /// Nothing of this player is needed any more. The usual one needs the app in front.
  void _return([String why = '']) { if (_name.isEmpty && !_floating) _back(why); }
  void _back(String why) {
    if (_gone || !identical(deck.engine, this)) return;
    if (WidgetsBinding.instance.lifecycleState case null || AppLifecycleState.resumed) { _life?.dispose(); _life = null; return deck.back(why); }
    _life?.dispose();
    _life = AppLifecycleListener(onResume: () { _life?.dispose(); _life = null; if (_name.isEmpty && !_floating) _back(why); });
  }

  Future<void> _ask(String what, [Map<String, Object?> more = const {}]) => _line.invokeMethod<void>(what, more);
  void _tell(String what, [Map<String, Object?> more = const {}]) { if (!_gone) _ask(what, more).ignore(); }
  static double _s(Duration d) => d.inMilliseconds / 1000;

  @override
  Future<void> load(Duration from) async {
    _bits = 0; _picture = _heard = ''; _sounds = _words = const [];
    _patience?.cancel();
    _patience = Timer(const Duration(seconds: 25), () { if (!shown) _cannot(); });
    await _ask('open', {'url': url, 'from': _s(from), 'live': live, 'headers': headers, 'on': on, 'speed': live ? 1.0 : speed, 'volume': volume});
  }
  @override
  Future<void> unload() async { _patience?.cancel(); await _ask('stop'); }
  @override
  Future<void> keep() async {}
  @override
  void run(bool on) => _tell('run', {'on': on});
  @override
  void jump(Duration to) => _tell('seek', {'to': _s(to)});
  @override
  void loudness(double v) => _tell('volume', {'v': v});
  @override
  void pace(double v) => _tell('speed', {'v': v});
  @override
  void shiftSound(Duration by) {}
  @override
  void shiftWords(Duration by) {}

  List<Track> _named(List<({String key, String language, String title, bool on})> l, bool sound) => [for (final (i, t) in l.indexed) Track(t.key, trackName(t.language, t.title, 0, i + 1, sound: sound))];
  @override
  List<Track> get sounds => _named(_sounds, true);
  @override
  List<Track> get subtitles => [..._named(_words, false), ...added];
  @override
  Track? get sound { final i = _sounds.indexWhere((t) => t.on); return i < 0 ? null : sounds[i]; }
  @override
  Track? get subtitle { if (addedOn) return addedNow; final i = _words.indexWhere((t) => t.on); return i < 0 ? null : subtitles[i]; }
  @override
  void chooseSound(Track track) => _tell('sound', {'key': track.id});
  @override
  void chooseSubtitle(Track? track) => _tell('words', {'key': choseAdded(track) ? null : track?.id});

  @override
  Size? get size => _size;
  @override
  double get frames => _frames;
  @override
  int get bits => _bits;
  @override
  String get decoder => 'Apple';
  @override
  String get pictureCodec => _picture.isEmpty ? '' : codecName(_picture);
  @override
  String get soundCodec => _heard.isEmpty ? '' : codecName(_heard);
  @override
  bool get canFloat => floats;
  @override
  bool get floating => _floating;
  @override
  Future<void> float() => _ask('float', const {'on': true});
  @override
  String get elsewhere => _name;

  @override
  Widget view({BoxFit? fit}) => ListenableBuilder(listenable: this, builder: (_, _) => Stack(fit: StackFit.expand, children: [
    if (_apple) IgnorePointer(child: defaultTargetPlatform == TargetPlatform.iOS ? const UiKitView(viewType: 'lectusplay/apple-picture') : const AppKitView(viewType: 'lectusplay/apple-picture')),
    if (_name.isNotEmpty || _floating) Elsewhere(_name) else addedWords(),
  ]));

  @override
  void dispose() {
    _tell('stop');
    _gone = true;
    _patience?.cancel();
    if (identical(_now, this)) _now = null;
    super.dispose();
  }
}

/// In the place of the picture while it is on another screen, or with '' in the small window.
class Elsewhere extends StatelessWidget {
  const Elsewhere(this.name, {super.key});
  final String name;
  @override
  Widget build(BuildContext context) => ColoredBox(color: const Color(0xFF000000), child: Align(alignment: const Alignment(0, -.45), child: Padding(padding: const EdgeInsets.all(24), child: Column(mainAxisSize: MainAxisSize.min, children: [
    Ic(name.isEmpty ? 'popup' : 'airplay', size: 40, color: Hue.soft), const SizedBox(height: 14),
    Text(name.isEmpty ? 'In the small window' : name == 'AirPlay' ? 'Plays over AirPlay' : 'Plays on $name', textAlign: TextAlign.center, style: type(20, 700)),
  ]))));
}
