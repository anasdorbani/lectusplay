part of 'player.dart';

/// The pages of the side panel: sound, subtitles and everything behind the gear.
extension _More on _PlayerScreenState {
  static String _shift(Duration d, int digits) => d == Duration.zero ? 'In time' : '${d.isNegative ? '' : '+'}${(d.inMilliseconds / 1000).toStringAsFixed(digits)} s';
  static T _step<T>(List<T> all, T now, int by) => all[(all.indexOf(now) + by) % all.length];

  // ---- sound
  SidePage get _soundPage => SidePage('Audio', (c) => [
    if (e.sounds.isEmpty) const SideRow('Only one language', null),
    for (final t in e.sounds) SideRow(t.name, () => e.chooseSound(t), on: t.id == e.sound?.id),
    const SideHead('Settings'),
    if (!touch) SideShift('Volume', '${(e.volume * 100).round()}%', (by) => e.volume = ((e.volume * 20).round() + by).clamp(0, 20) / 20),
    SideShift('Timing', _shift(e.soundDelay, 2), (by) { e.soundDelay += Duration(milliseconds: 50 * by); lib.choose('sounddelay', '${e.soundDelay.inMilliseconds}'); }),
  ]);

  // ---- subtitles
  void _words(WordsLook l) {
    Engine.look.value = l;
    for (final (k, v) in [('subtitles', l.size), ('subcolor', l.color), ('subback', l.back), ('subplace', l.place)]) { if (lib.choice(k, '') != v) lib.choose(k, v); }
  }

  SidePage get _subtitlePage => SidePage('Subtitles', (c) {
    final l = Engine.look.value;
    return [
      SideRow('Off', () => e.chooseSubtitle(null), on: e.subtitle == null),
      for (final t in e.subtitles) SideRow(t.name, () => e.chooseSubtitle(t), on: t.id == e.subtitle?.id),
      if (playing.item != null) SideRow('Find online', () => SidePanel.of(c).open(_onlinePage()), icon: 'search', end: const Ic('right', size: 18, color: Hue.dim)),
      if (!playing.live) SideRow('From a file', () => _file(c), icon: 'disk'),
      const SideHead('Look'),
      SideShift('Timing', _shift(e.subtitleDelay, 1), (by) => e.subtitleDelay += Duration(milliseconds: 100 * by)),
      SideShift('Size', l.size, (by) => _words(WordsLook(size: _step(WordsLook.sizes, l.size, by), color: l.color, back: l.back, place: l.place))),
      SideShift('Colour', l.color, (by) => _words(WordsLook(size: l.size, color: _step(WordsLook.colors, l.color, by), back: l.back, place: l.place))),
      SideShift('Background', l.back, (by) => _words(WordsLook(size: l.size, color: l.color, back: _step(WordsLook.backs, l.back, by), place: l.place))),
      SideShift('Place', l.place, (by) => _words(WordsLook(size: l.size, color: l.color, back: l.back, place: _step(WordsLook.places, l.place, by)))),
    ];
  });

  Future<void> _file(BuildContext c) async {
    final side = SidePanel.of(c), p = playing;
    try {
      final f = await PlayerScreen.pickFile();
      if (f == null || !mounted || p != playing) return;
      e.addSubtitle(Lines.read(f.$1, f.$2, language: lib.choice('findlang', 'en'), fps: e.frames));
      side.close();
    } catch (_) { if (mounted) say(context, 'There are no subtitles in this file.'); }
  }

