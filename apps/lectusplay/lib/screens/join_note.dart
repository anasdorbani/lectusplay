import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../look.dart';
import '../parts.dart';
import '../rust/api/home.dart' show CameOut, GuestOut;

/// The picture of a kind of device.
String deviceIcon(String kind) => switch (kind) { 'tv' => 'tv', 'computer' => 'desktop', 'browser' => 'globe', _ => 'phone' };

/// Where the same two digits are.
String deviceWhere(String kind) => switch (kind) { 'tv' => 'the TV', 'computer' => 'the computer', 'tablet' => 'the tablet', 'browser' => 'the browser', _ => 'the phone' };

/// The banner at the top, over every page and over a film, which goes on: somebody wants to join ([asks]), or has joined ([came]). Nothing else is blocked by it.
class JoinNote extends StatelessWidget {
  const JoinNote({super.key, this.asks, this.came, required this.onAnswer, required this.onAway});
  final GuestOut? asks;
  final CameOut? came;
  final ValueChanged<bool> onAnswer;

  /// A finger pushed it up: put away, without an answer.
  final VoidCallback onAway;

  static Widget _button(String text, VoidCallback onTap, {bool main = false, double height = 44}) => Press(label: text, radius: height / 2, onTap: onTap, child: Container(
    height: height, padding: const EdgeInsets.symmetric(horizontal: 20), decoration: BoxDecoration(color: main ? Hue.purple : Hue.glass, borderRadius: BorderRadius.circular(height / 2)),
    child: Center(widthFactor: 1, child: Text(text, style: type(16, 600)))));

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context), width = MediaQuery.sizeOf(context).width - safe.horizontal, g = asks, c = came, wide = width >= 600;
    final still = MediaQuery.disableAnimationsOf(context);
    return Align(alignment: Alignment.topCenter, child: Padding(
      padding: EdgeInsets.fromLTRB(12 + safe.left, (wide ? 16 : 8) + safe.top, 12 + safe.right, 0),
      child: AnimatedSwitcher(
        duration: const Duration(milliseconds: 260), reverseDuration: const Duration(milliseconds: 180), switchInCurve: const Cubic(.22, .8, .24, 1), switchOutCurve: Curves.easeIn,
        layoutBuilder: (now, before) => Stack(alignment: Alignment.topCenter, children: [for (final b in before) IgnorePointer(child: b), ?now]),
        transitionBuilder: (child, a) => FadeTransition(opacity: a, child: still ? child : SlideTransition(position: Tween(begin: const Offset(0, -.6), end: Offset.zero).animate(a), child: child)),
        child: g != null ? _Push(key: ValueKey(g.ask), onAway: onAway, child: _card(context, deviceIcon(g.kind), '${g.name} wants to join', wide, g: g))
          : c != null ? _Push(key: ObjectKey(c), onAway: onAway, child: _card(context, deviceIcon(c.kind), '${c.name} is connected', wide))
          : const SizedBox.shrink())));
  }

  Widget _card(BuildContext context, String icon, String title, bool wide, {GuestOut? g}) {
    final words = Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(title, maxLines: wide ? 1 : 2, overflow: TextOverflow.ellipsis, style: type(17, 700, const Color(0xFFFFFFFF), 22)),
      if (g != null) Text('The same number is on ${deviceWhere(g.kind)}', style: type(14, 500, Hue.soft, 19)),
    ]);
    final head = Row(mainAxisSize: g == null ? MainAxisSize.min : MainAxisSize.max, children: [
      Container(width: 46, height: 46, alignment: Alignment.center, decoration: BoxDecoration(color: Hue.here, shape: BoxShape.circle), child: Ic(icon, size: 25)), const SizedBox(width: 14),
      if (g == null) Flexible(child: words) else Expanded(child: words),
      if (g != null) ...[const SizedBox(width: 14), Semantics(label: g.digits.split('').join(' '), excludeSemantics: true, child: Text(g.digits, style: type(32, 700, const Color(0xFFFFFFFF), 38)))] else const SizedBox(width: 10),
      if (g != null && wide) ...[const SizedBox(width: 18), _button('Let it in', () => onAnswer(true), main: true), const SizedBox(width: 8), _button('No', () => onAnswer(false))],
    ]);
    return Semantics(liveRegion: true, container: true, explicitChildNodes: true, child: Container(
      constraints: BoxConstraints(maxWidth: g == null ? 420 : wide ? 620 : 480), padding: EdgeInsets.all(wide || g == null ? 14 : 16),
      decoration: BoxDecoration(color: const Color(0xFF1A1426), borderRadius: BorderRadius.circular(27), border: Border.all(color: const Color(0x1AFFFFFF)), boxShadow: const [BoxShadow(color: Color(0x8C000000), blurRadius: 50, offset: Offset(0, 18))]),
      child: g == null || wide ? head : Column(mainAxisSize: MainAxisSize.min, children: [head, const SizedBox(height: 14), Row(children: [
        Expanded(child: _button('Let it in', () => onAnswer(true), main: true, height: 48)), const SizedBox(width: 8), Expanded(child: _button('No', () => onAnswer(false), height: 48))])])));
  }
}

/// Follows a finger that pushes it up, and springs back when it was only a little.
class _Push extends StatefulWidget {
  const _Push({super.key, required this.onAway, required this.child});
  final VoidCallback onAway;
  final Widget child;
  @override
  State<_Push> createState() => _PushState();
}

class _PushState extends State<_Push> {
  double y = 0;
  bool held = false;
  @override
  Widget build(BuildContext context) => GestureDetector(
    onVerticalDragStart: (_) => setState(() => held = true),
    onVerticalDragUpdate: (d) => setState(() => y = (y + d.delta.dy).clamp(-400, 12)),
    onVerticalDragEnd: (d) { if (y < -28 || d.velocity.pixelsPerSecond.dy < -500) { HapticFeedback.selectionClick(); widget.onAway(); } setState(() { held = false; if (y >= -28) y = 0; }); },
    onVerticalDragCancel: () => setState(() { held = false; y = 0; }),
    child: AnimatedContainer(duration: held ? Duration.zero : const Duration(milliseconds: 200), curve: Curves.easeOut, transform: Matrix4.translationValues(0, y, 0), child: widget.child));
}
