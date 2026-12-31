import 'dart:async';
import 'dart:math';
import 'dart:ui';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../look.dart';
import 'held.dart';
import '../parts.dart';

/// What a cell of a row needs so that the highlight can come to it.
class Cell {
  const Cell(this.node, this.lit);
  final FocusNode node;
  final ValueChanged<bool> lit;
}

/// One row of a page: its name, and so many cells of one size.
class Strand {
  const Strand(this.title, {String? id, this.note = '', required this.count, this.soon = 0, required this.width, required this.height, required this.cell, this.seen, this.open, this.chips = const [], this.chip = 0, this.onChip, this.under = false, this.start = 0, this.hold, this.play, this.lit, this.tabs = false, this.tail, this.turn, this.between, this.shift = 0}) : id = id ?? title, block = null;

  /// Something of its own height that is not a row of pictures: [count] nodes are in it, side by side for the arrows, or none.
  const Strand.block(this.title, {String? id, this.note = '', this.count = 1, required Widget Function(Cell Function(int i) c) this.block, this.open, this.between, this.seen}) : id = id ?? title, soon = 0, width = 0, height = 0, cell = _none, chips = const [], chip = 0, onChip = null, under = false, start = 0, hold = null, play = null, lit = null, tabs = false, tail = null, turn = null, shift = 0;
  static Widget _none(int i, Cell c) => const SizedBox.shrink();
  final Widget Function(Cell Function(int i) c)? block;

  /// The choices as large words, such as the seasons; the chosen one has an arrow when a press on it leads somewhere.
  final bool tabs;

  /// Stands after the choices at the right edge.
  final Widget Function(FocusNode node)? tail;

  /// When this changes, the row begins at [start] again.
  final Object? turn;

  /// Space under it, when it is not that of the page; and how far the cells stand more to the left.
  final double? between;
  final double shift;

  /// The highlight can come here.
  bool get stop => count > 0 || soon > 0 || chips.isNotEmpty;
  final String id, title, note;

  /// How many there are, and how many shapes stand after them for those on their way.
  final int count, soon;

  /// The row came near the screen.
  final VoidCallback? seen;

  /// Choices beside the name of the row, or [under] it.
  final List<String> chips;
  final int chip;
  final ValueChanged<int>? onChip;
  final bool under;

  /// The cell to begin at.
  final int start;

  /// What a press on its name does.
  final VoidCallback? open;
  final double width, height;
  final Widget Function(int i, Cell c) cell;

  /// Options of a cell, and what the play key does.
  final void Function(int i)? hold, play;

  /// The highlight came to a cell.
  final void Function(int i)? lit;
}

/// Rows under each other. The arrows walk through them as on the TV: left and right stay in a row, up and down come back to where each row was left, and the highlighted row always comes to the same place.
class Strands extends StatefulWidget {
  const Strands(this.rows, {super.key, this.above, required this.left, required this.right, required this.gap, required this.between, this.head = 20, this.bottom = 40, this.up, this.still = false});
  final List<Strand> rows;

  /// Scrolls away with the rows. Without it the rows go under what stands above them.
  final Widget? above;
  final double left, right, gap, between, head, bottom;

  /// Up from the first row.
  final bool Function()? up;

  /// The first highlight is taken even when nobody pressed a key: on a computer there is always one.
  final bool still;
  static const air = 18.0;
  @override
  State<Strands> createState() => StrandsState();
}

class _Mine {
  _Mine(this.at, double from) : scroll = ScrollController(initialScrollOffset: from);
  int at;
  final nodes = <int, FocusNode>{}, chips = <int, FocusNode>{};
  final ScrollController scroll;
  FocusNode node(int i) => nodes[i] ??= FocusNode();
  FocusNode chip(int i) => chips[i] ??= FocusNode();
  void dispose() { for (final n in [...nodes.values, ...chips.values]) { n.dispose(); } scroll.dispose(); }
}

class StrandsState extends State<Strands> {
  final down = Held(), mine = <String, _Mine>{};
  String? here; // the row with the highlight
  String? _wanted; // it goes there as soon as something is in it
  bool taken = false;

