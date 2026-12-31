import 'dart:math';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart' hide Step;

import '../data.dart';
import '../faces.dart';
import '../look.dart';
import '../parts.dart';
import '../people.dart' show People;

/// "Who's watching?": everybody's picture, the last one highlighted.
/// It only asks: lib/start.dart does what follows.
class WhoPage extends StatefulWidget {
  const WhoPage({super.key, required this.people, required this.me, required this.onPick, required this.onAdd, required this.onEdit, this.onClose, this.locked, this.gone});
  final List<Person> people;
  final Person me;

  /// With the place of the picture on the screen, from where it flies.
  final void Function(Person, Rect) onPick;
  /// Null where the people cannot be changed.
  final VoidCallback? onAdd, onEdit;

  /// Somebody opened this page from Home and can go back.
  final VoidCallback? onClose;

  /// The PIN is asked for this one.
  final bool Function(Person)? locked;

  /// This picture is flying, so its place is empty.
  final String? gone;
  @override
  State<WhoPage> createState() => _WhoState();
}

class _WhoState extends State<WhoPage> {
  final nodes = <String, FocusNode>{};
  late String at = widget.me.id;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) _node(widget.me.id).requestFocus(); });
  }
  @override
  void dispose() {
    for (final n in nodes.values) { n.dispose(); }
    super.dispose();
  }

  FocusNode _node(String id) => nodes[id] ??= FocusNode(debugLabel: 'who $id');

  KeyEventResult _key(FocusNode _, KeyEvent k) {
    if (k is! KeyDownEvent || k.logicalKey != LogicalKeyboardKey.escape || widget.onClose == null) return KeyEventResult.ignored;
    widget.onClose!();
    return KeyEventResult.handled;
  }

  /// The columns and the size that fill the room best: big pictures first, then no empty places, then few rows.
  static (int, double) fit(int n, double width, double height, double ideal, double gap, double below) {
    const least = 88.0; // below that the page scrolls
    var best = (1, 0.0), points = double.negativeInfinity;
    for (var c = 1; c <= n; c++) {
      final rows = (n / c).ceil(), wide = (width - gap * (c - 1)) / c, s = min(ideal, min(wide, max(least, (height - gap * (rows - 1)) / rows - below)));
      if (wide < least && c > 2) break;
      final hidden = max(0.0, rows * (s + below) + gap * (rows - 1) - height);
      final p = (min(s / ideal, .85) * 100).roundToDouble() * 100 - hidden * 100 - (rows * c - n) * 10 - rows;
      if (p > points) { points = p; best = (c, s); }
    }
    return best;
  }

  @override
  Widget build(BuildContext context) => Focus(canRequestFocus: false, skipTraversal: true, onKeyEvent: _key, child: Scaffold(body: LayoutBuilder(builder: (context, b) => _page(context, b.biggest))));

  Widget _page(BuildContext context, Size size) {
    final pad = MediaQuery.paddingOf(context), more = widget.people.length < People.most && widget.onAdd != null, n = widget.people.length + (more ? 1 : 0), phone = size.shortestSide < 600, low = size.height < 480;
    final k = min(size.width / 1440, size.height / 900), ideal = (phone ? 130.0 : 180 * k).clamp(phone ? 110.0 : 140.0, 300.0), gap = (ideal * .22).roundToDouble();
    final title = phone ? (low ? 28.0 : 32.0) : (56 * k).clamp(44.0, 88.0), side = phone ? 28.0 : 48.0;
    final text = phone ? 17.0 : (ideal * .13).clamp(18.0, 34.0), label = MediaQuery.textScalerOf(context).scale(text) * 1.35 + ideal * .1;
    final top = pad.top + (low ? 20 : size.height * .055), mark = low ? 0.0 : title * .62, head = MediaQuery.textScalerOf(context).scale(title) * 1.35, space = low ? 18.0 : title * 1.05;
    final button = phone ? 48.0 : (45 * k).clamp(48.0, 72.0);
    final room = size.height - top - mark - head - space - pad.bottom - (phone && !low ? button + 24 : 24) - (mark > 0 ? 28 : 0);
    final (columns, s) = fit(n, size.width - pad.horizontal - side * 2 - (low ? 48 : 0), room, ideal, gap, label);
    final all = [for (final p in widget.people) _person(p, s, text), if (more) _add(s, text)];
    return Stack(fit: StackFit.expand, children: [
      if (mark > 0) Positioned(top: top, left: 0, right: 0, child: Center(child: Logo(name: false, height: mark))),
      Positioned.fill(child: Center(child: SingleChildScrollView(
        padding: EdgeInsets.fromLTRB(side + pad.left, top + mark + 12, side + pad.right, pad.bottom + (phone && !low ? button + 24 : 24)),
        child: Column(mainAxisSize: MainAxisSize.min, children: [
          Semantics(header: true, child: FittedBox(fit: BoxFit.scaleDown, child: Text('Who’s watching?', maxLines: 1, style: type(title, 700, const Color(0xFFFFFFFF), null, -.5)))),
          SizedBox(height: space),
          SizedBox(width: columns * s + (columns - 1) * gap + .5, child: Wrap(spacing: gap, runSpacing: gap, children: all)),
        ])))),
      if (widget.onClose != null) Positioned(left: pad.left + (phone ? 12 : 28), top: pad.top + (phone ? 8 : 28), child: Semantics(container: true, child: Round('remove', 'Close', widget.onClose, size: button, color: const Color(0x00000000)))),
      if (widget.onEdit != null) Positioned(right: pad.right + (phone ? 12 : size.width * .03), bottom: pad.bottom + (phone ? 8 : size.height * .04), child: Semantics(container: true, child: Round('pencil', 'Change people', widget.onEdit, size: button, inner: button * .45, color: const Color(0x1AFFFFFF)))),
    ]);
  }

  Widget _person(Person p, double s, double text) {
    final on = at == p.id, key = GlobalObjectKey((this, p.id)), locked = widget.locked?.call(p) ?? false;
    return _Tile(
      key: ValueKey(p.id), node: _node(p.id), width: s, on: on, label: locked ? '${p.name}, asks for the PIN' : p.name, onLight: () => setState(() => at = p.id),
      onTap: () { setState(() => at = p.id); final b = key.currentContext?.findRenderObject() as RenderBox?; widget.onPick(p, b == null ? Rect.zero : MatrixUtils.transformRect(b.getTransformTo(null), Offset.zero & b.size)); },
      picture: Opacity(opacity: widget.gone == p.id ? 0 : 1, child: Face.of(p, key: key, size: s, on: on && widget.gone != p.id)),
      name: Row(mainAxisAlignment: MainAxisAlignment.center, children: [
        Flexible(child: Text(p.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(text, 600, on ? const Color(0xFFFFFFFF) : Hue.soft))),
        if (locked) Padding(padding: const EdgeInsets.only(left: 8), child: Ic('padlock', size: text * .9, color: on ? const Color(0xFFFFFFFF) : Hue.soft)),
      ]));
  }

  Widget _add(double s, double text) {
    final on = at == '+';
    return _Tile(
      key: const ValueKey('+'), node: _node('+'), width: s, on: on, label: 'Add somebody', onLight: () => setState(() => at = '+'), onTap: widget.onAdd!,
      picture: Container(width: s, height: s, alignment: Alignment.center, decoration: BoxDecoration(shape: BoxShape.circle, border: Border.all(color: on ? const Color(0xFFFFFFFF) : Hue.line, width: on ? max(3, s * .022) : 2)), child: Ic('plus', size: s * .3, color: on ? const Color(0xFFFFFFFF) : Hue.soft)),
      name: Text('Add', textAlign: TextAlign.center, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(text, 600, on ? const Color(0xFFFFFFFF) : Hue.soft)));
  }
}

