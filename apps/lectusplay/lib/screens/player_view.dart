part of 'player.dart';

const _lying = [DeviceOrientation.landscapeLeft, DeviceOrientation.landscapeRight];

/// How the player looks, in two ways. The large one is that of the TV, for computers and tablets: the name at the top left, play in the middle under the line, everything else at its sides, and below it what comes next.
/// The small one is for phones, as they know it from YouTube: upright the picture stands on top and its page below; on its side it has the whole screen.
extension _View on _PlayerScreenState {
  bool get _going => _together ? _rooms.room!.want : e.playing;
  bool get _listed => playing.live || playing.item != null;
  String get _listName => playing.live ? 'Channels' : playing.episode != null ? 'Episodes' : 'More like this';

  /// Which of the two it is, and whether the bars of the phone are in the way.
  void _look2() {
    final size = MediaQuery.sizeOf(context), was = (_small, _tall), before = _turned;
    _small = Room.of(context) == Room.phone || size.height < 420;
    _tall = _small && !_lent && size.height > size.width && !full;
    if (touch && (!before || was != (_small, _tall))) SystemChrome.setEnabledSystemUIMode(_tall ? SystemUiMode.edgeToEdge : SystemUiMode.immersiveSticky);
  }

  /// The whole screen or the page again, by the button or a swipe. Afterwards the phone may be turned by hand as before.
  void _turn(bool whole) {
    if (kIsWeb || !touch) { if (full != whole) _screen(); _look2(); _draw(); return; }
    _free?.cancel();
    full = whole;
    SystemChrome.setPreferredOrientations(whole ? _lying : const [DeviceOrientation.portraitUp]);
    if (!whole) _free = Timer(const Duration(seconds: 3), () => SystemChrome.setPreferredOrientations(const []));
    _look2(); _draw(); wake();
  }

  // ---- it goes on, small, over the other pages
  bool get _mayMini => touch && !_lent && !deck.kept && !_together && !asking && deck.ready && !finished && e.failure == null && e.elsewhere.isEmpty && Navigator.of(context).canPop();
  void _minimise() {
    if (!_mayMini) return _over();
    _tellWatched();
    _minimised = true;
    final v = version, p = playing;
    Mini.one.take(lib, p, v == null || p.version == null || v.id == p.version!.id ? p : Playing(p.url, title: p.title, note: p.note, from: p.from, item: p.item, episode: p.episode, channel: p.channel, version: v, headers: p.headers, more: p.more));
    Navigator.of(context).pop();
  }

  /// Back on a phone: from the whole screen to the page, from the page to the small picture.
  bool get _mayLeave => !strip && !(touch && _small && !_lent && (full || _mayMini));
  void _leaves(bool gone) {
    if (gone) { _leave(); _draw(); } else if (strip) { strip = false; _draw(); wake(); } else if (full) { _turn(false); } else { _minimise(); }
  }

  // ---- fingers
  bool get _pulls => touch && !_lent && !strip && !asking && (!playing.live || _tall);
  void _pulled(ScaleUpdateDetails d) {
    if (d.pointerCount > 1) { _pinch = d.scale; return; }
    if (_pinch != null) return;
    _pull += d.focalPointDelta.dy;
    _draw();
  }

  void _letGo(ScaleEndDetails d) {
    final apart = _pinch, by = _pull, fast = d.velocity.pixelsPerSecond.dy;
    _pinch = null; _pull = 0;
    if (apart != null) {
      final to = apart > 1.1 ? Fit.fill : apart < .9 ? Fit.whole : e.fit;
      if (to != e.fit) { e.fit = to; lib.choose('shape', to.label); _say('shape', to == Fit.fill ? 'Fills the screen' : 'Whole picture', 0); }
    } else if (by > 90 || by > 16 && fast > 700) {
      if (_small && !_tall) { _turn(false); } else { _minimise(); }
      return;
    } else if (by < -60 || by < -16 && fast < -700) {
      if (_tall) { _turn(true); } else if (_listed) { _open(); }
      return;
    }
    _draw();
  }