  @override
  void didUpdateWidget(Strands oldWidget) {
    super.didUpdateWidget(oldWidget);
    final old = oldWidget;
    final names = {for (final r in widget.rows) r.id};
    final n = widget.above == null ? 0 : 1;
    down.hold((was) {
      if (was < n) return was;
      final i = was - n < old.rows.length ? widget.rows.indexWhere((r) => r.id == old.rows[was - n].id) : -1;
      return i < 0 ? null : i + n;
    });
    for (final r in widget.rows) {
      final m = mine[r.id], was = old.rows.where((o) => o.id == r.id).firstOrNull;
      if (m == null || was == null || was.turn == r.turn) continue;
      m.at = r.start;
      WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted && m.scroll.positions.length == 1) m.scroll.jumpTo((r.start * (r.width + widget.gap)).clamp(0, m.scroll.position.maxScrollExtent).toDouble()); });
    }
    // The highlight is never lost: a row that got shorter keeps it on its last cell, one that went gives it to the next.
    for (final r in widget.rows) {
      final m = mine[r.id];
      if (m == null) continue;
      if (_wanted == r.id && r.count > 0) { final i = widget.rows.indexOf(r); _wanted = null; WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted && i < widget.rows.length) _go(i); }); continue; }
      if (r.count == 0) continue;
      if (m.at >= r.count) m.at = max(0, r.count - 1);
      final had = here == r.id && m.nodes.values.any((n) => n.hasFocus);
      if (had && !m.node(m.at).hasFocus) _soon(() => m.node(m.at));
    }
    if (here != null && !names.contains(here) && widget.rows.isNotEmpty) {
      final gone = mine[here!], at = old.rows.indexWhere((r) => r.id == here).clamp(0, widget.rows.length - 1);
      if (gone != null && gone.nodes.values.any((n) => n.hasFocus)) _soon(() => _of(widget.rows[at]).node(_of(widget.rows[at]).at));
    }
    for (final k in mine.keys.toList()) { if (!names.contains(k)) { final m = mine.remove(k)!; WidgetsBinding.instance.addPostFrameCallback((_) => m.dispose()); } }
  }

  @override
  void dispose() { for (final m in mine.values) { m.dispose(); } down.dispose(); super.dispose(); }

  _Mine _of(Strand r) => mine[r.id] ??= _Mine(r.start, r.start * (r.width + widget.gap));

  /// Asks for the highlight once the cell is there: a list builds only what is near.
  void _soon(FocusNode Function() node, [int tries = 6]) => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (!mounted) return;
    final n = node();
    if (n.context != null) { n.requestFocus(); } else if (tries > 0) { setState(() {}); _soon(node, tries - 1); }
  });

  static const _chip = 40.0;
  double _top(Strand r) => r.tabs ? max((_head * 1.2).ceilToDouble(), r.tail == null ? 40 : 46) : r.chips.isEmpty ? _head : r.under ? _head + 12 + _chip : max(_head, _chip);
  double _high(Strand r) => _top(r) + 14 + r.height + (r.between ?? widget.between);

  /// The next row up or down that the highlight can come to, or -1.
  int _next(int row, int way) { for (var i = row + way; i >= 0 && i < widget.rows.length; i += way) { if (widget.rows[i].stop) return i; } return -1; }

  /// The highlight is on one of the cells.
  bool get hasFocus => mine.values.any((m) => m.nodes.values.any((n) => n.hasFocus) || m.chips.values.any((n) => n.hasFocus));
  double get _head => (MediaQuery.textScalerOf(context).scale(widget.head) * 1.35).ceilToDouble();

  void _go(int row, {int? at}) {
    final r = widget.rows[row], m = _of(r);
    if (r.count == 0 && r.soon == 0 && r.chips.isNotEmpty) { _toChip(r, r.chip); return; }
    m.at = (at ?? m.at).clamp(0, max(0, r.count - 1));
    if (r.count > 0) here = r.id;
    if (down.hasClients && widget.above == null) {
      var y = 0.0;
      for (final x in widget.rows.take(row)) { y += _high(x); }
      final to = min(y, down.position.maxScrollExtent);
      if ((down.offset - to).abs() > 1) down.animateTo(to, duration: const Duration(milliseconds: 240), curve: Curves.easeOutCubic);
    } else {
      _soon(() { final c = m.node(m.at).context; if (c != null) Scrollable.ensureVisible(c, alignment: .5, duration: const Duration(milliseconds: 240), curve: Curves.easeOutCubic); return m.node(m.at); });
    }
    if (r.count == 0) { _wanted = r.id; return; }
    _wanted = null;
    _side(r, m);
    final n = m.node(m.at);
    if (n.context != null) { n.requestFocus(); } else { _soon(() => m.node(m.at)); }
  }

  /// Brings a cell of a row into view, with a bit of the next one.
  void _side(Strand r, _Mine m) {
    if (m.scroll.positions.length != 1) return;
    final p = m.scroll.position, step = r.width + widget.gap, x = m.at * step;
    var to = p.pixels;
    if (x < to + step * .6) to = x - (m.at > 0 ? step * .6 : 0);
    if (x + r.width + widget.left > to + p.viewportDimension - step * .6) to = x + r.width + widget.left - p.viewportDimension + step * .6;
    to = to.clamp(0, p.maxScrollExtent).toDouble();
    if ((to - p.pixels).abs() > 1) m.scroll.animateTo(to, duration: const Duration(milliseconds: 200), curve: Curves.easeOutCubic);
  }

  /// Puts the highlight where it was last, or on the first cell.
  bool focus() {
    if (widget.rows.isEmpty) return false;
    final i = widget.rows.indexWhere((r) => r.id == here && r.stop), to = i < 0 ? _next(-1, 1) : i;
    if (to < 0) return false;
    _go(to);
    return true;
  }

  void _toChip(Strand r, int i) { final n = _of(r).chip(i.clamp(0, r.chips.length - (r.tail == null ? 1 : 0))); if (n.context != null) { n.requestFocus(); Scrollable.ensureVisible(n.context!, alignment: .5, duration: const Duration(milliseconds: 160)); } }

  /// What stands above the rows has the highlight now, and all of it is seen.
  bool _above() {
    if (!(widget.up?.call() ?? false)) return false;
    if (widget.above != null && down.hasClients) down.animateTo(0, duration: const Duration(milliseconds: 240), curve: Curves.easeOutCubic);
    return true;
  }
  void _end() { if (down.hasClients) down.animateTo(down.position.maxScrollExtent, duration: const Duration(milliseconds: 240), curve: Curves.easeOutCubic); }

  KeyEventResult _onChip(Strand r, int row, int at, LogicalKeyboardKey key) {
    if (key == LogicalKeyboardKey.arrowRight) { _toChip(r, at + 1); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.arrowLeft && at > 0) { _toChip(r, at - 1); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.arrowDown) { if (r.count > 0) { _go(row); } else if (_next(row, 1) case final n when n > 0) { _go(n); } return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.arrowUp) { if (_next(row, -1) case final n when n >= 0) { _go(n); } else { _above(); } return KeyEventResult.handled; }
    return KeyEventResult.ignored;
  }

  KeyEventResult _key(FocusNode _, KeyEvent k) {
    if (k is KeyUpEvent) return KeyEventResult.ignored;
    for (final (i, r) in widget.rows.indexed) {
      final at = r.chips.isEmpty ? null : mine[r.id]?.chips.entries.where((e) => e.value.hasFocus).firstOrNull?.key;
      if (at != null) { Pointer.rests = true; return _onChip(r, i, at, k.logicalKey); }
    }
    final row = widget.rows.indexWhere((r) => mine[r.id]?.nodes.values.any((n) => n.hasFocus) ?? false);
    if (row < 0) return KeyEventResult.ignored;
    final r = widget.rows[row], m = _of(r), key = k.logicalKey;
    Pointer.rests = true;
    if (key == LogicalKeyboardKey.arrowRight) { if (m.at + 1 < r.count) _go(row, at: m.at + 1); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.arrowLeft && m.at > 0) { _go(row, at: m.at - 1); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.home && m.at > 0) { _go(row, at: 0); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.end) { _go(row, at: r.count - 1); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.arrowDown) { if (_next(row, 1) case final n when n > 0) { _go(n); } else if (r.block != null || row + 1 < widget.rows.length) { _end(); } return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.arrowUp) {
      if (r.chips.isNotEmpty) { _toChip(r, r.chip); return KeyEventResult.handled; }
      if (_next(row, -1) case final n when n >= 0) { _go(n); return KeyEventResult.handled; }
      if (k is KeyDownEvent && _above()) return KeyEventResult.handled;
      return widget.above == null ? KeyEventResult.handled : KeyEventResult.ignored;
    }
    if (k is! KeyDownEvent) return KeyEventResult.ignored;
    if (key == LogicalKeyboardKey.contextMenu && r.hold != null) { r.hold!(m.at); return KeyEventResult.handled; }
    if ((key == LogicalKeyboardKey.mediaPlayPause || key == LogicalKeyboardKey.mediaPlay) && r.play != null) { r.play!(m.at); return KeyEventResult.handled; }
    return KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) {
    if (widget.still && !taken && widget.rows.isNotEmpty) {
      taken = true;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        final scope = mounted ? FocusScope.of(context) : null;
        // Only where nothing is highlighted yet, and not over a menu or a field somebody is in.
        if (scope != null && scope.hasFocus && scope.focusedChild == null) focus();
      });
    }
    final n = widget.above == null ? 0 : 1;
    final list = Focus(canRequestFocus: false, skipTraversal: true, onKeyEvent: _key, child: ScrollConfiguration(
      behavior: ScrollConfiguration.of(context).copyWith(dragDevices: PointerDeviceKind.values.toSet(), scrollbars: false),
      child: ListView.builder(
        controller: down, primary: false, scrollCacheExtent: const ScrollCacheExtent.pixels(500), padding: EdgeInsets.only(top: n == 0 ? Strands.air : 0, bottom: widget.bottom), itemCount: widget.rows.length + n,
        // Rows that come in between don't make those below anew.
        findChildIndexCallback: (k) { final i = widget.rows.indexWhere((r) => ValueKey(r.id) == k); return i < 0 ? null : i + n; },
        itemBuilder: (_, i) => i < n ? widget.above! : _row(widget.rows[i - n]))));
    return n == 1 ? list : ShaderMask(
      blendMode: BlendMode.dstIn,
      shaderCallback: (r) => const LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter, colors: [Color(0x00000000), Color(0xFF000000)]).createShader(Rect.fromLTWH(0, 0, r.width, Strands.air - 2)),
      child: list);
  }

  Widget _row(Strand r) {
    final m = _of(r);
    if (r.seen != null) scheduleMicrotask(r.seen!);
    if (r.block case final block?) {
      return Padding(key: ValueKey(r.id), padding: EdgeInsets.fromLTRB(widget.left, 0, widget.right, r.between ?? widget.between), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        if (r.title.isNotEmpty) ...[Align(alignment: Alignment.centerLeft, child: _name(r)), const SizedBox(height: 14)],
        block((i) => Cell(m.node(i), (on) { if (on) { m.at = i; here = r.id; _wanted = null; } })),
      ]));
    }
    return SizedBox(key: ValueKey(r.id), height: _high(r), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      SizedBox(height: _top(r), child: r.tabs ? _tabs(r, m) : r.chips.isEmpty ? Padding(padding: EdgeInsets.only(left: widget.left, right: widget.right), child: Align(alignment: Alignment.centerLeft, child: _name(r)))
        : r.under ? Column(crossAxisAlignment: CrossAxisAlignment.start, children: [SizedBox(height: _head, child: Padding(padding: EdgeInsets.only(left: widget.left, right: widget.right), child: _name(r))), const SizedBox(height: 12), Expanded(child: _chips(r, m, widget.left))])
        : Row(children: [Padding(padding: EdgeInsets.only(left: widget.left, right: 20), child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 420), child: _name(r))), Expanded(child: _chips(r, m, 0))])),
      const SizedBox(height: 14),
      if (r.height > 0) SizedBox(height: r.height, child: _edge(Sideways(controller: m.scroll, step: r.width + widget.gap, left: widget.left, right: widget.right, child: ListView.builder(
        key: PageStorageKey(r.id), controller: m.scroll, scrollDirection: Axis.horizontal, clipBehavior: Clip.none, scrollCacheExtent: ScrollCacheExtent.pixels(r.width * 1.5),
        padding: EdgeInsets.only(left: max(0, widget.left - r.shift), right: max(widget.right - widget.gap, 0)), itemCount: r.count + r.soon, itemExtent: r.width + widget.gap,
        itemBuilder: (_, i) => Align(alignment: Alignment.centerLeft, child: i >= r.count ? Pulse(width: r.width, height: r.height, radius: 12) : r.cell(i, Cell(m.node(i), (on) { if (on) { m.at = i; here = r.id; _wanted = null; r.lit?.call(i); } }))))))),
    ]));
  }

  /// Beside the menu, what was scrolled to the left fades away instead of running under it.
  Widget _edge(Widget row) => widget.left < 90 ? row : ShaderMask(
    blendMode: BlendMode.dstIn,
    shaderCallback: (r) => LinearGradient(colors: const [Color(0x00000000), Color(0x00000000), Color(0xFF000000)], stops: [0, (widget.left - 34) / r.width, (widget.left - 7) / r.width]).createShader(r),
    child: row);

  /// What goes on behind the button at the right melts away before it.
  Widget _melt(bool on, Widget row) => !on ? row : ShaderMask(
    blendMode: BlendMode.dstIn, shaderCallback: (r) => LinearGradient(colors: const [Color(0xFF000000), Color(0x00000000)], stops: [1 - 28 / max(56, r.width), 1]).createShader(r), child: ClipRect(clipper: const _Sides(), child: row));

  /// Large words, the chosen one white.
  Widget _tabs(Strand r, _Mine m) {
    final size = (widget.head * 1.2).roundToDouble();
    return Row(children: [
      Expanded(child: _melt(r.tail != null, _edge(SingleChildScrollView(
        scrollDirection: Axis.horizontal, clipBehavior: Clip.none, padding: EdgeInsets.only(left: widget.left, right: 24),
        child: Row(spacing: size, children: [for (var i = 0; i < r.chips.length; i++) _Tab(r.chips[i], on: i == r.chip, arrow: i == r.chip && r.open != null, size: size, node: m.chip(i), onTap: i == r.chip ? r.open ?? () {} : () => r.onChip?.call(i))]))))),
      if (r.tail != null) Padding(padding: EdgeInsets.only(left: 12, right: widget.right), child: r.tail!(m.chip(r.chips.length))),
    ]);
  }

  Widget _name(Strand r) => Heading(r.title, note: r.note, size: widget.head, onTap: r.open);

  Widget _chips(Strand r, _Mine m, double left) => ListView.separated(
    scrollDirection: Axis.horizontal, clipBehavior: Clip.none, padding: EdgeInsets.only(left: left, right: widget.right), itemCount: r.chips.length, separatorBuilder: (_, _) => const SizedBox(width: 8),
    itemBuilder: (_, i) => Press(label: r.chips[i], chosen: i == r.chip, node: m.chip(i), radius: _chip / 2, onTap: () => r.onChip?.call(i), child: AnimatedContainer(
      duration: const Duration(milliseconds: 140), alignment: Alignment.center, padding: const EdgeInsets.symmetric(horizontal: 18), decoration: BoxDecoration(color: i == r.chip ? const Color(0xFFFFFFFF) : Hue.glass, borderRadius: BorderRadius.circular(_chip / 2)),
      child: Text(r.chips[i], style: type(15, 600, i == r.chip ? Hue.ink : const Color(0xFFFFFFFF))))));
}

