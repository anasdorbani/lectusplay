import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../look.dart';
import '../parts.dart';

/// The line that can be dragged: lilac for what is seen, lighter for what is loaded. Thin until the pointer is on it; then it grows and [says] what is there.
class Line extends StatefulWidget {
  const Line({super.key, required this.label, required this.part, this.ahead = 0, this.now, this.says, this.color = Hue.lilac, this.high = 24, this.dragged = false, this.cuts = const [], this.card, this.cardWidth = 200, this.onAim, this.onMove, this.onLand});
  final String label;
  final double part, ahead, high;

  /// The place in words, for people who listen to it.
  final String? now;
  final String Function(double part)? says;
  final Color color;
  final bool dragged;
  final ValueChanged<double>? onMove, onLand;

  /// Small gaps, where chapters begin.
  final List<double> cuts;

  /// Stands above the place instead of what it [says], its picture [cardWidth] wide. [onAim] hears when the pointer comes and goes.
  final Widget Function(double part, double width)? card;
  final double cardWidth;
  final ValueChanged<bool>? onAim;
  @override
  State<Line> createState() => _LineState();
}

class _LineState extends State<Line> {
  /// Where the pointer is, in dots from the left.
  double? over;

  @override
  Widget build(BuildContext context) => LayoutBuilder(builder: (_, b) {
    final w = b.maxWidth, p = widget.part.clamp(0.0, 1.0), land = widget.onLand, big = over != null || widget.dragged;
    double at(Offset o) => (o.dx / w).clamp(0, 1);
    String percent(double v) => '${(v.clamp(0, 1) * 100).round()}%';
    const quick = Duration(milliseconds: 120);
    final x = widget.dragged ? w * p : over ?? 0, cw = math.min(math.max(widget.cardWidth, 250.0), w); // a name may be wider than the picture
    return Semantics(
      slider: true, label: widget.label, value: widget.now ?? percent(p), increasedValue: percent(p + .05), decreasedValue: percent(p - .05),
      onIncrease: land == null ? null : () => land((p + .05).clamp(0, 1)), onDecrease: land == null ? null : () => land((p - .05).clamp(0, 1)),
      child: MouseRegion(
        cursor: land == null ? MouseCursor.defer : SystemMouseCursors.click, opaque: false,
        onHover: land == null ? null : (e) { if (over == null) widget.onAim?.call(true); setState(() => over = e.localPosition.dx.clamp(0, w)); }, onExit: (_) { if (over != null) widget.onAim?.call(false); setState(() => over = null); },
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTapUp: land == null ? null : (d) => land(at(d.localPosition)),
          onHorizontalDragStart: widget.onMove == null ? null : (d) => widget.onMove!(at(d.localPosition)),
          onHorizontalDragUpdate: widget.onMove == null ? null : (d) { if (over != null) over = d.localPosition.dx.clamp(0, w); widget.onMove!(at(d.localPosition)); },
          onHorizontalDragEnd: land == null ? null : (_) => land(p),
          onHorizontalDragCancel: land == null ? null : () { if (widget.dragged) land(p); },
          child: SizedBox(height: widget.high, child: Stack(clipBehavior: Clip.none, alignment: Alignment.centerLeft, children: [
            Positioned.fill(child: Center(child: AnimatedContainer(duration: quick, curve: Curves.easeOut, height: big ? 7 : 4, child: Far(p, height: big ? 7 : 4, ahead: widget.ahead, color: widget.color, cuts: widget.cuts)))),
            Positioned(left: w * p - 7, child: AnimatedScale(scale: big ? 1.3 : 1, duration: quick, curve: Curves.easeOut, child: Container(width: 14, height: 14, decoration: const BoxDecoration(color: Color(0xFFFFFFFF), shape: BoxShape.circle)))),
            if (widget.card case final card?) ...[
              if (big && (x - w * p).abs() > 8) Positioned(left: (x - 1.5).clamp(0, math.max(0, w - 3)), child: IgnorePointer(child: Container(width: 3, height: 16, decoration: BoxDecoration(color: const Color(0xFFFFFFFF), borderRadius: BorderRadius.circular(2))))),
              if (big) Positioned(left: (x - cw / 2).clamp(0, math.max(0, w - cw)), width: cw, bottom: widget.high / 2 + 16, child: IgnorePointer(child: ExcludeSemantics(child: Center(child: card(widget.dragged ? p : w == 0 ? 0 : x / w, math.min(widget.cardWidth, w)))))),
            ] else if (widget.says case final says?) Positioned(left: (x - 60).clamp(0, math.max(0, w - 120)), width: 120, bottom: widget.high / 2 + 14, child: IgnorePointer(child: ExcludeSemantics(child: AnimatedOpacity(opacity: big ? 1 : 0, duration: quick, child: Center(child: Container(
              padding: const EdgeInsets.symmetric(horizontal: 11, vertical: 5), decoration: BoxDecoration(color: const Color(0xF21C1626), borderRadius: BorderRadius.circular(10)),
              child: Text(says(widget.dragged ? p : w == 0 ? 0 : x / w), style: type(15, 600).copyWith(fontFeatures: const [FontFeature.tabularFigures()])))))))),
          ])))));
  });
}

