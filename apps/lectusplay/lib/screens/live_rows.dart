import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../data.dart';
import '../look.dart';
import '../parts.dart';
import '../record.dart';
import 'channel_own.dart' show GoneRow;
import 'live_guide.dart';

/// Where the channels stand on a wide page, how wide their names are, how far the programmes beside them are open, and how bright all is.
class Frame {
  const Frame(this.left, this.top, this.names, this.open, this.bright);
  final double left, top, names, open, bright;
  @override
  bool operator ==(Object other) => other is Frame && other.left == left && other.top == top && other.names == names && other.open == open && other.bright == bright;
  @override
  int get hashCode => Object.hash(left, top, names, open, bright);
}

class FrameTween extends Tween<Frame> {
  FrameTween({super.end});
  @override
  Frame lerp(double t) { final a = begin!, b = end!; double m(double x, double y) => x + (y - x) * t; return Frame(m(a.left, b.left), m(a.top, b.top), m(a.names, b.names), m(a.open, b.open), m(a.bright, b.bright)); }
}

/// The days the programmes go through, and where a moment stands in them.
class Span {
  Span(DateTime now) : half = floor(now), from = floor(now).subtract(const Duration(days: 2)), to = floor(now).add(const Duration(days: 5));
  final DateTime half, from, to;
  static const minute = 8.4, row = 66.0, side = 255.0;
  static DateTime floor(DateTime t) => DateTime(t.year, t.month, t.day, t.hour, t.minute < 30 ? 0 : 30);
  double x(DateTime t) => t.difference(from).inSeconds / 60 * minute;
  DateTime at(double x) => from.add(Duration(seconds: (x / minute * 60).round()));

  /// The programmes from edge to edge: where the guide knows nothing, there is an empty one.
  List<Programme> cells(List<Programme>? g) {
    final all = <Programme>[];
    var t = from;
    for (final p in g ?? const <Programme>[]) {
      if (!p.end.isAfter(t) || !p.start.isBefore(to)) continue;
      if (p.start.difference(t).inMinutes >= 1) all.add(Programme('', t, p.start));
      all.add(p);
      t = p.end;
    }
    if (t.isBefore(to)) all.add(Programme('', t, to));
    return all;
  }
}

/// How far [c] is scrolled. While the window changes its shape the old list and the new one hold it together: then the newest counts.
double? pixels(ScrollController c) { final p = c.positions.lastOrNull; return p != null && p.hasPixels ? p.pixels : null; }

/// The channels, each with what is on now. One step to the right their names draw together and the programmes open beside them, as on the TV.
/// Rows are built, and their guides loaded, only when they appear.
class LiveRows extends StatelessWidget {
  const LiveRows({super.key, required this.channels, required this.guides, required this.frame, required this.span, required this.down, required this.across, required this.chosen, required this.row, required this.time,
    required this.lit, required this.deep, required this.numbered, required this.onChannel, required this.onProgramme, required this.onMore, required this.onDeep, this.gone, this.onUndo, this.found = const {}, this.bottom = 18});
  final List<Channel> channels;
  final Guides guides;
  final Frame frame;
  final Span span;
  final ScrollController down, across;

  /// What plays, where the highlight is, and whether it is to be seen: on the channel, or on its programme at [time] when [deep].
  final String? chosen;
  final int row;
  final DateTime time;
  final bool lit, deep, numbered;
  final double bottom;

  /// The programme a channel was found for, by its id.
  final Map<String, Programme> found;
  final ValueChanged<Channel> onChannel;
  final void Function(Channel, Programme) onProgramme;
  final void Function(Channel, Programme?, Offset) onMore;
  final VoidCallback onDeep;

  /// The channel that was just hidden, and what brings it back.
  final String? gone;
  final ValueChanged<Channel>? onUndo;
  Library get lib => guides.lib;
  double get offset => pixels(across) ?? across.initialScrollOffset;