class _Tab extends StatefulWidget {
  const _Tab(this.text, {required this.on, required this.arrow, required this.size, required this.node, required this.onTap});
  final String text;
  final bool on, arrow;
  final double size;
  final FocusNode node;
  final VoidCallback onTap;
  @override
  State<_Tab> createState() => _TabState();
}

class _TabState extends State<_Tab> {
  @override
  void initState() { super.initState(); if (widget.on) _see(); }
  @override
  void didUpdateWidget(_Tab old) { super.didUpdateWidget(old); if (widget.on && !old.on) _see(); }
  void _see() => WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) Scrollable.maybeOf(context)?.position.ensureVisible(context.findRenderObject()!, alignment: .3); });
  @override
  Widget build(BuildContext context) => Press(label: widget.arrow ? '${widget.text}, all about it' : widget.text, chosen: widget.on, node: widget.node, radius: 10, onTap: widget.onTap, child: Row(mainAxisSize: MainAxisSize.min, children: [
    Text(widget.text, style: type(widget.size, 700, widget.on ? const Color(0xFFFFFFFF) : const Color(0x80C9C3D6))),
    if (widget.arrow) Padding(padding: const EdgeInsets.only(left: 6), child: Ic('right', size: widget.size * .86, color: Hue.soft)),
  ]));
}