  SidePage _onlinePage() {
    final p = playing, i = p.item!, ep = p.episode;
    var language = lib.choice('findlang', 'en'), turn = 0;
    List<Offer>? found;
    var why = '';
    Offer? coming;
    Future<void> look() async {
      if (!Online(lib).ready) { found = const []; why = 'This needs your own free key of OpenSubtitles or SubDL. Add it under Settings, Connected accounts.'; return; }
      final mine = ++turn;
      found = null; why = '';
      try {
        final l = await Online(lib).find((name: i.name, year: i.year ?? 0, season: ep?.season ?? 0, number: ep?.number ?? 0), language);
        if (mine == turn) { found = l; if (l.isEmpty) why = 'No ${Online.languages[language]} subtitles found.'; }
      } catch (_) { if (mine == turn) { found = const []; why = 'No answer. Check the internet, then try again.'; } }
      news.stir();
    }

    look();
    return SidePage('Find online', note: ep == null ? i.name : '${i.name}, season ${ep.season}, episode ${ep.number}', (c) => [
      SideShift('Language', Online.languages[language]!, (by) { language = _step(Online.languages.keys.toList(), language, by); lib.choose('findlang', language); look(); news.stir(); }),
      if (found == null) const Padding(padding: EdgeInsets.all(24), child: Center(child: Waiting(true, size: 40))),
      if (why.isNotEmpty) Padding(padding: const EdgeInsets.fromLTRB(14, 12, 14, 0), child: Text(why, style: type(16, 500, Hue.soft))),
      for (final o in found ?? const <Offer>[]) SideRow(
        o.name.isEmpty ? '${Online.languages[language]} subtitles' : o.name, value: identical(o, coming) ? 'Opening' : [if (o.deaf) 'With sounds', if (o.from.isNotEmpty) o.from].join(', '),
        coming != null ? null : () async {
          final side = SidePanel.of(c);
          coming = o; news.stir();
          try {
            final l = await Online(lib).fetch(o, fps: e.frames);
            if (!mounted || p != playing) return;
            e.addSubtitle(l);
            side.close();
          } catch (x) {
            if (mounted) say(context, x is Refused && x.code == 406 ? 'No downloads are left at OpenSubtitles today.' : 'This one can’t be opened. Try another.');
          } finally { coming = null; news.stir(); }
        }),
    ]);
  }

  // ---- everything else
  SidePage get _morePage => SidePage('Settings', (c) {
    final side = SidePanel.of(c), live = playing.live, left = _PlayerScreenState.sleepAt?.difference(DateTime.now());
    const next = Ic('right', size: 18, color: Hue.dim);
    void go(VoidCallback then) { side.close(); then(); }
    return [
      if (_slim) ...[
        if ((playing.item?.versions.length ?? 0) > 1) SideRow('Version', () => go(() => _versions(context)), icon: 'version', value: version?.name ?? '', end: next),
        SideRow('Audio', () => side.open(_soundPage), icon: 'sound', value: e.sound?.name ?? '', end: next),
        SideRow('Subtitles', () => side.open(_subtitlePage), icon: 'subs', value: e.subtitle?.name ?? 'Off', end: next),
      ],
      if (!live && playing.episode != null) SideRow('More like this', () => go(() => _open(similar: true)), icon: 'layers'),
      if (AppleEngine.can) SideRow('AirPlay', () => go(_air), icon: 'airplay', value: e.elsewhere),
      if (e.canFloat) SideRow('Small window', () => go(_float), icon: 'popup'),
      if (!kIsWeb) SideRow('Play on the TV', () => go(_remote), icon: 'remote'),
      if (_canAsk && !_together) SideRow('Watch together', () => go(_askAlong), icon: 'users'),
      SideRow('Sleep timer', () => side.open(_sleepPage), icon: 'moon', value: left == null ? 'Off' : spell(left.inMinutes + 1), end: next),
      if (!live && !_together) SideRow('Speed', () => side.open(_speedPage), icon: 'speed', value: '${_plain(e.speed)}×', end: next),
      SideRow('Picture shape', () => side.open(_shapePage), icon: 'shape', value: e.fit.label, end: next),
      if (e.chapters.length > 1) SideRow('Chapters', () => side.open(_chapterPage), icon: 'layers', value: _chapterAt(at) < 0 ? '' : _named(_chapterAt(at)), end: next),
      if (_sizes) SideRow('Picture', () => side.open(_picturePage), icon: 'film', value: suit.auto ? 'Automatic' : Suit.name(suit.now), end: next)
      else if (e.qualities.length > 1) SideRow('Quality', () => side.open(_qualityPage), icon: 'film', value: e.quality?.name ?? 'Automatic', end: next),
      if (_show.isNotEmpty) for (final k in Skip.values) _mark(k),
      if (playing.episode != null) SideRow('Play the next episode by itself', () { lib.choose('autonext', _itself ? 'Off' : 'On'); news.stir(); }, icon: 'following', end: Switched(_itself)),
      if (playing.episode != null && (playing.item?.versions.length ?? 0) > 1) SideRow('A new version is for all episodes', () { lib.choose('everyepisode', _every ? 'Off' : 'On'); news.stir(); }, icon: 'version', end: Switched(_every)),
      SideRow('Close other connections', () => go(_alone), icon: 'unplug'),
      SideRow('Network and picture', () => side.open(_linkPage), icon: 'info', end: next),
    ];
  });

