import 'dart:math' as math;

/// Where a named part of the file begins.
class Chapter {
  const Chapter(this.at, this.name);
  final Duration at;
  final String name;
}

enum Skip {
  intro('Skip intro'), recap('Skip recap'), credits('Skip credits');
  const Skip(this.words);
  final String words;
}

/// The intro, the recap and the credits of a film or an episode: where they are, in ms. Never guessed. The same rules as Parts.java of the TV app.
class Part {
  const Part(this.kind, this.from, this.to);
  final Skip kind;
  final int from, to;
  @override
  String toString() => '${kind.name}:$from-$to';

  // ---- names
  static final _intro = RegExp(r'^(?:(the )?(intro|opening( (credits?|titles?|theme|song|sequence))?|(main |opening )?titles?( (sequence|credits))|main titles?|nc ?op|op|theme song|generique( de debut| debut)?|vorspann|abertura))$'),
    _recap = RegExp(r'^(?:(the )?(recap|previously( on( .*)?)?|last time( on( .*)?)?|the story so far|precedemment( dans .*)?|was bisher geschah|resumen|anteriormente))$'),
    _credits = RegExp(r'^(?:(the )?(outro|credits?( roll)?|(end|ending|closing|final)( (credits?|titles?|theme|song|sequence))|ending|nc ?ed|ed|generique (de )?fin|abspann|creditos( finales)?))$');
  static String _plain(String s) => s.toLowerCase().replaceAllMapped(RegExp('[àáâãäçèéêëìíîïñòóôõöùúûü]'), (m) => 'aaaaaceeeeiiiinooooouuuu'['àáâãäçèéêëìíîïñòóôõöùúûü'.indexOf(m[0]!)]);

  /// What the name of a chapter says it is. "Opening credits" is the intro, "Chapter 3" is nothing.
  static Skip? named(String name) {
    final n = _plain(name).replaceAll(RegExp(r'[^\p{L}\p{N}]+', unicode: true), ' ').trim().replaceFirst(RegExp(r'^(chapter |chapitre |kapitel )?\d+ (?=\D)'), '').replaceFirst(RegExp(r'(?<=\D) ?\d+[a-z]?$'), '').trim();
    return _intro.hasMatch(n) ? Skip.intro : _recap.hasMatch(n) ? Skip.recap : _credits.hasMatch(n) ? Skip.credits : null;
  }

  // ---- the three places times come from
  /// libmpv counts from the first picture, so the first chapter can lie a moment before 0.
  static List<Part> chapters(List<Chapter> l, int length) => [
    for (final (i, c) in l.indexed) if (named(c.name) case final k?) ?_real(k, math.max(0, c.at.inMilliseconds), i + 1 < l.length ? l[i + 1].at.inMilliseconds : length, length),
  ];

  static final _field = RegExp(r'^(?:skip|marker|chapter)?s?(intro|opening|recap|previously|outro|credits?|endcredits|ending)(start|from|begin|end|to|stop|finish)(?:time|at|s|sec|secs|seconds|ms|offset)?$');

  /// Times a service sends with a film or an episode, one on each line as the core writes them: "introstart=62".
  static List<Part> sent(String lines, int length) {
    final from = <Skip, int>{}, to = <Skip, int>{};
    for (final l in lines.split('\n')) {
      final i = l.indexOf('='), m = i < 0 ? null : _field.firstMatch(l.substring(0, i)), t = m == null ? null : time(l.substring(i + 1), l.substring(0, i).endsWith('ms'), length);
      if (t == null) continue;
      final kind = switch (m![1]) { 'intro' || 'opening' => Skip.intro, 'recap' || 'previously' => Skip.recap, _ => Skip.credits };
      (const {'start', 'from', 'begin'}.contains(m[2]) ? from : to)[kind] = t;
    }
    if ((to[Skip.intro] ?? 0) > 0) from[Skip.intro] ??= 0;
    return [
      for (final k in Skip.values) if (from[k] case final a?) if ((to[k] ?? -1) > a || k == Skip.credits) ?_real(k, a, (to[k] ?? -1) > a ? to[k]! : length, length),
    ];
  }

  /// "95", "95.5", "0:01:35" or ms, all to ms.
  static int? time(String s, bool ms, int length) {
    s = s.trim();
    if (RegExp(r'^\d{1,2}(:\d{2}){1,2}([.,]\d+)?$').hasMatch(s)) return s.split(RegExp('[.,]')).first.split(':').fold(0, (t, p) => t * 60 + int.parse(p)) * 1000;
    if (!RegExp(r'^\d{1,9}(\.\d+)?$').hasMatch(s)) return null;
    final d = double.parse(s);
    return (ms || length > 0 && d * 1000 > length + 60000 ? d : d * 1000).round();
  }

  /// What the viewer marked: "12-50" in seconds. Credits are kept as seconds before the end, since episodes differ in length.
  static List<Part> marked(String intro, String recap, String credits, int length) => [
    for (final (k, s) in [(Skip.intro, intro), (Skip.recap, recap)]) if (RegExp(r'^(\d{1,6})-(\d{1,6})$').firstMatch(s) case final m?) ?_real(k, int.parse(m[1]!) * 1000, int.parse(m[2]!) * 1000, length),
    if (RegExp(r'^\d{1,6}$').hasMatch(credits)) ?_real(Skip.credits, length - int.parse(credits) * 1000, length, length),
  ];

  /// Only believable ones: a film's first chapter called "Opening" may be twenty minutes of story.
  static Part? _real(Skip kind, int from, int to, int length) {
    to = math.min(to, length);
    if (length <= 0 || from < 0 || to - from < 3000) return null;
    if (kind != Skip.credits && (to - from > 300000 || from > length / 2)) return null;
    if (kind == Skip.credits && (from < length / 2 || to - from > 1200000)) return null;
    return Part(kind, from, to);
  }

  /// For each kind, the first source that knows it.
  static List<Part> choose(List<List<Part>> sources) => [
    for (final k in Skip.values) ...?sources.map((s) => s.where((p) => p.kind == k)).where((s) => s.isNotEmpty).firstOrNull,
  ];

  static Part? at(List<Part> l, int ms) => l.where((p) => ms >= p.from && ms < p.to - 1500).firstOrNull;

  /// With no better knowledge the end is the last half minute, or 2 % of something short.
  static int tail(int length) => (length ~/ 50).clamp(8000, 30000);
}