/// A row that goes on beyond the edge shows an arrow there while the pointer is over it.
class Sideways extends StatefulWidget {
  const Sideways({super.key, required this.controller, required this.step, this.left = 0, this.right = 0, required this.child});
  final ScrollController controller;
  final double step, left, right;
  final Widget child;
  @override
  State<Sideways> createState() => _SidewaysState();
}

class _SidewaysState extends State<Sideways> {
  bool over = false;
  void _turn(int way) {
    final p = widget.controller.position, page = max(1, (p.viewportDimension - widget.left - widget.right) ~/ widget.step) * widget.step;
    // Always whole pictures from the left edge on.
    final to = (((p.pixels + way * page) / widget.step).round() * widget.step).clamp(0, p.maxScrollExtent).toDouble();
    widget.controller.animateTo(to, duration: const Duration(milliseconds: 360), curve: Curves.easeOutCubic);
  }

  @override
  Widget build(BuildContext context) => MouseRegion(
    opaque: false, onEnter: (_) => setState(() => over = true), onExit: (_) => setState(() => over = false),
    child: Stack(clipBehavior: Clip.none, fit: StackFit.expand, children: [
      widget.child,
      ListenableBuilder(listenable: widget.controller, builder: (_, _) {
        final p = widget.controller.positions.length == 1 && widget.controller.position.hasContentDimensions ? widget.controller.position : null;
        Widget arrow(bool right, bool on) => Positioned(top: 0, bottom: 0, left: right ? null : max(widget.left - 22, 8), right: right ? 12 : null, child: IgnorePointer(ignoring: !on, child: AnimatedOpacity(
          opacity: on ? 1 : 0, duration: const Duration(milliseconds: 150), child: ExcludeFocus(child: Center(child: Round(right ? 'right' : 'left', right ? 'Further' : 'Back to the left', () => _turn(right ? 1 : -1), named: false, inner: 22, color: const Color(0xD91C1626)))))));
        return Stack(fit: StackFit.expand, clipBehavior: Clip.none, children: [arrow(false, over && p != null && p.pixels > 4), arrow(true, over && p != null && p.pixels < p.maxScrollExtent - 4)]);
      }),
    ]));
}