  @override
  Widget build(BuildContext context) => LayoutBuilder(builder: (_, b) {
    final f = frame, wide = f.open > 0 ? b.maxWidth - f.left : f.names, view = math.max(1.0, wide - Span.side), list = ListView.builder(
      key: PageStorageKey(channels.firstOrNull?.id ?? ''), controller: down, itemExtent: Span.row, padding: EdgeInsets.only(bottom: bottom), itemCount: channels.length, itemBuilder: (_, i) => _line(i, view));
    return Stack(children: [
      Positioned(left: f.left, top: f.top - 44, width: wide, bottom: 0, child: Opacity(opacity: f.bright, child: SingleChildScrollView(
        controller: across, scrollDirection: Axis.horizontal, physics: deep ? const ClampingScrollPhysics() : const NeverScrollableScrollPhysics(),
        // Everything stays in place while this scrolls; only the programmes read how far it went.
        child: SizedBox(width: span.x(span.to) + Span.side, height: b.maxHeight, child: AnimatedBuilder(
          animation: across, builder: (_, child) => Align(alignment: Alignment.topLeft, child: Transform.translate(offset: Offset(offset, 0), child: child)),
          child: SizedBox(width: wide, height: b.maxHeight, child: Stack(children: [
            Positioned(left: 0, right: 0, top: 44, bottom: 0, child: list),
            if (f.open > 0) Positioned(left: Span.side, right: 0, top: 0, height: 44, child: Opacity(opacity: f.open, child: ClipRect(child: AnimatedBuilder(animation: across, builder: (_, _) => _times(view))))),
          ])),
        ))))),
    ]);
  });

  Widget _times(double view) {
    final now = lib.now, o = offset, first = span.from.add(Duration(minutes: (o / Span.minute / 30).floor() * 30));
    Widget label(DateTime t, Color c) => Positioned(left: span.x(t) - o, top: 0, bottom: 0, child: Align(alignment: Alignment.centerLeft, child: Text(clock(t), style: type(17, 600, c).copyWith(fontFeatures: const [FontFeature.tabularFigures()]))));
    return Stack(clipBehavior: Clip.none, children: [
      for (var i = 0; i < view / Span.minute / 30 + 1; i++)
        if (first.add(Duration(minutes: 30 * i)) case final t when t.difference(now).inMinutes.abs() >= 8) label(t, Hue.dim),
      label(now, Hue.now),
    ]);
  }