  static String _plain(double v) => v == v.roundToDouble() ? '${v.round()}' : '$v';

  SidePage get _speedPage => SidePage('Speed', (c) => [for (final v in _PlayerScreenState.speeds) SideRow('${_plain(v)}×', () => e.speed = v, on: e.speed == v)]);
  SidePage get _shapePage => SidePage('Picture shape', (c) => [for (final f in Fit.values) SideRow(f.label, () { e.fit = f; lib.choose('shape', f.label); }, on: e.fit == f)]);
  SidePage get _qualityPage => SidePage('Quality', (c) => [
    SideRow('Automatic', () => e.chooseQuality(null), on: e.quality == null),
    for (final t in e.qualities) SideRow(t.name, () => e.chooseQuality(t), on: t.id == e.quality?.id),
  ]);

  SidePage get _sleepPage => SidePage('Sleep timer', (c) {
    final end = _now?.end;
    void at(DateTime? t, int minutes) { _PlayerScreenState.sleepAt = t; _PlayerScreenState.sleepFor = minutes; SidePanel.of(c).up(); }
    return [
      SideRow('Off', () => at(null, 0), on: _PlayerScreenState.sleepAt == null),
      for (final m in const [15, 30, 45, 60, 90, 120]) SideRow(spell(m), () => at(DateTime.now().add(Duration(minutes: m)), m), on: _PlayerScreenState.sleepAt != null && _PlayerScreenState.sleepFor == m),
      if (end != null) SideRow('When this ends', () => at(DateTime.now().add(end.difference(lib.now)), -1), value: clock(end), on: _PlayerScreenState.sleepAt != null && _PlayerScreenState.sleepFor == -1),
    ];
  });

  // ---- a part is marked once for every episode: press at its start, press at its end; later a press forgets it
  static const _names = {Skip.intro: 'Intro', Skip.recap: 'Recap', Skip.credits: 'Credits'};
  Widget _mark(Skip k) {
    final key = '${k.name}:$_show', was = lib.choice(key, ''), credits = k == Skip.credits, second = at.inSeconds, left = length.inSeconds - second;
    final full = credits ? was.isNotEmpty : was.contains('-'), half = !credits && !full && was.isNotEmpty && second > int.parse(was);
    return SideRow(_names[k]!, icon: 'tag', value: full ? 'Forget' : half ? 'Mark end' : 'Mark start', () {
      if (length == Duration.zero) return;
      lib.choose(key, full ? '' : credits ? '$left' : half ? '$was-$second' : '$second');
      _parts = null;
      say(context, '${_names[k]} ${full ? 'forgotten' : credits || half ? 'marked' : 'starts at ${span(at)}'}');
      news.stir();
    });
  }

  /// Everything of this app is closed and only this is opened again. Other devices are out of reach, so it says what the service still counts.
  Future<void> _alone() async {
    final p = playing;
    _start(_from(p, playing.live ? Duration.zero : at));
    final mine = playing;
    await Future<void>.delayed(const Duration(seconds: 3));
    if (!mounted || mine != playing) return;
    final n = await lib.counted(mine);
    if (mounted && mine == playing) say(context, n == null || n.used <= 1 ? 'Only this one is open now' : 'Closed here. Your service still counts ${n.used}: another device, or an old connection.');
  }