/// A picture with its name. The pointer takes the highlight along, but only once it moves.
class _Tile extends StatefulWidget {
  const _Tile({super.key, required this.node, required this.width, required this.on, required this.label, required this.onLight, required this.onTap, required this.picture, required this.name});
  final FocusNode node;
  final double width;
  final bool on;
  final String label;
  final VoidCallback onLight, onTap;
  final Widget picture, name;
  @override
  State<_Tile> createState() => _TileState();
}

class _TileState extends State<_Tile> {
  bool down = false;
  @override
  Widget build(BuildContext context) => Semantics(
    button: true, label: widget.label, excludeSemantics: true, onTap: widget.onTap,
    child: FocusableActionDetector(
      focusNode: widget.node, mouseCursor: SystemMouseCursors.click,
      onFocusChange: (on) { if (on) widget.onLight(); },
      actions: {ActivateIntent: CallbackAction<ActivateIntent>(onInvoke: (_) { widget.onTap(); return null; })},
      child: MouseRegion(onHover: (_) { if (!widget.node.hasPrimaryFocus) widget.node.requestFocus(); }, child: GestureDetector(
        behavior: HitTestBehavior.opaque, onTap: widget.onTap, onTapDown: (_) => setState(() => down = true), onTapUp: (_) => setState(() => down = false), onTapCancel: () => setState(() => down = false),
        child: AnimatedScale(scale: down ? .96 : widget.on ? 1.06 : 1, duration: const Duration(milliseconds: 150), curve: Curves.easeOut, child: SizedBox(width: widget.width, child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          widget.picture, SizedBox(height: widget.width * .1), widget.name,
        ])))))));
}
