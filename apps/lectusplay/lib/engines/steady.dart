import 'dart:async';
import 'dart:io';

import 'package:flutter/widgets.dart';

import '../data.dart' show BesideOf, Extras;
import '../engine.dart';
import '../subtitles.dart' show Lines, Said, fetched;

/// What both real players need: one connection at a time, a lost one opened again at the same place,
/// a picture that stands still noticed, and one plain sentence when nothing helps.
/// A player only has to load, unload and tell what it sees.
abstract class Steady extends Engine {
  /// Answers that services give when all screens are in use. All but the last three can also be a plain no.
  static const _refused = {401, 403, 405, 406, 456, 461, 429, 458, 509}, _crowded = {429, 458, 509};

  /// The languages chosen last, for whatever is opened next. Empty subtitles: off.
  static String soundLanguage = '', subtitleLanguage = '';

  @protected
  String url = '';
  @protected
  Map<String, String> headers = const {};
  @protected
  bool live = false;

  /// The viewer wants it to play, whether or not it can just now.
  @protected
  bool on = false;

  int _turn = 0, _tries = 0, _gain = 0;
  bool _pictured = false, _was = false, _busy = false, _ended = false;
  String? _failure;
  Duration _at = Duration.zero, _length = Duration.zero, _ahead = Duration.zero, _behind = Duration.zero;
  Timer? _again, _watch, _soon;
  Future<void> _line = Future.value();
  final _sought = Stopwatch()..start(), _still = Stopwatch(), _well = Stopwatch(), _refusing = Stopwatch();
  final _waited = Stopwatch(), _since = Stopwatch()..start();
  final _speeds = <double>[];
  double _sum = 0, _parts = 0, _came = 0, _volume = 1, _speed = 1;
  int _stops = 0, _cuts = 0;
  Lines? _lines;
  bool _given = false, _same = false;
  Duration _wordsDelay = Duration.zero;
  static Duration _soundDelay = Duration.zero;
  Fit _fit = Fit.whole;

  // ---- what a player does
  /// Asks for [url] at a place and returns; what comes of it is told later.
  @protected
  Future<void> load(Duration from);

  /// Done when the connection is closed.
  @protected
  Future<void> unload();
  @protected
  void run(bool on);
  @protected
  void jump(Duration to);
  @protected
  void loudness(double v);
  @protected
  void pace(double v);

  /// The two below count from the picture: later when positive.
  @protected
  void shiftSound(Duration by) {}
  @protected
  void shiftWords(Duration by) {}

  /// Called before it is unloaded to make way for something else: keeps the last picture where the player would lose it.
  @protected
  Future<void> keep() async {}

  /// The last picture of what was there before is still on the screen.
  @protected
  bool held = false;

  // ---- what a player tells
  /// Numbers that move all the time.
  @protected
  void at({Duration? position, Duration? length, Duration? ahead, Duration? behind}) {
    if (url.isEmpty || _again != null || _ended || _failure != null) return;
    if (position != null && position != _at || ahead != null && ahead > _ahead) _still.reset();
    if (position != null && (position > Duration.zero || _pictured)) {
      _at = position;
      if (live) { final first = since - position; if (_first == null || first < _first!) _first = first; }
    }
    _length = length ?? _length;
    _ahead = ahead ?? _ahead;
    _behind = behind ?? _behind;
    if (position != null) _since.reset();
    _soon ??= Timer(const Duration(milliseconds: 200), () { _soon = null; notifyListeners(); });
  }

  @protected
  void waits(bool v) {
    if (v == _busy) return;
    _busy = v;
    if (v && _pictured && on && _sought.elapsed > const Duration(seconds: 2)) { _stops++; _waited.start(); } else { _waited.stop(); }
    notifyListeners();
  }

  /// How fast it came in during the last [seconds].
  @protected
  void measured(int bits, double seconds) { _sum += bits * seconds; _parts += seconds; _came += bits * seconds / 8; }

