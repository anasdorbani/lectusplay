part of 'live.dart';

/// What the wide page keeps: how deep one is, where the highlight stands, and in which time.
class _Wide {
  _Wide(DateTime now) : span = Span(now), time = now, across = ScrollController();

  /// 0 the groups, 1 the channels, 2 their programmes.
  int level = 1, row = 0, place = 0;
  Span span;
  DateTime time;
  ScrollController across;
  final groups = ScrollController(), keys = FocusNode(debugLabel: 'Live'), tools = FocusNode(debugLabel: 'Tools', canRequestFocus: false, skipTraversal: true), chips = FocusNode(debugLabel: 'Languages', canRequestFocus: false, skipTraversal: true);
  Timer? later, number;

  /// The digits typed so far, and the channel of that number.
  String typed = '', found = '';
  void dispose() { later?.cancel(); number?.cancel(); for (final d in [across, groups, keys, tools, chips]) { d.dispose(); } }
}

bool _broad(BuildContext context) => switch (Room.of(context)) { Room.wide || Room.desk => true, _ => false };

extension _Broad on _LiveScreenState {
  /// The keyboard is at work here: the highlight is to be seen.
  bool get _lit => wide.keys.hasPrimaryFocus && FocusManager.instance.highlightMode == FocusHighlightMode.traditional;
  Channel? get _here => channels?.elementAtOrNull(wide.row);

