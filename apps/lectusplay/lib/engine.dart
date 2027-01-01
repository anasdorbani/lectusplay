import 'dart:async';

import 'package:flutter/widgets.dart';

import 'data.dart';
import 'parts.dart';
import 'skip.dart' show Chapter;
import 'subtitles.dart' show Lines, Said;

export 'skip.dart' show Chapter;

class Track {
  const Track(this.id, this.name);
  final String id, name;
}

enum Fit {
  whole('Fit', BoxFit.contain), fill('Zoom', BoxFit.cover), stretch('Stretch', BoxFit.fill), wide('16:9', BoxFit.contain, 16 / 9), old('4:3', BoxFit.contain, 4 / 3);
  const Fit(this.label, this.box, [this.ratio]);
  final String label;
  final BoxFit box;

  /// The picture is pulled to this shape, for services that send a wrong one.
  final double? ratio;
  static Fit of(String name) => values.where((f) => f.label == name).firstOrNull ?? whole;
}

/// How subtitles look, by the names of the TV app's choices.
class WordsLook {
  const WordsLook({this.size = 'Medium', this.color = 'White', this.back = 'Outline', this.place = 'Low'});
  final String size, color, back, place;
  static const sizes = ['Small', 'Medium', 'Large', 'Largest'], colors = ['White', 'Yellow', 'Green', 'Blue'], backs = ['Outline', 'Box', 'Shadow'], places = ['Low', 'High'];
  double get scale => switch (size) { 'Small' => .8, 'Large' => 1.25, 'Largest' => 1.6, _ => 1 };
  Color get ink => Color(switch (color) { 'Yellow' => 0xFFFFE45C, 'Green' => 0xFF9BE88A, 'Blue' => 0xFF9CD3FF, _ => 0xFFFFFFFF });
}

/// Plays one address at a time and hides the player library from the screens.
///
/// [open] returns once the request is on its way, clears [ended] and [failure], and puts [position] at the asked place.
/// [stop] must work at any moment, also while opening, and is done only when the connection to the service is closed.
abstract class Engine extends ChangeNotifier {
  /// The real player is plugged in here: `Engine.make = MpvEngine.new;`
  /// Dolby and DTS go as they are to an amplifier on HDMI or the optical output, which unpacks them itself. Only computers ask for it: Android knows what hangs on it.
  static bool untouched = false;
  static Engine Function() make = StillEngine.new;

  /// Those that play beside the [deck]: several channels at once.
  static final others = <Engine>{};

  /// How subtitles look, the same for whatever plays.
  static final look = ValueNotifier(const WordsLook());

  /// Makes the window of a computer fill the screen, or not. Plugged in together with the real player.
  static Future<void> Function(bool on)? fullScreen;

  Future<void> open(String url, Duration from, {bool live = false, String poster = '', Duration about = Duration.zero, Map<String, String> headers = const {}});
  Future<void> stop();
  void play();
  void pause();
  void seek(Duration to);

  Duration get position;
  Duration get length;

  /// On a channel: how far back it can be wound from here. Zero where the player keeps nothing.
  Duration get behind => Duration.zero;

  /// On a channel: how long after it was sent the picture is seen, by winding back or by a pause.
  Duration get late => Duration.zero;

  /// How much is already downloaded after [position].
  Duration get ahead;
  bool get playing;
  bool get waiting;
  bool get ended;

  /// What went wrong, as one plain sentence; null while all is well.
  String? get failure;

  /// Something worth knowing while it plays, such as sound that this device can't decode. Empty while there is nothing.
  String get note => '';

  Size? get size;
  double get frames;
  String get pictureCodec;
  String get soundCodec;

  /// Download speed in bits per second.
  int get bits;

  List<Track> get sounds;
  List<Track> get subtitles;
  Track? get sound;
  Track? get subtitle;
  void chooseSound(Track track);
  void chooseSubtitle(Track? track);

  /// Shows the lines of a file. They stand among [subtitles] from then on, as long as this film plays.
  void addSubtitle(Lines lines) {}

  /// What came with the address that is opened next: subtitles beside the film, and its chapters when the file itself has none.
  void beside(Extras? more, Map<String, String> headers) {}

  /// Later when positive.
  Duration get soundDelay => Duration.zero;
  set soundDelay(Duration v) {}
  Duration get subtitleDelay => Duration.zero;
  set subtitleDelay(Duration v) {}

  /// The pictures of different size a stream has; empty when there is only one. No [quality]: chosen by itself.
  List<Track> get qualities => const [];
  Track? get quality => null;
  void chooseQuality(Track? track) {}
  List<Chapter> get chapters => const [];