  /// The first picture, or the first sound where there is none.
  @protected
  void pictured() {
    if (_pictured || url.isEmpty) return;
    _pictured = _was = true;
    _first = null;
    _busy = held = false;
    _waited.stop();
    _still.reset();
    _refusing..stop()..reset();
    _well..reset()..start();
    notifyListeners();
    if (_beside.isNotEmpty) Timer(const Duration(milliseconds: 500), () { if (shown) _likeLast(); }); // by then the player knows those in the file
  }

  /// Nothing more comes. The end of a film, or a connection that was cut in the middle of one.
  @protected
  void finished() {
    if (url.isEmpty || _ended || _failure != null) return;
    final left = _length - _at;
    if (live || _length > Duration.zero && left > const Duration(seconds: 5) && left > _length * .02) return lost();
    if (_length > Duration.zero) _at = _length;
    _ended = true;
    on = false;
    notifyListeners();
  }

  /// [code] is the answer of the service, 0 without one, 204 when it said yes and then sent nothing.
  /// [strange]: it came, but this player can't show it.
  @protected
  void lost({int code = 0, bool strange = false}) {
    if (url.isEmpty || _failure != null || _again != null || _ended) return;
    if (_well.elapsed > const Duration(seconds: 20)) _tries = 0;
    _well..stop()..reset();
    if (_pictured) _cuts++;
    final no = _refused.contains(code);
    if (no) _refusing.start();
    // A service can go on counting a connection for a while after it was closed.
    // What has played before can be played: it only comes back broken, and for a channel that is worth some patience.
    final hopeless = strange && !_was && _tries > 0 || code == 404 || code == 410 || (no ? _refusing.elapsed > Duration(seconds: _crowded.contains(code) ? 60 : 12) : _tries >= (live && _was ? 7 : 4));
    if (hopeless) {
      _failure = _words(code, strange && !_was);
      on = _busy = false;
      notifyListeners();
      unawaited(_queue(unload));
      return;
    }
    final mine = _turn, wait = _tries == 0 && !no ? const Duration(milliseconds: 300) : Duration(seconds: 1 << _tries.clamp(0, 3));
    _tries++;
    _again = Timer(wait, () => _queue(() async {
      if (mine != _turn) return;
      if (shown && !live) { held = true; await keep(); }
      await unload();
      if (mine != _turn) return;
      _again = null;
      _pictured = false;
      _still.reset();
      try { await load(live ? Duration.zero : _at); } catch (_) { if (mine == _turn) lost(); }
    }));
    notifyListeners();
  }

  /// Opens the same again at this place, for a change the player can only make at the start.
  @protected
  void afresh() {
    if (url.isEmpty || _failure != null || _again != null) return;
    final mine = _turn;
    unawaited(_queue(() async {
      if (mine != _turn) return;
      if (shown && !live) { held = true; await keep(); }
      await unload();
      if (mine != _turn) return;
      _pictured = false; _busy = true;
      _still.reset();
      try { await load(live ? Duration.zero : _at); } catch (_) { if (mine == _turn) lost(); }
    }));
  }

  String _words(int code, bool strange) {
    if (strange) return live ? 'This channel can’t be played here.' : 'This can’t be played here. Another version may work.';
    if (_crowded.contains(code)) return 'Your TV service allows no more screens. Stop it on the other one, or try again in a few minutes.';
    if (_refused.contains(code)) return 'Your TV service said no. All your screens may be in use, or the subscription has ended.';
    if (code == 404 || code == 410 || live && code == 204) return live ? 'This channel isn’t sending a picture.' : 'Your TV service doesn’t have this any more. Another version may work.';
    if (code >= 500) return 'Your TV service has a problem. Try again in a few minutes.';
    if (!url.contains('://')) return 'The film on this device can’t be read. Download it again.';
    return 'Your TV service doesn’t answer. Check the internet, then try again.';
  }

  void _look() {
    _speeds.add(_parts > 0 ? _sum / _parts : 0);
    if (_speeds.length > 60) _speeds.removeAt(0);
    _sum = _parts = 0;
    if (!on || _failure != null || _again != null || _ended) { _still.reset(); return; }
    if (_still.elapsed > Duration(seconds: _pictured && live ? 10 : 25)) { _still.reset(); lost(); }
  }