  // ---- network and picture
  SidePage get _linkPage => SidePage('Network and picture', (c) {
    final s = e.speeds, now = s.isEmpty ? e.bits.toDouble() : s.last;
    String rate(num v) => '${(v / 1e6).toStringAsFixed(1)} Mbit/s';
    String amount(int b) => b >= 1e9 ? '${(b / 1e9).toStringAsFixed(2)} GB' : '${(b / 1e6).round()} MB';
    return [
      Padding(padding: const EdgeInsets.fromLTRB(14, 0, 14, 12), child: Semantics(label: 'Speed over the last minute, now ${rate(now)}', child: SizedBox(height: 96, child: CustomPaint(size: Size.infinite, painter: _Speeds([...s], e.needs))))),
      _Fact('Speed', rate(now)),
      if (e.needs > 0) _Fact('Needed', rate(e.needs)),
      _Fact('Ready ahead', e.ahead.inMinutes > 0 ? spell(e.ahead.inMinutes) : '${e.ahead.inSeconds} s'),
      if (e.came > 0) _Fact('Loaded', e.bytes > 0 ? '${amount(e.came)} of ${amount(e.bytes)}' : amount(e.came)),
      if (e.server.isNotEmpty) _Fact('Server', e.server),
      const SizedBox(height: 14),
      if (e.size case final z?) _Fact('Picture', ['${z.width.round()} × ${z.height.round()}', if (e.frames > 0) '${e.frames.toStringAsFixed(e.frames % 1 == 0 ? 0 : 2)} frames'].join(', ')),
      if (e.pictureCodec.isNotEmpty) _Fact('Video', [e.pictureCodec, if (e.decoder.isNotEmpty) e.decoder].join(', ')),
      if (e.soundCodec.isNotEmpty) _Fact('Audio', e.soundCodec),
      _Fact('Frames lost', '${e.dropped}'),
      _Fact('Stops', e.stops == 0 ? 'None' : '${e.stops}, ${e.stopped.inSeconds} s in all'),
      if (e.cuts > 0) _Fact('Connection lost', '${e.cuts} times'),
    ];
  });
}

/// The speed of the last minute, and as a line how much the film needs.
class _Speeds extends CustomPainter {
  const _Speeds(this.all, this.needs);
  final List<double> all;
  final int needs;
  @override
  void paint(Canvas canvas, Size size) {
    final top = math.max(all.fold(1e6, math.max), needs * 1.4), step = size.width / 59, from = 60 - all.length;
    double y(num v) => size.height - 2 - (size.height - 4) * v / top;
    canvas.drawLine(Offset(0, size.height - .5), Offset(size.width, size.height - .5), Paint()..color = const Color(0x3DFFFFFF));
    if (all.length > 1) {
      final line = Path()..addPolygon([for (final (i, v) in all.indexed) Offset((from + i) * step, y(v))], false);
      canvas.drawPath(Path.from(line)..lineTo(size.width, size.height)..lineTo(from * step, size.height)..close(), Paint()..color = const Color(0x33C4A5FF));
      canvas.drawPath(line, Paint()..color = Hue.lilac..style = PaintingStyle.stroke..strokeWidth = 2..strokeJoin = StrokeJoin.round);
    }
    if (needs > 0) for (var x = 0.0; x < size.width; x += 10) { canvas.drawLine(Offset(x, y(needs)), Offset(x + 5, y(needs)), Paint()..color = const Color(0xB3FFFFFF)..strokeWidth = 1.5); }
  }

  @override
  bool shouldRepaint(_Speeds old) => true;
}