  Widget _line(int i, double view) {
    final c = channels[i];
    if (c.id == gone) return Align(alignment: Alignment.topLeft, child: SizedBox(width: frame.open > 0 ? math.max(420, frame.names) : frame.names, child: GoneRow(c, () => onUndo!(c), high: Span.row - 6, lit: i == row && lit && !deep)));
    return Guided(c, guides, builder: (context, g) {
      final now = lib.now, f = found[c.id], p = f != null && f.end.isAfter(now) ? f : g?.where((p) => p.on(now)).firstOrNull, here = i == row && lit && !deep, on = c.id == chosen, taped = plans.recording(c) != null;
      final line = frame.open > .5 ? (c.number > 0 ? '${c.number}' : '') : p == null ? '' : p.start.isAfter(now) ? '${whenOn(p, now)}, ${p.name}' : p.name, faint = here ? const Color(0xE6FFFFFF) : on ? Hue.soft : Hue.dim;
      return Padding(padding: const EdgeInsets.only(bottom: 6), child: Row(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        SizedBox(width: frame.names, child: _Spot(label: [c.name, if (line.isNotEmpty) line].join(', '), chosen: on, onTap: () => onChannel(c), onMore: (at) => onMore(c, null, at), radius: 14, builder: (over) => AnimatedContainer(
          duration: const Duration(milliseconds: 150), curve: Curves.easeOut, padding: const EdgeInsets.only(left: 9, right: 12),
          decoration: BoxDecoration(color: here ? Hue.purple : on || i == row && lit ? Hue.here : over ? Hue.glass : const Color(0x007C3AED), borderRadius: BorderRadius.circular(14)),
          child: Row(children: [
            MarkOf(c, size: 45, plays: on), const SizedBox(width: 14),
            Expanded(child: Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(c.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(20, 600, const Color(0xFFFFFFFF), 25)),
              if (line.isNotEmpty) Text(line, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 500, faint, 21)),
            ])),
            if (taped) const Padding(padding: EdgeInsets.only(left: 10), child: Dot(Hue.bad)),
            if (numbered && c.number > 0 && frame.open < .5) Padding(padding: const EdgeInsets.only(left: 10), child: Text('${c.number}', style: type(16, 600, faint))),
            if (here && (g?.isNotEmpty ?? false)) _Spot(label: 'Programmes', onTap: onDeep, radius: 14, builder: (_) => const SizedBox(width: 34, height: 60, child: Center(child: Ic('right', size: 20)))),
          ])))),
        if (frame.open > 0) SizedBox(width: math.max(0, Span.side - frame.names)),
        if (frame.open > 0) Expanded(child: Opacity(opacity: frame.open, child: ClipRect(clipper: const _Below(), child: AnimatedBuilder(animation: across, builder: (_, _) {
          final o = offset, n = span.x(now) - o;
          return Stack(clipBehavior: Clip.none, children: [
            if (g == null) const SizedBox.expand() else for (final p in span.cells(g))
              if ((math.max(span.x(p.start), o), math.min(span.x(p.end) - 6, o + view)) case (final l, final r) when r - l > 6) Positioned(left: l - o, width: r - l, top: 0, bottom: 0, child: _cell(i, c, p, r - l)),
            if (n >= 0 && n <= view) Positioned(left: n, bottom: -6, height: 6, width: 2, child: const ColoredBox(color: Hue.now)),
          ]);
        })))),
      ]));
    });
  }

  Widget _cell(int i, Channel c, Programme p, double width) {
    final now = lib.now, here = lit && deep && i == row && p.on(time), on = p.on(now), past = !p.end.isAfter(now), known = p.name.isNotEmpty, again = known && past && canReplay(lib, c, p);
    final ink = here ? const Color(0xFFFFFFFF) : !known || past && !again ? Hue.dim : const Color(0xFFFFFFFF), name = known ? p.name : 'No programme details';
    final set = known && !past ? plans.of(c, p) : null;
    return _Spot(label: known ? '$name, ${clock(p.start)} to ${clock(p.end)}' : name, onTap: () => onProgramme(c, p), onMore: (at) => onMore(c, known ? p : null, at), radius: 10, builder: (over) => Container(
      alignment: Alignment.centerLeft, padding: EdgeInsets.symmetric(horizontal: width < 60 ? 6 : 15), decoration: BoxDecoration(color: here ? Hue.purple : over ? const Color(0x30FFFFFF) : on ? const Color(0x21FFFFFF) : const Color(0x12FFFFFF), borderRadius: BorderRadius.circular(10)),
      child: width < 34 ? null : Row(children: [
        if (set != null) Padding(padding: const EdgeInsets.only(right: 10), child: Dot(set.record ? Hue.bad : Hue.wait)) else if (again && width > 80) Padding(padding: const EdgeInsets.only(right: 9), child: Ic('restart', size: 16, color: ink)),
        Expanded(child: Text(name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(18, here ? 600 : 500, ink, 24))),
      ])));
  }
}

/// Lets the mark of the present show under a row, but nothing beside it.
class _Below extends CustomClipper<Rect> {
  const _Below();
  @override
  Rect getClip(Size s) => Rect.fromLTRB(0, 0, s.width, s.height + 6);
  @override
  bool shouldReclip(_Below old) => false;
}

/// Something in the list: a click or a tap, and with the other button or a long press its options. The keyboard's highlight belongs to the whole list.
class _Spot extends StatefulWidget {
  const _Spot({required this.label, required this.onTap, required this.radius, required this.builder, this.onMore, this.chosen});
  final String label;
  final VoidCallback onTap;
  final ValueChanged<Offset>? onMore;
  final double radius;
  final bool? chosen;
  final Widget Function(bool over) builder;
  @override
  State<_Spot> createState() => _SpotState();
}

class _SpotState extends State<_Spot> {
  bool over = false;
  @override
  Widget build(BuildContext context) => Semantics(button: true, label: widget.label, selected: widget.chosen, excludeSemantics: true, onTap: widget.onTap, child: MouseRegion(
    cursor: SystemMouseCursors.click, onEnter: (_) => setState(() => over = true), onExit: (_) => setState(() => over = false),
    child: GestureDetector(
      behavior: HitTestBehavior.opaque, onTap: widget.onTap, onSecondaryTapUp: widget.onMore == null ? null : (d) => widget.onMore!(d.globalPosition), onLongPressStart: widget.onMore == null ? null : (d) => widget.onMore!(d.globalPosition),
      child: widget.builder(over))));
}