  /// Loading and unloading one after the other, whatever is pressed meanwhile.
  Future<void> _queue(Future<void> Function() what) {
    final done = _line.then((_) => what());
    _line = done.catchError((Object e) => debugPrint('player: ${e.runtimeType}'));
    return done;
  }

  // ---- what the screens ask
  @override
  Future<void> open(String url, Duration from, {bool live = false, String poster = '', Duration about = Duration.zero, Map<String, String> headers = const {}}) async {
    final mine = ++_turn;
    _reset();
    if (!_same) { _lines = null; _given = false; _which = ''; _wordsDelay = Duration.zero; }
    _same = false;
    _speeds.clear(); _came = _sum = _parts = 0; _stops = _cuts = 0; _waited..stop()..reset();
    this.url = url; this.live = live; this.headers = headers;
    _at = from;
    on = _busy = true;
    _still..reset()..start();
    _watch ??= Timer.periodic(const Duration(seconds: 1), (_) => _look());
    notifyListeners();
    try {
      await _queue(() async { if (mine == _turn) await load(from); });
    } catch (_) {
      if (mine == _turn) lost();
    }
  }

  void _reset() {
    _again?.cancel(); _again = null;
    _tries = 0;
    _refusing..stop()..reset();
    _well..stop()..reset();
    _pictured = _was = _busy = _ended = false;
    _failure = null;
    _at = _length = _ahead = _behind = Duration.zero;
    url = '';
  }

  @override
  Future<void> hold({bool same = false}) async {
    _same = same;
    if (!shown) return;
    await keep();
    held = true;
  }

  @override
  Future<void> stop() {
    _turn++;
    _reset();
    on = false;
    _watch?.cancel(); _watch = null;
    notifyListeners();
    return _queue(unload);
  }

  @override
  void play() { if (url.isEmpty || _failure != null) return; on = true; _still.reset(); run(true); notifyListeners(); }
  @override
  void pause() { on = false; run(false); notifyListeners(); }
  @override
  void seek(Duration to) {
    if (url.isEmpty || _failure != null) return;
    _ended = false;
    _at = to < Duration.zero ? Duration.zero : to;
    _still.reset(); _since.reset(); _sought..reset()..start();
    if (_again == null) jump(_at);
    notifyListeners();
  }

  @override
  void dispose() {
    _turn++;
    for (final t in [_again, _watch, _soon]) { t?.cancel(); }
    super.dispose();
  }

  /// There is a picture of what was asked for, not still the one before.
  bool get shown => _pictured && url.isNotEmpty;

  // Where the clock stood when the channel was at 0. What is seen can't be later than what is loaded after it.
  Duration? _first;
  final _clock = Stopwatch()..start();
  @protected
  Duration get since => _clock.elapsed;
  @override
  Duration get late {
    if (!live || _failure != null || !shown || _first == null) return Duration.zero;
    final d = since - _at - _first!;
    return d < Duration.zero ? Duration.zero : d > _ahead ? _ahead : d;
  }

  @override
  Duration get position => _at;
  @override
  Duration get length => _length;
  /// Winding a channel back goes as far as the player has kept it.
  @override
  Duration get behind => live && _failure == null ? _behind : Duration.zero;
  @override
  Duration get ahead => _ahead;
  @override
  bool get playing => on && _failure == null;
  @override
  bool get waiting => _failure == null && !_ended && url.isNotEmpty && (_busy || !_pictured || _again != null);
  @override
  bool get ended => _ended;
  @override
  String? get failure => _failure;
  @override
  double get volume => _volume;
  @override
  set volume(double v) { _volume = v.clamp(0, 1); loudness(_volume); notifyListeners(); }
  @override
  int get gain => _gain;
  @override
  set gain(int v) { if (v == _gain) return; _gain = v; loudness(_volume); }
  @override
  double get speed => _speed;
  @override
  set speed(double v) { _speed = v; pace(v); notifyListeners(); }
  @override
  Fit get fit => _fit;
  @override
  set fit(Fit v) { _fit = v; notifyListeners(); }
  @override
  Duration get soundDelay => _soundDelay;
  @override
  set soundDelay(Duration v) { _soundDelay = v; shiftSound(v); notifyListeners(); }
  @override
  Duration get subtitleDelay => _wordsDelay;
  @override
  set subtitleDelay(Duration v) { _wordsDelay = v; shiftWords(v); notifyListeners(); }