  // ---- from level to level
  void _level(int n) {
    if (n == wide.level) return;
    _set(() {
      wide.level = n;
      if (n == 0) { places..reveal(group)..load(); wide.place = math.max(0, places.all.indexOf(group)); }
      if (n == 2) {
        if (!Span(lib.now).from.isAtSameMomentAs(wide.span.from)) wide.span = Span(lib.now);
        wide.time = lib.now;
      }
    });
    wide.keys.requestFocus();
    _show();
    if (n == 2) WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted && wide.across.hasClients) wide.across.jumpTo(wide.span.x(wide.span.half).clamp(0, wide.across.position.maxScrollExtent)); });
  }

  /// Brings [t] into sight on the time line.
  void _toTime(DateTime t, {double part = 0}) => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (!mounted || !wide.across.hasClients) return;
    final p = wide.across.position, view = p.viewportDimension - Span.side, to = (wide.span.x(t) - view * part).clamp(0.0, p.maxScrollExtent);
    calm(context) ? wide.across.jumpTo(to) : wide.across.animateTo(to, duration: glideTime, curve: glide);
  });

  /// What is under the highlight on the time line.
  Programme? _cell() { final c = _here; return c == null ? null : wide.span.cells(guides.got(c)).where((p) => p.on(wide.time)).firstOrNull; }

  void _step(int way) {
    final c = _here;
    if (c == null) return;
    final l = wide.span.cells(guides.got(c)), i = l.indexWhere((p) => p.on(wide.time));
    // Time never runs back by itself, as on the TV: from what is on now the way back is to the channels.
    if (way < 0 && (i <= 0 || l[i].on(lib.now))) return _level(1);
    final n = l.elementAtOrNull(i + way);
    if (n == null) return;
    // A long stretch without programmes is crossed by the half hour.
    final empty = l[i].name.isEmpty, next = wide.time.add(Duration(minutes: 30 * way));
    _set(() => wide.time = empty && l[i].on(next) ? next : way > 0 ? n.start : n.on(lib.now) ? lib.now : n.start);
    final p = wide.across.position, x = wide.span.x(wide.time), end = math.min(wide.span.x(n.end), x + 300);
    if (x < p.pixels || end > p.pixels + p.viewportDimension - Span.side) _toTime(wide.time.subtract(const Duration(minutes: 15)));
  }

  void _shiftDay(int n) {
    final left = wide.span.at(wide.across.offset), to = DateTime(left.year, left.month, left.day + n, left.hour, left.minute);
    _toTime(to);
    _set(() => wide.time = _lit ? to.add(const Duration(minutes: 20)) : wide.time);
  }

  void _past(Channel c) {
    final i = channels?.indexWhere((x) => x.id == c.id) ?? -1;
    _level(2);
    if (i < 0) return;
    final on = guides.got(c)?.where((p) => p.on(lib.now)).firstOrNull;
    _set(() { wide.row = i; wide.time = (on?.start ?? lib.now).subtract(const Duration(minutes: 1)); });
    _toTime(wide.time, part: .7);
  }

  // ---- the keyboard
  void _move(int by) {
    final n = channels?.length ?? 0;
    if (n == 0) return;
    final to = (wide.row + by).clamp(0, n - 1);
    if (to == wide.row) { if (by < 0) _first(wide.chips) || _first(wide.tools); return; }
    if (channels![wide.row].id == _hid?.id) { _set(() => wide.row = to > wide.row ? to - 1 : to); _hid = null; final row = wide.row; _sift(); wide.row = row; return _show(glided: true); }
    _set(() => wide.row = to);
    _show(glided: true);
  }

  void _movePlace(int by) {
    final l = places.all, to = wide.place + by;
    if (to < 0) { _first(wide.chips) || _first(wide.tools); return; }
    if (to >= l.length) return;
    _set(() => wide.place = to);
    final k = Sizes.of(context).k, high = PlaceList.step(k), p = wide.groups.position, y = PlaceList.top(places, to, k);
    if (y < p.pixels) { wide.groups.jumpTo(y); } else if (y + high > p.pixels + p.viewportDimension) { wide.groups.jumpTo(math.min(p.maxScrollExtent, y + high - p.viewportDimension)); }
    // Its channels show beside it once the highlight rests there.
    wide.later?.cancel();
    final to_ = l[to];
    if (!to_.door && !places.opens(to_)) wide.later = Timer(const Duration(milliseconds: 220), () { if (mounted && wide.level == 0) _take(to_); });
  }

  static bool _first(FocusNode n) { final f = n.traversalDescendants.firstOrNull; f?.requestFocus(); return f != null; }

  void _enterPlace(bool right) {
    wide.later?.cancel();
    final p = places.all.elementAtOrNull(wide.place);
    if (p == null) return;
    if (right && (p.door || places.opens(p) && places.open == p)) return _level(1);
    if (_take(p) && !p.door) _level(1);
  }

  /// The next one up or down the list, whatever the highlight does.
  void _zap(int by) {
    final l = channels?.where((c) => c.id != _hid?.id).toList();
    if (l == null || l.isEmpty) return;
    final i = l.indexWhere((c) => c.id == chosen?.id);
    _play(l[i < 0 ? 0 : (i + by) % l.length]);
  }

  void _digit(String d) {
    if (wide.typed.length > 4) return;
    wide.number?.cancel();
    _set(() { wide.typed += d; wide.found = channels?.where((c) => '${c.number}' == wide.typed).firstOrNull?.name ?? ''; });
    wide.number = Timer(const Duration(milliseconds: 1300), () async {
      final n = int.parse(wide.typed);
      var c = channels?.where((c) => c.number == n).firstOrNull;
      if (c == null) { try { c = (await lib.channels(group: _firstGroup())).where((c) => c.number == n).firstOrNull; } catch (_) {} }
      if (!mounted) return;
      _set(() => wide.typed = wide.found = '');
      c == null ? say(context, 'No channel $n') : _play(c);
      _show();
    });
  }

  KeyEventResult _key(FocusNode node, KeyEvent e) {
    if (e is KeyUpEvent) return KeyEventResult.ignored;
    final k = e.logicalKey, pressed = HardwareKeyboard.instance;
    if (pressed.isControlPressed || pressed.isMetaPressed || pressed.isAltPressed) return KeyEventResult.ignored;
    if (k == LogicalKeyboardKey.escape) {
      if (searching) { _close(); wide.keys.requestFocus(); return KeyEventResult.handled; }
      if (_broad(context) && wide.level != 1) { _level(1); return KeyEventResult.handled; }
      return KeyEventResult.ignored;
    }
    if (typing.hasFocus) return KeyEventResult.ignored;
    final digit = RegExp(r'^\d$').hasMatch(k.keyLabel) ? k.keyLabel : k.keyLabel.startsWith('Numpad ') && k.keyLabel.length == 8 && RegExp(r'\d$').hasMatch(k.keyLabel) ? k.keyLabel.substring(7) : null;
    if (digit != null) { _digit(digit); return KeyEventResult.handled; }
    final act = switch (k) {
      LogicalKeyboardKey.pageDown || LogicalKeyboardKey.channelDown => () => _zap(1),
      LogicalKeyboardKey.pageUp || LogicalKeyboardKey.channelUp => () => _zap(-1),
      LogicalKeyboardKey.backspace => () { if (_before case final c?) _play(c); },
      LogicalKeyboardKey.slash => _open,
      _ => null,
    };
    if (act != null) { if (e is KeyDownEvent || k == LogicalKeyboardKey.pageDown || k == LogicalKeyboardKey.pageUp) act(); return KeyEventResult.handled; }
    if (!_broad(context) || searching) return KeyEventResult.ignored;
    if (!wide.keys.hasPrimaryFocus) {
      final tools = wide.tools.hasFocus, chips = wide.chips.hasFocus;
      if (k == LogicalKeyboardKey.arrowDown && (tools || chips)) { if (!(tools && _first(wide.chips))) wide.keys.requestFocus(); return KeyEventResult.handled; }
      if (k == LogicalKeyboardKey.arrowUp && chips) { _first(wide.tools); return KeyEventResult.handled; }
      return KeyEventResult.ignored;
    }
    final level = wide.level, c = _here;
    if (k == LogicalKeyboardKey.arrowLeft && level == 0) return KeyEventResult.ignored; // on to the strip
    final deed = switch (k) {
      LogicalKeyboardKey.arrowUp => () => level == 0 ? _movePlace(-1) : _move(-1),
      LogicalKeyboardKey.arrowDown => () => level == 0 ? _movePlace(1) : _move(1),
      LogicalKeyboardKey.arrowLeft => () => level == 2 ? _step(-1) : _level(0),
      LogicalKeyboardKey.arrowRight => () => level == 0 ? _enterPlace(true) : level == 1 ? _level(2) : _step(1),
      LogicalKeyboardKey.enter || LogicalKeyboardKey.numpadEnter || LogicalKeyboardKey.select || LogicalKeyboardKey.space => () {
        if (e is! KeyDownEvent) return;
        if (level == 0) return _enterPlace(false);
        if (c == null) return;
        if (c.id == _hid?.id) return _undo(c);
        final p = level == 2 ? _cell() : null;
        p == null || p.name.isEmpty ? pick(c) : press(c, p);
      },
      LogicalKeyboardKey.contextMenu => () {
        if (level == 0) { if (places.all.elementAtOrNull(wide.place) case final p?) _held(p); return; }
        if (c != null && c.id != _hid?.id) _more(c, level == 2 ? _cell() : null, _spot());
      },
      _ => null,
    };
    if (deed == null) return KeyEventResult.ignored;
    deed();
    return KeyEventResult.handled;
  }

  /// Where the highlight is on the screen, for its options.
  Offset _spot() { final f = _frame(Sizes.of(context), MediaQuery.sizeOf(context)); return Offset(f.left + f.names + 340, f.top + wide.row * Span.row - (pixels(rows) ?? 0) + Span.row); }

  // ---- the page
  double get _chipsHigh => lib.regions.isEmpty ? 0 : RegionChips.high + 12;
  Frame _frame(Sizes z, Size size) {
    final k = z.k, left = barSpace(context).left - 9;
    return switch (wide.level) {
      0 => Frame(left + (244 * k).roundToDouble(), (34 * k + _chipsHigh).roundToDouble(), (350 * k).roundToDouble(), 0, .8),
      2 => Frame(left, math.max(size.height * .4, 286 * k).roundToDouble(), Span.side - 12, 1, 1),
      _ => Frame(left, (104 * k + _chipsHigh).roundToDouble(), (420 * k).roundToDouble(), 0, 1),
    };
  }

  Widget _broadPage(Rect home, Size size, EdgeInsets safe) {
    final z = Sizes.of(context), k = z.k, left = barSpace(context).left, level = wide.level, to = _frame(z, size), time = calm(context) ? Duration.zero : glideTime, all = channels, right = z.right + safe.right;
    // The words: under the picture's edge, or at the upper left above the programmes.
    final (x, y, scale) = searching ? (math.max(size.width * .62, left + 420 * k + 40), home.bottom - 14 * k, .7)
      : level == 0 ? (math.max(size.width * .529, to.left + to.names + 36), home.bottom - 34 * k, .81)
      : level == 1 ? (math.max(size.width * .417, to.left + to.names + 48), home.bottom - 86 * k, 1.0) : (left, 40 * k, .84);
    Widget tool(String icon, String name, VoidCallback tap, {bool on = false}) => Round(icon, name, tap, size: (46 * k).clamp(42, 56), inner: 22, color: on ? Hue.purple : Hue.shade);
    return Stack(children: [
      // The keyboard lives where the channels are, so that the arrows find the strip beside it.
      Positioned(left: left, top: to.top, width: 200, bottom: 0, child: Focus(focusNode: wide.keys, autofocus: true, child: const SizedBox.expand())),
      if (!searching && all != null) Positioned.fill(child: TweenAnimationBuilder<Frame>(
        tween: FrameTween(end: to), duration: time, curve: glide, onEnd: () => _show(glided: true), // the list may be lower now
        builder: (_, f, _) => all.isEmpty
          ? Stack(children: [Positioned(left: f.left + 9, top: f.top + 8, width: f.names, child: Text(_nothing, style: type(18, 500, Hue.soft, 25)))])
          : LiveRows(channels: all, guides: guides, frame: f, span: wide.span, down: rows, across: wide.across, chosen: chosen?.id, row: wide.row, time: wide.time, lit: _lit && level > 0, deep: level == 2, numbered: !lib.byName, bottom: 18 + safe.bottom,
              onChannel: (c) { _at(c); if (level == 0) _level(1); pick(c); }, onProgramme: (c, p) { _at(c, p); p.name.isEmpty ? pick(c) : press(c, p); }, onMore: (c, p, at) { _at(c, p); _more(c, p, at); }, gone: _hid?.id, onUndo: _undo, onDeep: () => _level(2)))),
      if (!searching && level == 0) Positioned(left: left - 18, top: 34 * k + _chipsHigh, bottom: 0, width: 230 * k, child: ExcludeFocus(child: ScrollConfiguration(behavior: ScrollConfiguration.of(context).copyWith(scrollbars: false), child: PlaceList(places, chosen: group, k: k, scroll: wide.groups,
        row: _lit ? wide.place : null, padding: EdgeInsets.only(bottom: 18 + safe.bottom), hold: _held, onTap: (p) { _set(() => wide.place = math.max(0, places.all.indexOf(p))); if (_take(p) && !p.door) _level(1); wide.keys.requestFocus(); })))),
      if (!searching && level < 2 && lib.regions.isNotEmpty) Positioned(left: left, top: 30 * k, width: (level == 0 ? to.left - left + to.names : to.names) - 9, child: Focus(focusNode: wide.chips, child: const RegionChips())),
      if (!searching && level == 1) Positioned(left: left, top: 46 * k + _chipsHigh, width: 400 * k, child: Align(alignment: Alignment.centerLeft, child: Press(
        label: '${group.name}, choose a group', onTap: _groups, child: SizedBox(height: 44, child: Row(mainAxisSize: MainAxisSize.min, children: [Flexible(child: Text(group.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(28 * k, 700))), const SizedBox(width: 10), const Ic('down', size: 22)]))))),
      if (!searching && level == 2) Positioned(left: left - 8, top: to.top - 44, width: Span.side - 16, height: 44, child: AnimatedBuilder(animation: wide.across, builder: (_, _) => Row(children: [
        Round('left', 'The day before', () => _shiftDay(-1), size: 34, inner: 20, color: _LiveScreenState._none), const SizedBox(width: 4),
        Flexible(child: Text(dayName(wide.span.at((pixels(wide.across) ?? wide.span.x(wide.span.half)) + 60), lib.now), maxLines: 1, overflow: TextOverflow.ellipsis, style: type(20 * k.clamp(.9, 1.2), 700))), const SizedBox(width: 4),
        Round('right', 'The next day', () => _shiftDay(1), size: 34, inner: 20, color: _LiveScreenState._none),
      ]))),
      if (searching) Positioned(left: left - 9, top: 36 * k, bottom: 0, width: 420 * k, child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        _field(), const SizedBox(height: 14), const RegionChips(after: 12), Expanded(child: names != null ? _found(EdgeInsets.only(bottom: 16 + safe.bottom)) : _list(EdgeInsets.only(bottom: 16 + safe.bottom))),
      ])),
      AnimatedPositioned(duration: time, curve: glide, left: x, top: y, width: (level == 2 && !searching ? size.width * .5 - left : size.width - x - right) / scale, child: AnimatedScale(scale: scale, duration: time, curve: glide, alignment: Alignment.topLeft, child: _words(z, level))),
      Positioned(right: right, top: 30 * k, child: Focus(focusNode: wide.tools, child: Row(children: [
        tool('order', lib.byName ? 'Order: by name' : 'Order: by number', () { lib.byName = !lib.byName; say(context, lib.byName ? 'By name' : 'By number'); }), const SizedBox(width: 10),
        if (!searching && level == 0 && (ownOf(lib)?.ownGroups.isNotEmpty ?? false)) ...[tool('layers', 'Your groups', () => _push(const OwnGroupsScreen())), const SizedBox(width: 10)],
        if (!searching && widget.events != null) ...[Pill('Live events', widget.events!), const SizedBox(width: 10)],       // where "All channels" stands on the other page
        if (!searching) ...[tool('calendar', level == 2 ? 'Close the guide' : 'Guide', () => _level(level == 2 ? 1 : 2), on: level == 2), const SizedBox(width: 10), tool('search', 'Search channels and programmes', _open)]
        else tool('search', 'Close the search', _close, on: true),
      ]))),
    ]);
  }

  /// The highlight goes where somebody pressed.
  void _at(Channel c, [Programme? p]) { _set(() { wide.row = math.max(0, channels!.indexOf(c)); if (p != null) wide.time = p.on(lib.now) ? lib.now : p.start; }); wide.keys.requestFocus(); }

  /// What is on where the highlight is, and what comes next.
  Widget _words(Sizes z, int level) {
    final c = searching || !_lit || level == 0 ? chosen : _here ?? chosen;
    if (c == null) return const SizedBox.shrink();
    return Guided(c, guides, builder: (_, g) {
      final now = lib.now, k = z.k, on = g?.where((p) => p.on(now)).firstOrNull, cell = level == 2 && _lit && !searching ? _cell() : null, p = cell != null && cell.name.isNotEmpty ? cell : on, live = p != null && p.on(now), next = level == 1 && !searching && p != null ? g!.where((x) => !x.start.isBefore(p.end)).take(3).toList() : const <Programme>[];
      final facts = type(19 * k, 600, Hue.soft), runs = taping(context, c);
      Widget small(String icon, String name, VoidCallback tap, {Color ink = Hue.soft}) => Round(icon, name, tap, size: 38, inner: 21, color: _LiveScreenState._none, ink: ink);
      return Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        SizedBox(height: 40, child: Row(children: [
          MarkOf(c, size: 34 * k.clamp(1, 1.3)), const SizedBox(width: 13), Flexible(child: Text(c.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(20 * k, 600))), const SizedBox(width: 12),
          small(lib.saved(c.id) ? 'heart_full' : 'heart', lib.saved(c.id) ? 'Remove from favourites' : 'Add to favourites', () => _set(() => lib.save(c.id, !lib.saved(c.id)))),
          if (runs != null) small('record', runs.stop == null ? 'Is being recorded' : 'Stop recording', runs.stop ?? () {}, ink: Hue.bad) else if (live && mayTape(c)) small('record', 'Record', () => tape(context, c, p)),
          Builder(builder: (context) => small('more', 'More', () { final b = context.findRenderObject()! as RenderBox; _more(c, cell == null || cell.name.isEmpty ? null : cell, b.localToGlobal(Offset(b.size.width + 300, b.size.height / 2))); })),
        ])),
        SizedBox(height: 6 * k),
        // Two teams are shown whole, a little smaller where there is less room.
        Semantics(header: true, child: () {
          final name = p?.name ?? c.name, words = Text(name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(48 * k, 700, const Color(0xFFFFFFFF), (58 * k).roundToDouble(), -.5));
          return name.length < 30 ? SizedBox(height: (58 * k).roundToDouble(), child: FittedBox(fit: BoxFit.scaleDown, alignment: Alignment.centerLeft, child: words)) : words;
        }()),
        SizedBox(height: 10 * k),
        if (live) Row(children: [
          Text(clock(p.start), style: facts), const SizedBox(width: 14), Flexible(child: ConstrainedBox(constraints: BoxConstraints(maxWidth: 330 * k), child: Far(p.part(now), height: 4))), const SizedBox(width: 14), Text(clock(p.end), style: facts), const SizedBox(width: 22),
          Flexible(child: Text('${spell(p.end.difference(now).inMinutes + 1)} left', maxLines: 1, overflow: TextOverflow.ellipsis, style: type(18 * k, 500, Hue.dim))),
        ]) else if (p != null) Text('${dayName(p.start, now)}, ${clock(p.start)} to ${clock(p.end)}', maxLines: 1, overflow: TextOverflow.ellipsis, style: facts),
        if (level == 2 && !searching && (p?.plot.isNotEmpty ?? false)) Padding(padding: EdgeInsets.only(top: 14 * k), child: Text(p!.plot, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(18 * k, 500, Hue.soft, (26 * k).roundToDouble()))),
        if (next.isNotEmpty) Padding(padding: EdgeInsets.only(top: 34 * k), child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          for (final p in next) Flexible(child: Padding(padding: EdgeInsets.only(right: 40 * k), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Text(clock(p.start), style: type(17 * k, 600, Hue.lilac)), const SizedBox(height: 2), Text(p.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(19 * k, 600))]))),
        ])),
      ]);
    });
  }
}

/// The number that is being typed.
class _Number extends StatelessWidget {
  const _Number(this.digits, this.name);
  final String digits, name;
  @override
  Widget build(BuildContext context) => Semantics(liveRegion: true, child: Container(
    padding: const EdgeInsets.symmetric(horizontal: 26, vertical: 12), decoration: BoxDecoration(color: const Color(0xF01C1626), borderRadius: BorderRadius.circular(24)),
    child: Row(mainAxisSize: MainAxisSize.min, children: [Text(digits, style: type(32, 700).copyWith(fontFeatures: const [FontFeature.tabularFigures()])), if (name.isNotEmpty) ...[const SizedBox(width: 16), Text(name, style: type(18, 600, Hue.soft))]])));
}