class _Fact extends StatelessWidget {
  const _Fact(this.name, this.value);
  final String name, value;
  @override
  Widget build(BuildContext context) => Padding(padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 5), child: MergeSemantics(child: Row(children: [
    Text(name, style: type(15, 500, Hue.soft)), const SizedBox(width: 16),
    Expanded(child: Text(value, textAlign: TextAlign.right, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 600))),
  ])));
}

/// The audio button of a computer: the volume opens above it while the pointer is there.
class _Loud extends StatefulWidget {
  const _Loud({required this.engine, required this.child, required this.onOpen});
  final Engine engine;
  final Widget child;
  final ValueChanged<bool> onOpen;
  @override
  State<_Loud> createState() => _LoudState();
}

class _LoudState extends State<_Loud> {
  final over = OverlayPortalController();
  Timer? time;
  void _on(bool v) {
    time?.cancel();
    if (v == over.isShowing) return;
    time = Timer(Duration(milliseconds: v ? 120 : 220), () { if (!mounted) return; v ? over.show() : over.hide(); widget.onOpen(v); });
  }

  @override
  void dispose() { time?.cancel(); super.dispose(); }
  @override
  Widget build(BuildContext context) => OverlayPortal.overlayChildLayoutBuilder(
    controller: over,
    overlayChildBuilder: (context, at) {
      final on = MatrixUtils.transformRect(at.childPaintTransform, Offset.zero & at.childSize), size = at.overlaySize;
      return Positioned(
        left: (on.center.dx - 105).clamp(8, math.max(8, size.width - 218)), bottom: size.height - on.top, width: 210,
        child: MouseRegion(onEnter: (_) => _on(true), onExit: (_) => _on(false), child: Padding(padding: const EdgeInsets.only(bottom: 8), child: Listener(
          onPointerSignal: (s) { if (s is PointerScrollEvent) widget.engine.volume -= s.scrollDelta.dy.sign * .05; },
          child: Container(
            height: 44, padding: const EdgeInsets.symmetric(horizontal: 18), decoration: BoxDecoration(color: const Color(0xF21C1626), borderRadius: BorderRadius.circular(22)),
            child: Row(children: [
              Expanded(child: ListenableBuilder(listenable: widget.engine, builder: (_, _) => Line(label: 'Volume', part: widget.engine.volume, color: const Color(0xFFFFFFFF), onMove: (v) => widget.engine.volume = v, onLand: (v) => widget.engine.volume = v))),
            ]))))));
    },
    child: MouseRegion(opaque: false, onEnter: (_) => _on(true), onExit: (_) => _on(false), child: widget.child));
}

/// A white button over the picture; [part] fills it while it waits for an answer.
class _Offer extends StatelessWidget {
  const _Offer(this.text, this.icon, this.onTap, {this.part, this.autofocus = false});
  final String text, icon;
  final VoidCallback onTap;
  final double? part;
  final bool autofocus;
  @override
  Widget build(BuildContext context) => Press(
    label: text, onTap: onTap, radius: 24, autofocus: autofocus,
    child: Container(
      height: 48, clipBehavior: Clip.antiAlias, decoration: BoxDecoration(color: part == null ? const Color(0xE61C1626) : const Color(0xFFB9B2C6), borderRadius: BorderRadius.circular(24)),
      child: Stack(children: [
        if (part case final v?) Positioned.fill(child: TweenAnimationBuilder(tween: Tween(end: v.clamp(0.0, 1.0)), duration: const Duration(milliseconds: 260), builder: (_, w, _) => FractionallySizedBox(alignment: Alignment.centerLeft, widthFactor: w, child: const ColoredBox(color: Color(0xFFFFFFFF))))),
        Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Row(mainAxisSize: MainAxisSize.min, children: [
          Ic(icon, size: 20, color: part == null ? const Color(0xFFFFFFFF) : Hue.ink), const SizedBox(width: 10),
          SizedBox(height: 48, child: Center(child: Text(text, maxLines: 1, style: type(16, 600, part == null ? const Color(0xFFFFFFFF) : Hue.ink)))),
        ])),
      ])));
}