  /// Held down it goes twice as fast.
  void _fast(bool on) {
    if (on) {
      if (playing.live || _together || asking || strip || !e.playing) return;
      _before = e.speed; e.speed = 2;
      shown = false;
      HapticFeedback.selectionClick();
    } else if (_before case final v?) { e.speed = v; _before = null; }
    _draw();
  }

  // ---- the picture and what lies over it
  Widget _whole(BuildContext context) {
    _look2();
    final size = MediaQuery.sizeOf(context), safe = MediaQuery.viewPaddingOf(context), scale = MediaQuery.textScalerOf(context).scale(16) / 16;
    // Upright the line lies on the lower edge of the picture, so the box goes a little further.
    final high = math.min(size.width * 9 / 16, size.height * .5), box = _tall ? Rect.fromLTWH(0, safe.top, size.width, high + 12) : Offset.zero & size;
    return PopScope(
      canPop: _mayLeave, onPopInvokedWithResult: (gone, _) => _leaves(gone),
      child: Transform.translate(offset: Offset(0, _pull > 0 ? _pull : _pull * .25), child: ColoredBox(color: const Color(0xFF000000), child: Focus(focusNode: keys, autofocus: true, onKeyEvent: _onKey, child: MouseRegion(
        cursor: shown || strip || side ? MouseCursor.defer : SystemMouseCursors.none, onHover: (d) { if (d.delta != Offset.zero) wake(); },
        child: Listener(
          onPointerSignal: (s) { if (s is PointerScrollEvent && !strip && !_tall) { wake(); _volume(e.volume - s.scrollDelta.dy.sign * .05); } },
          child: Stack(children: [
            if (_tall) Positioned(key: const ValueKey('page'), left: 0, right: 0, top: box.bottom, bottom: 0, child: _page(context)),
            Positioned.fromRect(key: const ValueKey('picture'), rect: box, child: _over2(box.size, safe, scale)),
          ])))))));
  }

