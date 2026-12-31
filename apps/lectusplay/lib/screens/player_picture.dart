part of 'player.dart';

/// How large the picture comes, by itself or as somebody chose: only for films whose server can make them smaller. And the chapters of a film.
extension _Picture on _PlayerScreenState {
  Extras? get _film => !playing.live && playing.item != null && (playing.more?.makes ?? false) ? playing.more : null;

  /// What the line gives when it is used: the three best seconds of the last minute.
  int get _gives {
    final l = [...e.speeds]..sort(), best = l.sublist(math.max(0, l.length - 3));
    return best.isEmpty ? 0 : (best.reduce((a, b) => a + b) / best.length).round();
  }

  /// The same for people, or 0 when nobody can say it: a film that comes in good time does not use all of the line, so a small number says nothing then.
  int _line(int bits) { final now = _gives; return _tight > 0 || bits > 0 && now >= bits ? math.max(now, _tight) : 0; }

  /// Twice a second, and at once when it does not open.
  void _look() {
    final m = _film;
    if (m == null || _changing || !deck.ready || finished || asking || landing != null || left) return;
    if (e.failure != null) {
      // As it is it does not open here: then its server makes something of it that does.
      if (!_unseen || suit.broken || _made > 0) return;
      suit..broken = true..now = Suit.high.firstWhere((h) => Suit.helps(h, m.high, 0), orElse: () => Suit.high.last);
      unawaited(_size(suit.now));
      return;
    }
    if (!e.waiting && !e.playing) return;
    if (!e.waiting && e.position > playing.from) _unseen = false;
    if (e.waiting && !_unseen && e.bits > 0) _tight = math.max(_gives, e.bits);
    final to = suit.look(_ticks * 250, waits: e.waiting, begins: _unseen, speed: e.bits, line: _gives, ahead: e.ahead.inMilliseconds, high: m.high, bits: m.bits);
    if (to != _made) unawaited(_size(to));
  }

  /// The same film in another size, at the same place, in the same language.
  Future<void> _size(int high) async {
    final p = playing;
    _changing = true;
    Playing? s;
    try { s = await lib.inSize(p, Suit.bits(high)); } catch (_) { /* then it stays */ }
    _changing = false;
    if (!mounted || left || p != playing) return;
    if (s == null || high > 0 && !(s.more?.converted ?? false)) {
      suit..pick(_made, auto: suit.auto)..stuck = true;
      return _stir();
    }
    final still = !e.playing && e.failure == null;
    if (e.sounds.isNotEmpty) _tracks = (e.sound?.name, e.subtitle?.name);
    _made = high; _unseen = true; _asked = false;
    playing = _from(s, at);
    deck.play(playing, still: still);
    _say('film', Suit.name(high), 0);
  }
  void _stir() { news.stir(); }

  /// The next one comes in the size of this one; a new film begins anew.
  Future<(Playing, int)> _alike(Playing s, {required bool same}) async {
    final m = s.more, want = same ? suit.now : 0;
    if (want == 0 || s.live || m == null || !m.makes || !Suit.helps(want, m.high, m.bits)) return (s, 0);
    try {
      final x = await lib.inSize(s, Suit.bits(want));
      if (x.more?.converted ?? false) return (x, want);
    } catch (_) { /* then as it is */ }
    return (s, 0);
  }

  void _pick(int high, {bool auto = false}) {
    suit.pick(high, auto: auto);
    if (high != _made) { unawaited(_size(high)); }
    _stir();
  }

  /// Something smaller would help, or is what plays now.
  bool get _sizes => _film != null && (_made > 0 || Suit.high.any((h) => Suit.helps(h, _film!.high, _film!.bits)));
  SidePage get _picturePage => SidePage('Picture', (c) {
    final m = _film;
    if (m == null) return const [];
    final line = _line(m.bits);
    SideRow row(int high, int bits) => SideRow(Suit.name(high), () => _pick(high), value: bits > 0 ? Suit.speed(bits) : '', tone: line > 0 && bits > line ? Hue.wait : null, on: !suit.auto && suit.now == high);
    return [
      SideRow('Automatic', () => _pick(line > m.bits * 1.3 && m.bits > 0 && !suit.broken ? 0 : suit.now, auto: true), value: suit.auto ? '${Suit.name(suit.now)} now' : '', on: suit.auto),
      row(0, m.bits),
      for (final h in Suit.high) if (Suit.helps(h, m.high, m.bits) || h == suit.now) row(h, Suit.bits(h)),
      if (line > 0) Padding(padding: const EdgeInsets.fromLTRB(14, 16, 14, 0), child: Text('You have ${Suit.speed(line)} now', style: type(16, 600))),
      if (_made > 0 || m.converted) Padding(padding: const EdgeInsets.fromLTRB(14, 8, 14, 0), child: Text(suit.why(m.why, m.who, playing.episode == null ? 'movie' : 'episode'), style: type(16, 500, Hue.soft, 24))),
    ];
  });

  // ---- chapters
  String _named(int i) => e.chapters[i].name.trim().isEmpty ? 'Chapter ${i + 1}' : e.chapters[i].name.trim();
  int _chapterAt(Duration t) => e.chapters.lastIndexWhere((c) => c.at <= t + const Duration(milliseconds: 300));

  /// Where the line has gaps, as parts of the whole; what would lie on another one or at the very end is left out.
  List<double> get _cuts {
    final total = length.inMilliseconds, l = <double>[];
    if (total <= 0 || playing.live) return l;
    for (final c in e.chapters) { final p = c.at.inMilliseconds / total; if (p - (l.lastOrNull ?? 0) >= .008 && p <= .992) l.add(p); }
    return l;
  }

  SidePage get _chapterPage => SidePage('Chapters', (c) {
    final now = _chapterAt(at), line = playing.more?.timeline, stills = playing.more?.stills ?? const <(int, String)>[];
    Widget? face(Duration t) {
      final url = stills.where((s) => (s.$1 - t.inMilliseconds).abs() < 1500).firstOrNull?.$2;
      if (line == null && stills.isEmpty) return null;
      return SizedBox(width: 92, height: 52, child: url != null ? ClipRRect(borderRadius: BorderRadius.circular(6), child: Pic(url, width: 92, other: const ColoredBox(color: Hue.field))) : line == null ? null : Moment(line, t + const Duration(seconds: 2), width: 92, radius: 6));
    }
    return [for (final (i, x) in e.chapters.indexed) SideRow(_named(i), () { SidePanel.of(c).close(); _seek(x.at); }, value: span(x.at < Duration.zero ? Duration.zero : x.at), on: i == now, lead: face(x.at))];
  });
}