/// The two shapes everybody knows. One flows into the other, and a press in between turns it round.
class PlayGlyph extends StatefulWidget {
  const PlayGlyph(this.playing, {super.key, required this.size, this.color = const Color(0xFFFFFFFF)});
  final bool playing;
  final Color color;
  final double size;
  @override
  State<PlayGlyph> createState() => _PlayGlyphState();
}

class _PlayGlyphState extends State<PlayGlyph> with SingleTickerProviderStateMixin {
  late final turn = AnimationController(vsync: this, duration: const Duration(milliseconds: 150), value: widget.playing ? 0 : 1);
  late final way = CurvedAnimation(parent: turn, curve: Curves.easeInOut);
  @override
  void didUpdateWidget(PlayGlyph old) { super.didUpdateWidget(old); if (old.playing != widget.playing) widget.playing ? turn.reverse() : turn.forward(); }
  @override
  void dispose() { way.dispose(); turn.dispose(); super.dispose(); }
  @override
  Widget build(BuildContext context) => CustomPaint(size: Size.square(widget.size), painter: _Glyph(way, widget.color));
}

class _Glyph extends CustomPainter {
  _Glyph(this.turn, this.color) : super(repaint: turn);
  final Color color;
  final Animation<double> turn;

  // On 24 by 24: the two bars, and the two halves of the triangle they become.
  static const _bars = [[(7.0, 4.5), (10.2, 4.5), (10.2, 19.5), (7.0, 19.5)], [(13.8, 4.5), (17.0, 4.5), (17.0, 19.5), (13.8, 19.5)]],
    _play = [[(8.2, 5.2), (14.4, 8.95), (14.4, 15.05), (8.2, 18.8)], [(14.4, 8.95), (19.9, 12.0), (19.9, 12.0), (14.4, 15.05)]];

  @override
  void paint(Canvas canvas, Size size) {
    final t = turn.value, all = Path();
    for (var i = 0; i < 2; i++) {
      final p = [for (var j = 0; j < 4; j++) Offset(_bars[i][j].$1 + (_play[i][j].$1 - _bars[i][j].$1) * t, _bars[i][j].$2 + (_play[i][j].$2 - _bars[i][j].$2) * t)];
      all.addPolygon(p, true);
    }
    canvas.scale(size.width / 24);
    if (color == const Color(0xFFFFFFFF)) canvas.drawPath(all.shift(const Offset(0, .6)), Paint()..color = const Color(0x73000000)..maskFilter = const MaskFilter.blur(BlurStyle.normal, 2.4));
    canvas.drawPath(all, Paint()..color = color);
    canvas.drawPath(all, Paint()..color = color..style = PaintingStyle.stroke..strokeWidth = 1 + t..strokeJoin = StrokeJoin.round);
  }

  @override
  bool shouldRepaint(_Glyph old) => old.turn != turn || old.color != color;
}

/// Waiting for the picture: a ring around the place of the glyph. It comes only after a moment, so what is quick never flickers.
class Waiting extends StatefulWidget {
  const Waiting(this.on, {super.key, required this.size});
  final bool on;
  final double size;
  @override
  State<Waiting> createState() => _WaitingState();
}

class _WaitingState extends State<Waiting> with TickerProviderStateMixin {
  late final spin = AnimationController(vsync: this, duration: const Duration(milliseconds: 900));
  late final seen = AnimationController(vsync: this, duration: const Duration(milliseconds: 560), reverseDuration: const Duration(milliseconds: 140))..addStatusListener((s) { if (s == AnimationStatus.dismissed) spin.stop(); });
  late final fade = CurvedAnimation(parent: seen, curve: const Interval(.65, 1), reverseCurve: Curves.easeOut);
  void _go() { if (widget.on) { spin.repeat(); seen.forward(); } else { seen.reverse(); } }
  @override
  void initState() { super.initState(); _go(); }
  @override
  void didUpdateWidget(Waiting old) { super.didUpdateWidget(old); if (old.on != widget.on) _go(); }
  @override
  void dispose() { fade.dispose(); seen.dispose(); spin.dispose(); super.dispose(); }
  @override
  Widget build(BuildContext context) => IgnorePointer(child: Semantics(label: widget.on ? 'Loading' : null, child: FadeTransition(opacity: fade, child: RotationTransition(turns: spin, child: CustomPaint(size: Size.square(widget.size), painter: const _Arc())))));
}

class _Arc extends CustomPainter {
  const _Arc();
  @override
  void paint(Canvas canvas, Size size) => canvas.drawArc((Offset.zero & size).deflate(2), 0, math.pi * .55, false, Paint()..color = const Color(0xFFFFFFFF)..style = PaintingStyle.stroke..strokeWidth = 3..strokeCap = StrokeCap.round);
  @override
  bool shouldRepaint(_Arc old) => false;
}