  Widget _over2(Size size, EdgeInsets safe, double scale) {
    final edge = _tall ? const EdgeInsets.fromLTRB(4, 2, 4, 0) : _small
      ? EdgeInsets.fromLTRB(math.max(20, safe.left), math.max(8, safe.top), math.max(20, safe.right), math.max(10, safe.bottom))
      : EdgeInsets.fromLTRB(math.max(48, safe.left), math.max(32, safe.top), math.max(48, safe.right), math.max(20, safe.bottom));
    final failed = deck.ready && !finished && !_changing ? e.failure : null, waiting = (!deck.ready || e.waiting || _waitsFor.isNotEmpty) && failed == null, on = (shown || strip || failed != null || asking) && !side;
    final about = About.of(playing, now: _now, item: item, episode: episode, asking: coming), foot = _tall ? 54.0 : _small ? 82 + 22 * scale : 138 + 30 * scale, ring = _small ? 72.0 : 96.0;
    final tip = !strip && !side && failed == null && (_nextTip && !_refused || _tip != null && (_tipFor < 10 || shown));
    return Zap(
      on: playing.live && playing.channel != null && !strip && !side && !asking && !_tall, onlyUp: _lent && size.height > size.width && touch, lib: lib, beside: _beside, go: (c) => _change(channel: c), onStart: () { shown = false; _draw(); },
      picture: closed ? const SizedBox() : Padding(padding: EdgeInsets.only(bottom: _tall ? 12 : 0), child: RepaintBoundary(child: Covered(strip ? size.height * .5 : on ? foot : 0, child: e.picture()))),
      // Around everything, so that a pull may begin on a button too.
      child: GestureDetector(behavior: HitTestBehavior.translucent, onScaleStart: _pulls ? (_) { _pinch = null; _pull = 0; } : null, onScaleUpdate: _pulls ? _pulled : null, onScaleEnd: _pulls ? _letGo : null, child: Stack(fit: StackFit.expand, children: [
        Semantics(label: shown ? 'Hide the controls' : 'Show the controls', child: GestureDetector(
          behavior: HitTestBehavior.opaque, onTapUp: asking ? null : strip ? (_) { strip = false; _draw(); } : (d) => _onTap(d, size.width),
          onLongPressStart: touch ? (_) => _fast(true) : null, onLongPressEnd: touch ? (_) => _fast(false) : null)),
        _faded(on, Stack(fit: StackFit.expand, children: [
          IgnorePointer(child: Padding(padding: EdgeInsets.only(bottom: _tall ? 12 : 0), child: _small && !strip ? const ColoredBox(color: Color(0x80000000)) : Fade(LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter,
            colors: strip ? const [Color(0xA6000000), Color(0x0D000000), Color(0xF0000000), Color(0xFF000000)] : const [Color(0xDB000000), Color(0x0D000000), Color(0x14000000), Color(0xF0000000)], stops: strip ? const [0, .3, .62, 1] : const [0, .26, .5, 1])))),
          if (failed != null) const IgnorePointer(child: ColoredBox(color: Color(0x8C000000))),
          Positioned(left: edge.left - (_small ? 0 : 12), right: edge.right, top: edge.top, child: _top(about, size)),
          if (failed != null) Padding(padding: EdgeInsets.fromLTRB(edge.left + 12, _tall ? 20 : 60, edge.right + 12, 12), child: Center(child: FittedBox(fit: BoxFit.scaleDown, child: SizedBox(width: math.min(size.width - edge.horizontal - 24, 520), child: _failure(failed)))))
          else if (!strip && !asking) ...[
            if (_small) Padding(padding: EdgeInsets.only(bottom: _tall ? 12 : 0), child: Center(child: _away(_card, _middle()))),
            Positioned(left: _tall ? 0 : edge.left, right: _tall ? 0 : edge.right, bottom: _tall ? 0 : edge.bottom, child: _foot(size, scale)),
          ],
        ])),
        // Upright the line stays, thin, while everything else is away.
        if (_tall && !on && !playing.live && length > Duration.zero) Positioned(left: 0, right: 0, bottom: 12, child: IgnorePointer(child: ExcludeSemantics(child: Far(at.inMilliseconds / length.inMilliseconds, height: 2)))),
        if (asking) Padding(padding: EdgeInsets.fromLTRB(edge.left + 8, 56, edge.right + (_tall ? 8 : 0), _tall ? 24 : _small ? 24 : 48), child: Align(alignment: Alignment.bottomRight, child: _question())),
        Padding(padding: EdgeInsets.only(bottom: _tall ? 12 : 0), child: Center(child: Waiting(waiting && !asking && !strip && !side, size: ring))),
        if (mark case final m?) if (touch && m.text.isEmpty && m.x != 0) _Jumped(left: m.x < 0, words: '${math.max(_sum, _far)} seconds') else IgnorePointer(child: Align(alignment: Alignment(m.x, m.text.isEmpty ? 0 : -.55), child: Container(
          height: _tall ? 48 : 64, constraints: BoxConstraints(minWidth: _tall ? 48 : 64), padding: const EdgeInsets.symmetric(horizontal: 15), decoration: BoxDecoration(color: Hue.shade, borderRadius: BorderRadius.circular(36)),
          child: Row(mainAxisSize: MainAxisSize.min, mainAxisAlignment: MainAxisAlignment.center, children: [Ic(m.icon, size: _tall ? 24 : 32), if (m.text.isNotEmpty) ...[const SizedBox(width: 10), Flexible(child: Text(m.text, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(_tall ? 15 : 18, 600)))]])))),
        if (_before != null) IgnorePointer(child: Align(alignment: Alignment.topCenter, child: Container(
          margin: EdgeInsets.only(top: edge.top + 12), padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 7), decoration: BoxDecoration(color: Hue.shade, borderRadius: BorderRadius.circular(18)),
          child: Row(mainAxisSize: MainAxisSize.min, children: [Text('2×', style: type(15, 700)), const SizedBox(width: 6), const Ic('speed', size: 18)])))),
        if (strip) Positioned(left: 0, right: 0, bottom: math.max(_small ? 14 : 26, safe.bottom), child: PlayerStrip(playing: playing, side: edge.left, similar: similar, group: group, onGroup: (g) => group = g, onPick: _change)),
        if (_together && !strip && !side && (shown || _saidNow.isNotEmpty || _waitsFor.isNotEmpty)) Positioned(left: edge.left + 40, right: edge.right + (_tall ? 8 : 0), top: edge.top + (_small ? 46 : 74), child: Align(alignment: Alignment.topRight, child: AlongSign(_rooms.room!, _waitsFor.isNotEmpty ? _waitsFor : _saidNow, () => _side(whoPage(lib, onMore: (c) { Navigator.of(c).pop(); _askAlong(); }, onOut: _out))))),
        if (tip) AnimatedPositioned(duration: const Duration(milliseconds: 180), right: edge.right + (_tall ? 8 : 0), bottom: (_tall ? 12 : edge.bottom) + (on ? foot : 10), child: _suggest()),
      ])));
  }

  Widget _faded(bool on, Widget child) => IgnorePointer(ignoring: !on, child: ExcludeFocus(excluding: !on, child: AnimatedOpacity(opacity: on ? 1 : 0, duration: Duration(milliseconds: on ? 140 : 260), curve: Curves.easeOut, child: child)));

  Widget _suggest() => Semantics(liveRegion: true, child: Row(mainAxisSize: MainAxisSize.min, children: [
    if (_nextTip) ...[Round('remove', 'Stay here', () { _refused = true; _draw(); keys.requestFocus(); }, inner: 20, color: _clear), const SizedBox(width: 4), _Offer('Next episode', 'following', () => _to(next), part: _filled)]
    else _Offer(_tip!.words, 'following', _skip),
  ]));

  /// At the right, where "Next episode" comes too.
  Widget _question() => FittedBox(fit: BoxFit.scaleDown, alignment: Alignment.bottomRight, child: Flex(direction: _tall ? Axis.vertical : Axis.horizontal, mainAxisSize: MainAxisSize.min, crossAxisAlignment: _tall ? CrossAxisAlignment.end : CrossAxisAlignment.center, spacing: _tall ? 8 : 12, children: [
    _Offer('From the start', 'restart', _again),
    AnimatedBuilder(animation: _answer, builder: (_, _) => _Offer('Continue from ${span(playing.from)}', 'play', _continue, part: _answer.value, autofocus: true)),
  ]));

  // ---- the buttons, each of them once
  Widget _button(String icon, String label, void Function(BuildContext) tap, {bool? named, Color ink = _white, double size = 44, double inner = 23, Color color = _clear}) =>
    Builder(builder: (b) => _Pointed(child: Round(icon, label, () => tap(b), size: size, inner: inner, color: color, ink: ink, named: named)));
  Widget get _subtitles => _button('subs', 'Subtitles', (_) => _side(_subtitlePage), size: _hit, color: _ground);
  Widget get _gear => _button('gear', 'Settings', (_) => _side(_morePage), named: true, size: _hit, color: _ground);
  Widget get _cast => _button('cast', 'Play on another screen', (_) => _playOn(), named: true, size: _hit, color: _ground);

  // None on an iPhone, and none for who may not.
  Widget? _record(BuildContext context) {
    final c = playing.channel;
    if (!playing.live || c == null) return null;
    if (taping(context, c) case final on?) return _button('record', on.stop == null ? 'Is being recorded' : 'Stop recording', (_) { on.stop?.call(); wake(); }, named: false, ink: Hue.bad, size: _hit, color: _ground);
    return !mayTape(c) ? null : _button('record', 'Record', (_) { tape(context, c, guide.where((p) => p.on(lib.now)).firstOrNull); wake(); }, named: false, size: _hit, color: _ground);
  }

  /// Too narrow for all of them: the version and the sound are behind the gear then, as on a phone.
  bool get _slim => _small || MediaQuery.sizeOf(context).width < 780;

  double get _hit => _small ? 44 : MediaQuery.sizeOf(context).width < 900 ? 44 : 52;
  Color get _ground => _small ? _clear : Hue.glass;

  Widget _top(About about, Size size) {
    final ends = length > Duration.zero && !playing.live ? lib.now.add((length - at) * (1 / e.speed)) : _now?.end;
    if (_small) {
      return Row(children: [
        Round(strip ? 'left' : touch && !_lent ? 'down' : 'left', strip ? 'Close the list' : 'Back', () => Navigator.of(context).maybePop(), inner: 26, color: _clear),
        const SizedBox(width: 6),
        Expanded(child: _tall ? const SizedBox() : IgnorePointer(child: PlayerHead(about, large: false))),
        if (!strip) ...[?_record(context), if (_canSend) _cast, if (AppleEngine.can && size.width > 360) _button('airplay', e.elsewhere.isEmpty ? 'AirPlay' : 'AirPlay, ${e.elsewhere}', (_) => _air(), named: true), _subtitles, _gear],
      ]);
    }
    return Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Round('left', strip ? 'Close the list' : 'Back', () => Navigator.of(context).maybePop(), inner: 26, color: _clear),
      const SizedBox(width: 8),
      Expanded(child: IgnorePointer(child: Padding(padding: const EdgeInsets.only(top: 3), child: PlayerHead(about)))),
      const SizedBox(width: 24),
      IgnorePointer(child: ExcludeSemantics(child: Column(crossAxisAlignment: CrossAxisAlignment.end, children: [
        Text(clock(lib.now), style: type(24, 700)),
        if (ends != null) Text('Ends ${clock(ends)}', style: type(15, 500, Hue.bright)),
      ]))),
    ]);
  }

  /// Before, play, next. A film has nothing beside it: there it goes ten seconds back or forward.
  Widget _middle() {
    final live = playing.live, steps = live ? playing.channel != null : playing.episode != null, dark = _small ? const Color(0x66000000) : Hue.glass;
    final beside = _small ? (_tall ? 46.0 : 52.0) : _hit, play = _small ? (_tall ? 60.0 : 72.0) : _hit + 12, gap = SizedBox(width: _small ? (_tall ? 28 : 48) : 14);
    Widget step(String icon, String label, bool on, int by) => AnimatedOpacity(opacity: on ? 1 : .35, duration: const Duration(milliseconds: 140), child: Round(icon, label, on ? () { _step(by); wake(); } : null, size: beside, inner: beside * .48, color: dark, named: false));
    Widget jump(String icon, String label, int by) => Round(icon, label, () { _sum = 0; _jump(by); wake(); }, size: beside, inner: beside * .56, color: dark, named: false);
    // Who listens to the screen can't tap twice at its side.
    final both = _small && steps && !live && MediaQuery.accessibleNavigationOf(context);
    return Row(mainAxisSize: MainAxisSize.min, children: [
      if (steps) step('previous', live ? 'Previous channel' : 'Previous episode', live || before != null, -1),
      if (both) const SizedBox(width: 8),
      if (!steps && !live || both) jump('back$_far', 'Back $_far seconds', -_far),
      if (steps || !live) both ? const SizedBox(width: 8) : gap,
      Press(label: _going ? 'Pause' : 'Play', onTap: _toggle, radius: play / 2, child: Container(
        width: play, height: play, alignment: Alignment.center, decoration: BoxDecoration(color: _small ? dark : _white, shape: BoxShape.circle),
        child: PlayGlyph(_going, size: play * (_small ? .62 : .54), color: _small ? _white : Hue.ink))),
      if (steps || !live) both ? const SizedBox(width: 8) : gap,
      if (!steps && !live || both) jump('forward$_far', 'Forward $_far seconds', _far),
      if (both) const SizedBox(width: 8),
      if (steps) step('next', live ? 'Next channel' : 'Next episode', live || next != null, 1),
    ]);
  }

  Widget _times() {
    final now = _now, live = playing.live, total = length.inMilliseconds, left = now?.end.difference(lib.now).inMinutes ?? 0, lag = _lag, size = _tall ? 13.0 : _small ? 14.0 : 16.0, i = live ? -1 : _chapterAt(landing ?? at);
    return Text.rich(live && lag > Duration.zero ? _time(_PlayerScreenState._ago(lag), 600, _white, size) : live ? TextSpan(text: now == null ? 'Live' : left < 1 ? 'Ends now' : '${spell(left)} left', style: type(size, 600)) : TextSpan(children: [
      _time(span(landing ?? at), 600, _white, size),
      if (total > 0) ...[TextSpan(text: ' / ', style: type(size, 500, Hue.bright)), _time(span(length), 500, Hue.bright, size)],
      if (i >= 0 && !_tall) TextSpan(text: '    ${_named(i)}', style: type(size, 500, Hue.bright)),
    ]), maxLines: 1, overflow: TextOverflow.ellipsis);
  }

  /// Says that it is live; behind it, one press goes back there.
  Widget _toLive(bool late) {
    final mark = Container(
      height: 24, padding: EdgeInsets.symmetric(horizontal: late ? 10 : 8), decoration: BoxDecoration(color: late ? Hue.glass : const Color(0xFFE5263A), borderRadius: BorderRadius.circular(late ? 13 : 7)),
      child: Row(mainAxisSize: MainAxisSize.min, children: [if (late) ...[const Ic('following', size: 13), const SizedBox(width: 6)], Text(late ? 'Live' : 'LIVE', style: type(13, 700))]));
    return late ? Press(label: 'Back to live', onTap: _live, radius: 20, child: SizedBox(height: 40, child: Center(widthFactor: 1, child: mark))) : ExcludeSemantics(child: mark);
  }

  Widget _slider(Size size) {
    final now = _now, total = length.inMilliseconds;
    return SizedBox(height: 24, child: playing.live
      ? _room > Duration.zero ? _liveLine(now) : Center(child: Far(now?.part(lib.now) ?? 1, height: 4))
      : Line(
          label: 'Position', part: total == 0 ? 0 : (landing ?? at).inMilliseconds / total, ahead: total == 0 ? 0 : (at + e.ahead).inMilliseconds / total, now: [span(landing ?? at), if (e.chapters.isNotEmpty && _chapterAt(landing ?? at) >= 0) _named(_chapterAt(landing ?? at))].join(', '), says: total == 0 ? null : (v) => span(length * v), dragged: landing != null || _jumping && playing.more?.timeline != null,
          cuts: _cuts, card: total == 0 || playing.more?.timeline == null && e.chapters.isEmpty ? null : _place, cardWidth: (size.width * .21).clamp(_small ? 132 : 180, 300), onAim: (v) { _aims = v; _draw(); },
          onMove: total == 0 ? null : (v) { landing = length * v; _draw(); },
          onLand: total == 0 ? null : (v) { landing = null; _seek(length * v); wake(); }));
  }

  Widget _foot(Size size, double scale) {
    final late = playing.live && _lag > Duration.zero;
    if (_small) {
      final row = Row(children: [
        SizedBox(width: _tall ? 14 : 0),
        Expanded(child: Row(children: [if (playing.live) ...[_toLive(late), const SizedBox(width: 10)], Flexible(child: _times())])),
        if (!_lent || !touch) _button('full', _tall ? 'Full screen' : 'Leave full screen', (_) => _turn(_tall), named: false, inner: 22),
        SizedBox(width: _tall ? 6 : 0),
      ]);
      if (_tall) return SizedBox(height: 54, child: Stack(children: [Positioned(left: 0, right: 0, bottom: 14, child: _away(_card, row)), Positioned(left: 0, right: 0, bottom: 0, child: _slider(size))]));
      Widget word(String icon, String text, VoidCallback tap, {String? label}) => Press(label: label ?? text, onTap: tap, radius: 12, child: Padding(padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 12), child: Row(mainAxisSize: MainAxisSize.min, children: [Ic(icon, size: 20), if (size.width > 480) ...[const SizedBox(width: 8), ConstrainedBox(constraints: const BoxConstraints(maxWidth: 150), child: Text(text, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(14, 600)))]])));
      return Column(mainAxisSize: MainAxisSize.min, children: [
        _away(_card, row), _slider(size),
        Transform.translate(offset: const Offset(-10, 0), child: Row(children: [
          if ((playing.item?.versions.length ?? 0) > 1) Builder(builder: (b) => word('version', version?.name ?? 'Version', () => _versions(b), label: 'Version')),
          const Spacer(),
          if (_listed) Transform.translate(offset: const Offset(20, 0), child: word(playing.live ? 'channel' : playing.episode != null ? 'episodes' : 'layers', _listName, _open)),
        ])),
      ]);
    }
    final full2 = size.width >= 900, gap = SizedBox(width: full2 ? 12 : 8), about = About.of(playing, now: _now, item: item, episode: episode);
    List<Widget> spaced(List<Widget> l) => [for (final (i, w) in l.indexed) ...[if (i > 0) gap, w]];
    return Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      _away(_card, Row(children: [if (playing.live) ...[_toLive(late), const SizedBox(width: 12)], Flexible(child: _times()), SizedBox(height: 22 * scale)])),
      const SizedBox(height: 2),
      _slider(size),
      const SizedBox(height: 10),
      Row(children: [
        Expanded(child: Row(children: spaced([
          if (playing.item != null || playing.channel != null) Flexible(child: _About(about, _hit, () => _side(_storyPage), words: size.width >= 760)),
        ]))),
        _middle(),
        Expanded(child: FittedBox(fit: BoxFit.scaleDown, alignment: Alignment.centerRight, child: Row(mainAxisSize: MainAxisSize.min, children: spaced([
          if (!_slim && (playing.item?.versions.length ?? 0) > 1) _button('version', 'Version', _versions, size: _hit, color: _ground),
          if (!_slim) touch ? _button('sound', 'Audio', (_) => _side(_soundPage), named: true, size: _hit, color: _ground) : _Loud(engine: e, onOpen: (v) => held = v, child: _button(e.volume == 0 ? 'off' : 'sound', 'Audio', (_) => _side(_soundPage), named: false, size: _hit, color: _ground)),
          _subtitles,
          ?_record(context),
          if (_canSend && full2) _cast,
          if (AppleEngine.can && full2) _button('airplay', e.elsewhere.isEmpty ? 'AirPlay' : 'AirPlay, ${e.elsewhere}', (_) => _air(), named: true, size: _hit, color: _ground),
          _gear,
          if (e.canFloat && size.width >= 1100) _button('popup', 'Small window', (_) => _float(), named: true, size: _hit, color: _ground),
          if (!touch) _button('full', full ? 'Leave full screen' : 'Full screen', (_) => _screen(), named: false, size: _hit, color: _ground),
        ])))),
      ]),
      const SizedBox(height: 6),
      SizedBox(height: 38 * scale, child: !_listed ? null : Align(alignment: Alignment.centerLeft, child: Press(label: _listName, onTap: _open, radius: 10, space: 6, child: Row(mainAxisSize: MainAxisSize.min, children: [Text(_listName, style: type(16, 600, Hue.bright)), const SizedBox(width: 6), const Ic('down', size: 18, color: Hue.bright)])))),
    ]);
  }

  /// Whether it is kept, and the other way round.
  (bool, VoidCallback)? get _kept {
    final id = playing.live ? playing.channel?.id : playing.item?.id;
    if (id == null || id.isEmpty) return null;
    final on = lib.saved(id);
    return (on, () { lib.save(id, !on); _draw(); wake(); });
  }

  /// The story, and the way to its page.
  SidePage get _storyPage {
    final a = About.of(playing, now: _now, item: item, episode: episode), i = playing.item;
    return SidePage(a.title, note: a.facts, (c) => [
      if (a.rating case final r?) Padding(padding: const EdgeInsets.fromLTRB(14, 2, 14, 10), child: Align(alignment: Alignment.centerLeft, child: Rated(r, size: 16))),
      if (a.story.isNotEmpty) Padding(padding: const EdgeInsets.fromLTRB(14, 0, 14, 18), child: Text(a.story, style: type(16, 500, Hue.bright, 25))),
      if (i != null && !_lent) SideRow(playing.episode != null ? 'Open the show' : 'Open its page', () { SidePanel.of(c).close(); _toPage(i); }, icon: 'open'),
      if (_kept case final k?) SideRow(k.$1 ? 'Saved' : playing.live ? 'Add to favourites' : 'Save to my list', k.$2, icon: k.$1 ? 'heart_full' : 'heart'),
      if (_listed) SideRow(_listName, () { SidePanel.of(c).close(); _open(); }, icon: playing.live ? 'channel' : 'layers'),
    ]);
  }

  void _toPage(Item i) {
    final n = Navigator.of(context);
    _mayMini ? _minimise() : _over();
    Go.title(n.context, i);
  }
}