  /// Something else is opened next: its last picture stays until the new one is there. With [same] it is the same film, so subtitles that were added stay too.
  Future<void> hold({bool same = false}) async {}

  // ---- for the page about network and picture
  /// Bits a second, one number for each second of the last minute.
  List<double> get speeds => const [];

  /// How many bits a second the film itself has, 0 when nobody knows.
  int get needs => 0;

  /// Bytes that came, and the size of the file, 0 when it is not known.
  int get came => 0;
  int get bytes => 0;
  String get server => '';
  String get decoder => '';

  /// How often the picture had to wait, for how long in all, and how often the connection was lost.
  int get stops => 0;
  Duration get stopped => Duration.zero;
  int get cuts => 0;
  int get dropped => 0;

  /// Decibels louder than it comes.
  int get gain => 0;
  set gain(int v) {}
  double get volume;
  set volume(double v);
  double get speed;
  set speed(double v);
  Fit get fit;
  set fit(Fit v);

  bool get canFloat;
  bool get floating => false;
  Future<void> float();

  /// The name of another screen that has the picture now, such as an Apple TV; "" while it is here.
  String get elsewhere => '';

  /// The bare picture, no controls. The stream goes on when it moves to another page,
  /// and it may be shown in two places for a moment, while a small picture grows to the full screen.
  /// Without [fit] it follows the viewer's choice in [Engine.fit].
  Widget view({BoxFit? fit});
  Widget picture() => view();
}

/// Says to the picture inside it how much of its bottom is under controls, so the subtitles go above them.
class Covered extends InheritedWidget {
  const Covered(this.by, {super.key, required super.child});
  final double by;
  static double of(BuildContext context) => context.dependOnInheritedWidgetOfExactType<Covered>()?.by ?? 0;
  @override
  bool updateShouldNotify(Covered old) => old.by != by;
}

/// The address of a title for a player that cannot take every kind of file.
typedef Way = ({String url, Map<String, String> headers});

/// The one thing that plays. The service allows a single connection, so the old one is always closed before the next opens.
class Deck extends ChangeNotifier {
  Engine? engine;
  Playing? playing;

  /// The Live screen waits below the player and takes the engine back.
  bool kept = false;

  Playing? _open;
  bool _still = false;
  final _old = <Engine>[];
  bool _busy = false, _gone = false;

  /// Done when nothing is left open from before what is asked for now.
  Future<void> quiet() async { while (_busy) { await Future<void>.delayed(const Duration(milliseconds: 20)); } }

  /// The engine is playing what was asked for last, not still closing what came before.
  bool get ready => playing != null && identical(_open, playing);

  bool has(Playing s) => playing != null && (identical(playing, s) || s.live && playing!.live && playing!.url == s.url && playing!.channel?.id == s.channel?.id);

  /// With [still] it opens but waits for somebody to press play.
  void play(Playing s, {bool still = false}) {
    playing = s;
    _still = still;
    _first = _at = null;
    engine ??= Engine.make();
    _tell();
    _work();
  }

  // ---- in another player for a while, which is there for AirPlay
  Future<Way> Function(Playing)? _through;
  Way? _first;
  Duration? _at;

  /// A word for whoever watches, about what just happened here; read once.
  String _word = '';
  String get word { final w = _word; _word = ''; return w; }

  /// What plays goes on in an engine of [make], from where it is, and what is played after it too: [through] says how that one gets it, [first] is the answer for what plays now.
  void over(Engine Function() make, Way first, Future<Way> Function(Playing) through) { if (engine == null) return; _through = through; _first = first; _swap(make()); }

  /// It goes on in the usual one.
  void back([String why = '']) { if (_through == null) return; _through = _first = null; _word = why; _swap(Engine.make()); }

  void _swap(Engine to) {
    final was = engine!, s = playing!;
    _still = !was.playing && !was.waiting;
    if (!s.live) { _at = was.position > Duration.zero ? was.position : null; to.speed = was.speed; }
    to..volume = was.volume..fit = was.fit;
    _old.add(was);
    engine = to; _open = null;
    _tell();
    _work();
  }

  /// Takes over an engine that already plays [s], without opening it again.
  void adopt(Engine e, Playing s) {
    if (!identical(engine, e)) {
      if (engine != null) _old.add(engine!);
      engine = e; playing = _open = s;
      _work();
    }
    _tell();
  }

  void close([Playing? only]) {
    if (engine == null || only != null && !identical(playing, only)) return;
    _old.add(engine!);
    engine = playing = _open = null;
    _through = _first = _at = null;
    _tell();
    _work();
  }