  // ---- subtitles from a file: read by the app itself, so they are the same with every player
  static const _own = 'own';
  @protected
  List<Track> get added => [
    if (_lines case final l?) Track(_own, l.name),
    for (final (i, b) in _beside.indexed) Track('beside$i', trackName(b.language, b.name, 0, i + 1, sound: false)),
  ];

  // Files beside the film, from its server or its folder; each is fetched when it is chosen first.
  List<BesideOf> _beside = const [];
  List<Chapter> _besideChapters = const [];
  Map<String, String> _besideHeaders = const {};
  final _read = <String, Lines>{};
  String _which = '';

  /// The one of [added] that is shown.
  @protected
  Track? get addedNow => _given ? added.where((t) => t.id == _which).firstOrNull : null;
  Lines? get _saying => _which == _own ? _lines : _read[_which];

  @override
  void beside(Extras? more, Map<String, String> headers) {
    _beside = more?.subtitles ?? const []; _besideHeaders = headers; _read.clear();
    _besideChapters = [for (final (at, name) in more?.chapters ?? const <(int, String)>[]) Chapter(Duration(milliseconds: at), name)];
    if (_which != _own) { _given = false; _which = ''; }
  }

  /// The chapters of the file, or else those its server knows.
  @protected
  List<Chapter> chaptersOr(List<Chapter> own) => own.isEmpty ? _besideChapters : own;

  Future<void> _fetch(String id) async {
    final b = _beside[int.parse(id.substring(6))], mine = _beside;
    Lines? l;
    try {
      l = Lines.read(b.name, await _bytes(b.url).timeout(const Duration(seconds: 30)), language: b.language);
    } catch (_) { /* said below, without the address: it can have a key in it */ }
    if (!identical(mine, _beside)) return;
    if (l != null) { _read[id] = l; } else if (_which == id) { _given = false; _which = ''; debugPrint('player: subtitles beside it could not be read'); }
    notifyListeners();
  }

  Future<List<int>> _bytes(String at) async {
    if (fetched case final f?) return f(at);
    if (!at.startsWith(RegExp('https?://'))) return File(at).readAsBytes();
    final c = HttpClient(), to = Uri.parse(at), from = Uri.tryParse(url);
    try {
      final q = await c.getUrl(to);
      // The key of a server goes to that server only.
      _besideHeaders.forEach((k, v) { if (k == 'User-Agent' || from != null && to.host == from.host && to.port == from.port) q.headers.set(k, v); });
      final a = await q.close();
      if (a.statusCode != 200) throw const HttpException('no');
      return [for (final part in await a.toList()) ...part];
    } finally { c.close(force: true); }
  }

  /// The language that was chosen last can be one that only stands beside the film.
  void _likeLast() {
    if (subtitleLanguage.isEmpty || _given || subtitle != null) return;
    String named(String code) => _languages[code.toLowerCase().split('-').first] ?? code.toLowerCase();
    final i = _beside.indexWhere((b) => b.language.isNotEmpty && named(b.language) == named(subtitleLanguage));
    if (i >= 0) chooseSubtitle(added.firstWhere((t) => t.id == 'beside$i'));
  }

  @protected
  bool get addedOn => _given;

  /// True when the choice was one of [added], and the player has nothing to show.
  @protected
  bool choseAdded(Track? t) {
    _given = t != null && added.any((a) => a.id == t.id);
    _which = _given ? t!.id : '';
    if (_which.startsWith('beside')) {
      subtitleLanguage = _beside[int.parse(_which.substring(6))].language;
      if (!_read.containsKey(_which)) unawaited(_fetch(_which));
    }
    notifyListeners();
    return _given;
  }
  @override
  void addSubtitle(Lines lines) { _lines = lines; chooseSubtitle(added.first); }