/// A round picture of what plays and the way to its story.
class _About extends StatelessWidget {
  const _About(this.about, this.size, this.onTap, {required this.words});
  final About about;
  final double size;
  final VoidCallback onTap;
  final bool words;
  @override
  Widget build(BuildContext context) => Press(label: 'About', onTap: onTap, radius: size / 2, child: Container(
    height: size, padding: EdgeInsets.fromLTRB(6, 6, words ? 20 : 6, 6), decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(size / 2)),
    child: Row(mainAxisSize: MainAxisSize.min, children: [
      _Face(about, size - 12),
      if (words) ...[const SizedBox(width: 12), Flexible(child: Text('About', maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 600)))],
    ])));
}

class _Face extends StatelessWidget {
  const _Face(this.about, this.size);
  final About about;
  final double size;
  @override
  Widget build(BuildContext context) => ClipOval(child: SizedBox.square(dimension: size, child: about.channel != null
    ? ChannelMark(about.channel!, size: size) : about.picture.isEmpty ? const ColoredBox(color: Hue.field, child: Center(child: Ic('film', size: 18))) : Pic(about.picture, width: size)));
}

/// Two taps at a side: a soft half circle there, and how far they went together.
class _Jumped extends StatelessWidget {
  const _Jumped({required this.left, required this.words});
  final bool left;
  final String words;
  @override
  Widget build(BuildContext context) => IgnorePointer(child: Align(alignment: left ? Alignment.centerLeft : Alignment.centerRight, child: FractionallySizedBox(widthFactor: .36, heightFactor: 1, child: TweenAnimationBuilder(
    tween: Tween(begin: 0.0, end: 1.0), duration: const Duration(milliseconds: 160), curve: Curves.easeOut, builder: (_, v, child) => Opacity(opacity: v, child: child),
    child: ClipPath(clipper: _Half(left), child: ColoredBox(color: const Color(0x3DFFFFFF), child: Column(mainAxisAlignment: MainAxisAlignment.center, children: [
      Row(mainAxisAlignment: MainAxisAlignment.center, children: [for (var i = 0; i < 3; i++) Opacity(opacity: left ? 1 - i * .3 : .4 + i * .3, child: Transform.flip(flipX: left, child: const Ic('play', size: 16)))]),
      const SizedBox(height: 6),
      Text(words, maxLines: 1, style: type(14, 600)),
    ])))))));
}

class _Half extends CustomClipper<Path> {
  const _Half(this.left);
  final bool left;
  @override
  Path getClip(Size s) => Path()..addOval(Rect.fromLTRB(left ? -s.width : 0, -s.height * .3, left ? s.width : s.width * 2, s.height * 1.3));
  @override
  bool shouldReclip(_Half old) => old.left != left;
}