  Future<void> _work() async {
    if (_busy) return;
    _busy = true;
    await Future<void>.value(); // never while the screens are being built
    while (_old.isNotEmpty || !identical(_open, playing)) {
      if (_old.isNotEmpty) {
        final e = _old.removeAt(0);
        await _stop(e);
        e.dispose();
      } else if (_open case final was?) {
        _open = null;
        final next = playing;
        if (next != null && !next.live && !was.live) await engine!.hold(same: next.item != null && next.item?.id == was.item?.id && next.episode?.season == was.episode?.season && next.episode?.number == was.episode?.number).timeout(const Duration(milliseconds: 600), onTimeout: () {}).catchError((_) {});
        await _stop(engine!);
      } else {
        final s = _open = playing!;
        var (:url, :headers) = (url: s.url, headers: s.headers);
        if (_through case final way?) {
          try { (:url, :headers) = _first ?? await way(s); } catch (_) {
            // This one only goes the usual way.
            if (engine != null && identical(s, playing)) { _through = null; _old.add(engine!); engine = Engine.make(); _tell(); }
          }
          _first = null;
          if (engine == null || !identical(s, playing)) continue;
        }
        final from = _at ?? s.from;
        _at = null;
        final wide = s.item?.wide ?? '';
        engine!.gain = s.gain;
        engine!.beside(s.more, headers);
        unawaited(engine!.open(url, from, live: s.live, poster: s.channel?.picture ?? (wide.isEmpty ? s.episode?.picture ?? '' : wide), about: Duration(minutes: s.episode?.minutes ?? s.item?.minutes ?? 0), headers: headers));
        if (_still) engine!.pause();
      }
    }
    _busy = false;
    _tell();
  }

  Future<void> _stop(Engine e) async {
    try {
      await e.stop();
    } catch (x) {
      debugPrint('stopping: $x');
    }
  }

  /// Something about the window changed, such as the small picture over other apps.
  void stir() => _tell();

  // Later, because a screen may start or stop playing while it is being built or taken down.
  void _tell() => scheduleMicrotask(() { if (!_gone) notifyListeners(); });

  @override
  void dispose() { _gone = true; super.dispose(); }
}

Deck deck = Deck();

/// Stands in for a film in the pictures and tests: a still picture and a clock that moves.
class StillEngine extends Engine {
  Timer? _clock;
  String _poster = '';
  @override
  int gain = 0;
  bool _live = false, _on = false, _ended = false;
  Duration _at = Duration.zero, _length = Duration.zero;
  Track? _sound = const Track('1', 'English, stereo'), _subtitle;
  double _volume = 1, _speed = 1;
  Lines? _lines;
  bool _given = false;
  Duration _soundDelay = Duration.zero, _wordsDelay = Duration.zero;
  Fit _fit = Fit.whole;

  @override
  List<Chapter> chapters = const [];
  @override
  void beside(Extras? more, Map<String, String> headers) => chapters = [for (final (ms, name) in more?.chapters ?? const <(int, String)>[]) Chapter(Duration(milliseconds: ms), name)];

  @override
  Future<void> open(String url, Duration from, {bool live = false, String poster = '', Duration about = Duration.zero, Map<String, String> headers = const {}}) async {
    _live = live; _poster = poster; _ended = false; _at = from;
    _length = live ? Duration.zero : about > Duration.zero ? about : const Duration(minutes: 90);
    play();
  }

  @override
  Future<void> stop() async => pause();
  @override
  void play() {
    _on = true;
    _clock ??= Timer.periodic(const Duration(milliseconds: 250), (_) => _go(_at + const Duration(milliseconds: 250) * _speed));
    notifyListeners();
  }

  @override
  void pause() { _on = false; _clock?.cancel(); _clock = null; notifyListeners(); }
  @override
  void seek(Duration to) { _ended = false; _go(to); }
  void _go(Duration to) {
    _at = to < Duration.zero ? Duration.zero : to;
    if (!_live && _at >= _length) { _at = _length; _ended = true; return pause(); }
    notifyListeners();
  }

  @override
  void dispose() { _clock?.cancel(); super.dispose(); }