  /// The place to the hundredth of a second: players tell it only now and then.
  Duration get moment => _at + (playing && !waiting && _since.elapsed < const Duration(seconds: 1) ? _since.elapsed * _speed : Duration.zero);
  @protected
  Widget addedWords() => _given && _saying != null ? _Reader(this, _saying!, key: ObjectKey(_saying)) : const SizedBox.shrink();

  @override
  List<double> get speeds => _speeds;
  @override
  int get came => _came.round();
  @override
  int get stops => _stops;
  @override
  Duration get stopped => _waited.elapsed;
  @override
  int get cuts => _cuts;
  @override
  String get server => Uri.tryParse(url)?.host ?? '';
  @override
  bool get canFloat => false;
  @override
  Future<void> float() async {}
}

/// "English, 5.1", from what the file says about a track.
String trackName(String language, String title, int channels, int number, {bool sound = true}) {
  final lang = _languages[language.toLowerCase().split('-').first] ?? '', words = title.trim();
  final name = words.isEmpty ? lang : lang.isEmpty || words.toLowerCase().contains(lang.toLowerCase()) ? words : '$lang, $words';
  final heard = switch (channels) { 1 => 'mono', 2 => 'stereo', 6 => '5.1', 7 => '6.1', 8 => '7.1', _ => '' };
  return [name.isEmpty ? '${sound ? 'Sound' : 'Subtitles'} $number' : name, if (sound && heard.isNotEmpty && !name.contains(RegExp('$heard|surround', caseSensitive: false))) heard].join(', ');
}

/// "1080p, 4.2 Mbit"
String sizeName(int high, int bits) => ['${high}p', if (bits > 0) '${(bits / 1e6).toStringAsFixed(1)} Mbit'].join(', ');

/// "HEVC", from the many names players have for the same thing.
String codecName(String raw) {
  final s = raw.toLowerCase();
  for (final (k, v) in const [('hevc', 'HEVC'), ('hvc', 'HEVC'), ('hev1', 'HEVC'), ('dolby-vision', 'Dolby Vision'), ('dvh', 'Dolby Vision'), ('h264', 'H.264'), ('avc', 'H.264'), ('av01', 'AV1'), ('av1', 'AV1'), ('vp9', 'VP9'), ('vp8', 'VP8'), ('mpeg2', 'MPEG-2'), ('mpeg4', 'MPEG-4'), ('mp4v', 'MPEG-4'),
      ('eac3', 'Dolby Digital Plus'), ('ac3', 'Dolby Digital'), ('ac4', 'Dolby AC-4'), ('truehd', 'Dolby TrueHD'), ('true-hd', 'Dolby TrueHD'), ('dts', 'DTS'), ('dca', 'DTS'), ('aac', 'AAC'), ('mp4a', 'AAC'), ('mp3', 'MP3'), ('mp2', 'MP2'), ('mpeg', 'MP3'), ('opus', 'Opus'), ('flac', 'FLAC'), ('vorbis', 'Vorbis'), ('pcm', 'PCM')]) {
    if (s.contains(k)) return v;
  }
  return raw.toUpperCase();
}