/// Many posters under each other, of which only those near the screen are there. The arrows walk through it; left at its edge and up from its first line go out.
class Wall extends StatefulWidget {
  const Wall({super.key, required this.count, required this.cell, required this.width, required this.gap, required this.left, required this.right, this.top = 18, this.bottom = 40, this.up, this.hold, this.lit});
  final int count;
  final Widget Function(int i, double width, Cell c) cell;

  /// About how wide a poster is; they fill the line.
  final double width, gap, left, right, top, bottom;
  final VoidCallback? up;
  final void Function(int i)? hold, lit;
  @override
  State<Wall> createState() => WallState();
}

class WallState extends State<Wall> {
  final scroll = ScrollController(), nodes = <int, FocusNode>{};
  int at = 0, columns = 1;
  double step = 1;
  @override
  void dispose() { for (final n in nodes.values) { n.dispose(); } scroll.dispose(); super.dispose(); }
  FocusNode _node(int i) => nodes[i] ??= FocusNode();
  bool focus() { if (widget.count == 0) return false; _go(min(at, widget.count - 1)); return true; }

  void _go(int i, [int tries = 6]) {
    at = i;
    if (scroll.hasClients) {
      final p = scroll.position, y = widget.top + (i ~/ columns) * step, to = (y - (p.viewportDimension - step) / 2).clamp(0, p.maxScrollExtent).toDouble();
      if (tries == 6 && (y < p.pixels + 10 || y + step > p.pixels + p.viewportDimension - 10)) scroll.animateTo(to, duration: const Duration(milliseconds: 220), curve: Curves.easeOutCubic);
    }
    final n = _node(i);
    if (n.context != null) { n.requestFocus(); } else if (tries > 0) { WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted && at == i) _go(i, tries - 1); }); WidgetsBinding.instance.scheduleFrame(); }
  }

  KeyEventResult _key(FocusNode _, KeyEvent k) {
    if (k is KeyUpEvent || widget.count == 0) return KeyEventResult.ignored;
    final key = k.logicalKey, last = widget.count - 1, page = scroll.hasClients ? max(1, scroll.position.viewportDimension ~/ step) * columns : columns;
    Pointer.rests = true;
    if (key == LogicalKeyboardKey.arrowRight) { if (at < last) _go(at + 1); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.arrowLeft) { if (at % columns == 0) return KeyEventResult.ignored; _go(at - 1); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.arrowDown) { if (at ~/ columns < last ~/ columns) _go(min(last, at + columns)); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.arrowUp) { if (at >= columns) { _go(at - columns); } else if (widget.up != null) { widget.up!(); } else { return KeyEventResult.ignored; } return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.pageDown) { _go(min(last, at + page)); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.pageUp) { _go(max(at % columns, at - page)); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.home) { _go(0); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.end) { _go(last); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.contextMenu && widget.hold != null) { widget.hold!(at); return KeyEventResult.handled; }
    return KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) => Focus(canRequestFocus: false, skipTraversal: true, onKeyEvent: _key, child: LayoutBuilder(builder: (_, b) {
    final w = b.maxWidth - widget.left - widget.right;
    columns = max(3, ((w + widget.gap) / (widget.width + widget.gap)).round());
    final cell = (w - widget.gap * (columns - 1)) / columns;
    step = cell * 1.5 + widget.gap;
    return ScrollConfiguration(behavior: ScrollConfiguration.of(context).copyWith(dragDevices: PointerDeviceKind.values.toSet()), child: GridView.builder(
      controller: scroll, primary: false, padding: EdgeInsets.fromLTRB(widget.left, widget.top, widget.right, widget.bottom), itemCount: widget.count, scrollCacheExtent: ScrollCacheExtent.pixels(step),
      keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
      gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(crossAxisCount: columns, childAspectRatio: 2 / 3, mainAxisSpacing: widget.gap, crossAxisSpacing: widget.gap),
      itemBuilder: (_, i) => widget.cell(i, cell, Cell(_node(i), (on) { if (on) { at = i; widget.lit?.call(i); } }))));
  }));
}

/// Cuts at the sides only: the ring around a word may stand out above and below.
class _Sides extends CustomClipper<Rect> {
  const _Sides();
  @override
  Rect getClip(Size size) => Rect.fromLTRB(0, -20, size.width, size.height + 20);
  @override
  bool shouldReclip(_Sides old) => false;
}