  @override
  Duration get position => _at;
  @override
  Duration get length => _length;
  @override
  Duration get ahead { final left = _length - _at; const most = Duration(minutes: 22, seconds: 20); return _live ? const Duration(seconds: 12) : left < most ? left : most; }
  @override
  bool get playing => _on;
  @override
  bool get waiting => false;
  @override
  bool get ended => _ended;
  @override
  String? get failure => null;
  @override
  Size? get size => const Size(1920, 1080);
  @override
  double get frames => 24;
  @override
  String get pictureCodec => 'H.264';
  @override
  String get soundCodec => 'AAC';
  @override
  int get bits => 6200000;
  @override
  List<Track> get sounds => const [Track('1', 'English, stereo'), Track('2', 'French, 5.1')];
  @override
  List<Track> get subtitles => [const Track('1', 'English'), const Track('2', 'French'), if (_lines != null) Track('own', _lines!.name)];
  @override
  Track? get sound => _sound;
  @override
  Track? get subtitle => _given ? Track('own', _lines!.name) : _subtitle;
  @override
  void chooseSound(Track track) { _sound = track; notifyListeners(); }
  @override
  void chooseSubtitle(Track? track) { _given = track?.id == 'own'; _subtitle = _given ? null : track; notifyListeners(); }
  @override
  void addSubtitle(Lines lines) { _lines = lines; _given = true; notifyListeners(); }
  @override
  Duration get soundDelay => _soundDelay;
  @override
  set soundDelay(Duration v) { _soundDelay = v; notifyListeners(); }
  @override
  Duration get subtitleDelay => _wordsDelay;
  @override
  set subtitleDelay(Duration v) { _wordsDelay = v; notifyListeners(); }
  @override
  List<double> get speeds => [for (var i = 0; i < 60; i++) i < 12 ? 24e6 - i * 4e5 : 5e6 + (i * 37 % 11) * 6e5];
  @override
  int get needs => 4800000;
  @override
  int get came => 412000000;
  @override
  int get bytes => 2310000000;
  @override
  String get server => 'tv.example.com';
  @override
  String get decoder => 'hardware';
  @override
  double get volume => _volume;
  @override
  set volume(double v) { _volume = v; notifyListeners(); }
  @override
  double get speed => _speed;
  @override
  set speed(double v) { _speed = v; notifyListeners(); }
  @override
  Fit get fit => _fit;
  @override
  set fit(Fit v) { _fit = v; notifyListeners(); }
  @override
  bool get canFloat => true;
  @override
  Future<void> float() async {}
  @override
  Widget view({BoxFit? fit}) => ListenableBuilder(listenable: this, builder: (_, _) => Stack(fit: StackFit.expand, children: [
    Pic(_poster, other: const SizedBox.expand()),
    if (_given) Spoken(_lines!.at((_at - _wordsDelay).inMilliseconds)) else if (_subtitle != null) const Spoken([Said(0, 1, 'The sea keeps its own time.')]),
  ]));
}

/// The words of a film, over the picture and never cut by its edge, as the viewer wants them to look.
class Spoken extends StatelessWidget {
  const Spoken(this.said, {super.key});
  final List<Said> said;
  @override
  Widget build(BuildContext context) => said.isEmpty ? const SizedBox.shrink() : ValueListenableBuilder(valueListenable: Engine.look, builder: (context, look, _) => LayoutBuilder(builder: (context, box) {
    final high = (box.maxHeight * .055).clamp(9.0, 64.0) * look.scale, edge = box.maxHeight * (look.place == 'High' ? .16 : .06), covered = Covered.of(context);
    Widget words(bool above) {
      final text = [for (final s in said) if (s.above == above) s.text].join('\n');
      if (text.isEmpty) return const SizedBox.shrink();
      final plain = Text(text, textAlign: TextAlign.center, textScaler: TextScaler.noScaling, textDirection: _rightToLeft.hasMatch(text) ? TextDirection.rtl : TextDirection.ltr, style: TextStyle(
        fontFamily: 'Schibsted', fontSize: high, height: 1.25, fontWeight: FontWeight.w600, color: look.ink, decoration: TextDecoration.none, shadows: switch (look.back) {
          'Box' => null,
          'Shadow' => [Shadow(offset: Offset(high / 14, high / 14), blurRadius: high / 5)],
          _ => [for (final (x, y) in const [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]) Shadow(offset: Offset(x, y) * (high / 22), blurRadius: high / 14)],
        }));
      return AnimatedPadding(
        duration: const Duration(milliseconds: 180), curve: Curves.easeOut, padding: EdgeInsets.fromLTRB(box.maxWidth * .05, box.maxHeight * .06, box.maxWidth * .05, above || covered < edge ? edge : covered),
        child: Align(alignment: above ? Alignment.topCenter : Alignment.bottomCenter, child: look.back != 'Box' ? plain : DecoratedBox(decoration: BoxDecoration(color: const Color(0xB3000000), borderRadius: BorderRadius.circular(high / 4)), child: Padding(padding: EdgeInsets.symmetric(horizontal: high * .4, vertical: high * .12), child: plain))));
    }
    return Stack(fit: StackFit.expand, children: [words(true), words(false)]);
  }));
  static final _rightToLeft = RegExp(r'^[^\p{L}]*[\p{Script=Arabic}\p{Script=Hebrew}]', unicode: true);
}
