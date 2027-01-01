import 'dart:async';
import 'dart:ui' show PointerDeviceKind;

import 'package:flutter/gestures.dart' show VerticalDragGestureRecognizer;
import 'package:flutter/physics.dart';
import 'package:flutter/widgets.dart';

import '../data.dart';
import '../look.dart';
import 'live_guide.dart';

/// Takes only what goes up where [onlyUp] is said: down is left to the page below.
class _Swipe extends VerticalDragGestureRecognizer {
  _Swipe() : super(supportedDevices: const {PointerDeviceKind.touch, PointerDeviceKind.stylus});
  bool onlyUp = false;
  @override
  bool hasSufficientGlobalDistanceToAccept(PointerDeviceKind kind, double? slop) => super.hasSufficientGlobalDistanceToAccept(kind, slop) && (!onlyUp || globalDistanceMoved < 0);
}

/// Swiping up or down on a touch screen brings the next channel along with the finger. Let go after a third of the way, or with a throw, it stays.
class Zap extends StatefulWidget {
  const Zap({super.key, required this.on, this.onlyUp = false, required this.lib, required this.beside, required this.go, required this.onStart, required this.picture, required this.child});
  final bool on;

  /// Down does something else here: it brings the page back that the picture came from.
  final bool onlyUp;
  final Library lib;

  /// The channel so many places further on.
  final Future<Channel?> Function(int by) beside;
  final Future<void> Function(Channel) go;
  final VoidCallback onStart;
  final Widget picture, child;
  @override
  State<Zap> createState() => _ZapState();
}

class _ZapState extends State<Zap> with SingleTickerProviderStateMixin {
  /// How far the picture is, in heights of the screen: less than 0 is up.
  late final at = AnimationController.unbounded(vsync: this, value: 0);
  final near = <int, Channel>{};
  final now = <String, String>{};
  bool busy = false, held = false;
  int turn = 0;

  @override
  void dispose() { at.dispose(); super.dispose(); }

  void _start(DragStartDetails d) {
    final high = MediaQuery.sizeOf(context).height, y = d.globalPosition.dy;
    held = !busy && y > 32 && y < high - 32; // the edges belong to the device
    if (!held) return;
    at.stop();
    widget.onStart();
    if (near.isEmpty) { for (final by in const [-1, 1]) { unawaited(_ask(by)); } }
  }

  Future<void> _ask(int by) async {
    final mine = turn;
    try {
      final c = await widget.beside(by);
      if (c == null || !mounted || mine != turn) return;
      setState(() => near[by] = c);
      final t = widget.lib.now, on = (await widget.lib.guide(c)).where((p) => p.on(t)).firstOrNull?.name ?? '';
      if (mounted && mine == turn) setState(() => now[c.id] = on);
    } catch (_) { /* then only its name is there */ }
  }

  void _move(DragUpdateDetails d) {
    if (!held) return;
    final v = at.value + d.primaryDelta! / MediaQuery.sizeOf(context).height;
    // Nothing is there: it gives way only a little.
    at.value = widget.onlyUp && v > 0 ? 0 : (near[v < 0 ? 1 : -1] == null ? v.clamp(-.12, .12) : v.clamp(-1.0, 1.0)).toDouble();
  }

  Future<void> _end(double speed) async {
    if (!held) return;
    held = false;
    final v = speed / MediaQuery.sizeOf(context).height, lands = at.value + v * .25, by = lands < 0 ? 1 : -1, c = lands.abs() > .33 && lands.sign == at.value.sign ? near[by] : null;
    final to = c == null ? 0.0 : -by.toDouble();
    busy = c != null;
    if (MediaQuery.disableAnimationsOf(context)) { at.value = to; } else { await at.animateWith(SpringSimulation(SpringDescription.withDampingRatio(mass: 1, stiffness: 320, ratio: 1), at.value, to, v, snapToEnd: true, tolerance: const Tolerance(distance: .002, velocity: .02))); }
    if (c == null || !mounted) return;
    try { await widget.go(c); } finally {
      turn++;
      near.clear(); now.clear();
      busy = false;
      if (mounted) { at.value = 0; setState(() {}); }
    }
  }

  @override
  Widget build(BuildContext context) => Stack(fit: StackFit.expand, children: [
    AnimatedBuilder(animation: at, child: widget.picture, builder: (_, child) => FractionalTranslation(translation: Offset(0, at.value), child: child)),
    for (final by in const [-1, 1]) if (near[by] case final c?) AnimatedBuilder(animation: at, builder: (_, child) => at.value.sign * -by <= 0 ? const SizedBox() : IgnorePointer(child: FractionalTranslation(translation: Offset(0, at.value + by), child: child)),
      child: ColoredBox(color: const Color(0xFF120B1D), child: Align(alignment: Alignment(0, -by.toDouble()), child: Padding(padding: const EdgeInsets.symmetric(horizontal: 32, vertical: 48), child: Row(mainAxisSize: MainAxisSize.min, children: [
        MarkOf(c, size: 64), const SizedBox(width: 18),
        Flexible(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(c.name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(30, 700, const Color(0xFFFFFFFF), 36, -.4)),
          if (now[c.id] case final n? when n.isNotEmpty) Text(n, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 500, Hue.soft)),
        ])),
      ]))))),
    RawGestureDetector(behavior: HitTestBehavior.translucent, gestures: !widget.on ? const {} : {_Swipe: GestureRecognizerFactoryWithHandlers<_Swipe>(_Swipe.new, (s) => s..onlyUp = widget.onlyUp
      ..onStart = _start..onUpdate = _move..onEnd = ((d) => _end(d.primaryVelocity ?? 0))..onCancel = () => _end(0))}, child: widget.child),
  ]);
}