/// Two and three letters, in both of the ways some languages have.
const _languages = {
  'ar': 'Arabic', 'ara': 'Arabic', 'bg': 'Bulgarian', 'bul': 'Bulgarian', 'bs': 'Bosnian', 'bos': 'Bosnian', 'ca': 'Catalan', 'cat': 'Catalan', 'cs': 'Czech', 'ces': 'Czech', 'cze': 'Czech', 'da': 'Danish', 'dan': 'Danish',
  'de': 'German', 'deu': 'German', 'ger': 'German', 'el': 'Greek', 'ell': 'Greek', 'gre': 'Greek', 'en': 'English', 'eng': 'English', 'es': 'Spanish', 'spa': 'Spanish', 'et': 'Estonian', 'est': 'Estonian', 'eu': 'Basque', 'eus': 'Basque', 'baq': 'Basque',
  'fa': 'Persian', 'fas': 'Persian', 'per': 'Persian', 'fi': 'Finnish', 'fin': 'Finnish', 'fr': 'French', 'fra': 'French', 'fre': 'French', 'gl': 'Galician', 'glg': 'Galician', 'he': 'Hebrew', 'iw': 'Hebrew', 'heb': 'Hebrew', 'hi': 'Hindi', 'hin': 'Hindi',
  'hr': 'Croatian', 'hrv': 'Croatian', 'hu': 'Hungarian', 'hun': 'Hungarian', 'hy': 'Armenian', 'hye': 'Armenian', 'arm': 'Armenian', 'id': 'Indonesian', 'in': 'Indonesian', 'ind': 'Indonesian', 'is': 'Icelandic', 'isl': 'Icelandic', 'ice': 'Icelandic', 'it': 'Italian', 'ita': 'Italian',
  'ja': 'Japanese', 'jpn': 'Japanese', 'ka': 'Georgian', 'kat': 'Georgian', 'geo': 'Georgian', 'ko': 'Korean', 'kor': 'Korean', 'ku': 'Kurdish', 'kur': 'Kurdish', 'lt': 'Lithuanian', 'lit': 'Lithuanian', 'lv': 'Latvian', 'lav': 'Latvian', 'mk': 'Macedonian', 'mkd': 'Macedonian', 'mac': 'Macedonian',
  'ms': 'Malay', 'msa': 'Malay', 'may': 'Malay', 'nl': 'Dutch', 'nld': 'Dutch', 'dut': 'Dutch', 'no': 'Norwegian', 'nor': 'Norwegian', 'nb': 'Norwegian', 'nob': 'Norwegian', 'nn': 'Norwegian', 'pa': 'Punjabi', 'pan': 'Punjabi', 'pl': 'Polish', 'pol': 'Polish', 'pt': 'Portuguese', 'por': 'Portuguese',
  'ro': 'Romanian', 'ron': 'Romanian', 'rum': 'Romanian', 'ru': 'Russian', 'rus': 'Russian', 'sk': 'Slovak', 'slk': 'Slovak', 'slo': 'Slovak', 'sl': 'Slovenian', 'slv': 'Slovenian', 'sq': 'Albanian', 'sqi': 'Albanian', 'alb': 'Albanian', 'sr': 'Serbian', 'srp': 'Serbian', 'sv': 'Swedish', 'swe': 'Swedish',
  'ta': 'Tamil', 'tam': 'Tamil', 'te': 'Telugu', 'tel': 'Telugu', 'th': 'Thai', 'tha': 'Thai', 'tl': 'Filipino', 'fil': 'Filipino', 'tr': 'Turkish', 'tur': 'Turkish', 'uk': 'Ukrainian', 'ukr': 'Ukrainian', 'ur': 'Urdu', 'urd': 'Urdu', 'vi': 'Vietnamese', 'vie': 'Vietnamese', 'zh': 'Chinese', 'zho': 'Chinese', 'chi': 'Chinese',
};

/// Says the lines of a file at their time.
class _Reader extends StatefulWidget {
  const _Reader(this.engine, this.lines, {super.key});
  final Steady engine;
  final Lines lines;
  @override
  State<_Reader> createState() => _ReaderState();
}

class _ReaderState extends State<_Reader> {
  late final Timer clock;
  List<Said> now = const [];
  @override
  void initState() { super.initState(); clock = Timer.periodic(const Duration(milliseconds: 50), (_) => _look()); _look(); }
  @override
  void dispose() { clock.cancel(); super.dispose(); }
  void _look() {
    final l = widget.lines.at((widget.engine.moment - widget.engine.subtitleDelay).inMilliseconds);
    if (l.length != now.length || l.isNotEmpty && !identical(l.first, now.first)) { now = l; if (mounted) setState(() {}); }
  }

  @override
  Widget build(BuildContext context) => Spoken(now);
}
