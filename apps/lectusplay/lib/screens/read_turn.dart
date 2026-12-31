import 'package:material_ui/material_ui.dart';

/// Pages to turn: a swipe follows the finger, a press at a side or an arrow key turns one. Of the pages only the one here and its two neighbours are there.
class Turner extends StatefulWidget {
  const Turner({super.key, required this.page, required this.turned, required this.middle, this.back = false, this.still = false, this.ground = const Color(0xFF000000)});

  /// The page here is 0, the next one 1, the one before -1; null when there is none.
  final Widget? Function(int by) page;
  final void Function(int by) turned;

  /// A press in the middle.
  final VoidCallback middle;

  /// From right to left.
  final bool back;

  /// Fingers do something else now, such as moving a large page.
  final bool still;
  final Color ground;
  @override
  State<Turner> createState() => TurnerState();
}

class TurnerState extends State<Turner> with SingleTickerProviderStateMixin {
  late final move = AnimationController.unbounded(vsync: this)..addListener(() => setState(() {}));
  int _to = 0;
  double wide = 1;
  @override
  void dispose() { move.dispose(); super.dispose(); }

  /// Turns one page on or back.
  void go(int by) {
    _done();
    if (widget.page(by) == null) return;
    if (MediaQuery.disableAnimationsOf(context)) { widget.turned(by); return; }
    _run(by);
  }

  /// What was still turning lies there now.
  void _done() { if (_to == 0) return; final by = _to; _to = 0; move.stop(); move.value = 0; widget.turned(by); }
  void _run(int by) {
    _to = by;
    move.animateTo(by.toDouble(), duration: Duration(milliseconds: (240 * (by - move.value).abs().clamp(.3, 1)).round()), curve: Curves.easeOutCubic).whenCompleteOrCancel(() { if (mounted && _to == by && by != 0) _done(); });
  }

  void _drag(DragUpdateDetails d) {
    final by = -d.primaryDelta! / wide * (widget.back ? -1 : 1), v = move.value + by;
    // Behind the last page it gives way only a little.
    move.value = (v > 0 && widget.page(1) == null || v < 0 && widget.page(-1) == null) ? (move.value + by * .25).clamp(-.12, .12) : v.clamp(-1, 1);
  }
  void _end(DragEndDetails d) {
    final v = -(d.primaryVelocity ?? 0) * (widget.back ? -1 : 1), at = move.value, by = v.abs() > 300 ? (v > 0 ? 1 : -1) : at.abs() > .3 ? at.sign.toInt() : 0;
    if (by != 0 && by.sign == (at == 0 ? by : at.sign.toInt()) && widget.page(by) != null) { _run(by); } else { _to = 0; move.animateTo(0, duration: const Duration(milliseconds: 200), curve: Curves.easeOutCubic); }
  }

  void _press(TapUpDetails d) {
    final x = d.localPosition.dx / wide;
    if (x > .28 && x < .72) return widget.middle();
    go((x >= .72) != widget.back ? 1 : -1);
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(builder: (context, b) {
    wide = b.maxWidth;
    final v = move.value, dir = widget.back ? -1 : 1, other = v == 0 ? null : widget.page(v > 0 ? 1 : -1);
    Widget at(Widget page, double x) => Transform.translate(offset: Offset(x * wide * dir, 0), child: ColoredBox(color: widget.ground, child: SizedBox.expand(child: page)));
    return GestureDetector(
      behavior: HitTestBehavior.opaque, onTapUp: widget.still ? null : _press, onHorizontalDragStart: widget.still ? null : (_) => _done(), onHorizontalDragUpdate: widget.still ? null : _drag, onHorizontalDragEnd: widget.still ? null : _end,
      child: ClipRect(child: Stack(fit: StackFit.expand, children: [at(widget.page(0) ?? const SizedBox.shrink(), -v), if (other != null) at(other, (v > 0 ? 1 : -1) - v)])));
  });
}
