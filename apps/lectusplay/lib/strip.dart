import 'dart:async';
import 'dart:math';

import 'package:flutter/gestures.dart' show kBackMouseButton;
import 'package:flutter/services.dart';
import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:material_ui/material_ui.dart';

import 'data.dart';
import 'go.dart';
import 'loading.dart';
import 'intro.dart' show NestLogo;
import 'look.dart';
import 'parts.dart';
import 'screens/down_page.dart' show showDowns;
import 'screens/services.dart' as parts;
import 'shell.dart';
import 'start.dart' show Who;
import 'yours.dart';

/// The slim menu at the left. The pointer or the keyboard over it opens it with names, over the page. Fingers cover what they touch, so there a long press says the name.
class Strip extends StatefulWidget {
  const Strip(this.here, {super.key, this.scope, this.leave, this.back = false});

  /// The icon of the place we are in: 'home', 'film', 'gear' ...
  final String here;
  final FocusScopeNode? scope;

  /// Gives the keyboard back to the page.
  final VoidCallback? leave;

  /// The page was opened from another one, so an arrow back stands in place of the logo.
  final bool back;
  static const width = 76.0, open = 218.0;
  static const places = [('search', 'Search'), ('home', 'Home'), ('tv', 'Live TV'), ('film', 'Movies'), ('shows', 'Shows'), ('heart', 'My list'), ('clock', 'History'), if (!kIsWeb) ('phone', 'Remote')]; // a page cannot reach a TV
  static List<(String, String)> of(Library lib, [List<String> kinds = const []]) => [for (final p in places) ...[if (p.$1 == 'clock' && lib.downs.there) ('download', 'Downloads'), p, if (p.$1 == 'heart') for (final k in kinds) (Yours.icons[k]!, Yours.names[k]!)]];

  /// How high a row is with [more] places in it.
  static double _step(BuildContext context, int more) {
    final h = MediaQuery.sizeOf(context).height;
    return min(46, (h - MediaQuery.paddingOf(context).vertical - 26 - 22 - (h < 620 ? 35 : 49) - 14) / ((LibraryOf.of(context).downs.there ? 12 : 11) + more));
  }

  /// Music, photos, books and podcasts with a place of their own here, when there is room. Elsewhere they are words over the page behind the heart.
  static List<String> kinds(BuildContext context) => Room.of(context).aside(MediaQuery.sizeOf(context)) && Room.of(context) != Room.phone && _step(context, yours.kinds.length) >= 38 ? yours.kinds : const [];
  @override
  State<Strip> createState() => _StripState();
}

class _StripState extends State<Strip> {
  bool over = false, keys = false;
  Timer? wait;
  final nodes = <String, FocusNode>{};
  FocusNode _node(String i) => nodes[i] ??= FocusNode();

  /// Behind the heart are several places.
  String get here { final k = widget.here == 'heart' ? LibraryOf.of(context).choice('yours', 'list') : ''; return Strip.kinds(context).contains(k) ? Yours.icons[k]! : widget.here; }
  late final own = FocusScopeNode();
  FocusScopeNode get scope => widget.scope ?? own;

  @override
  void dispose() { wait?.cancel(); for (final n in nodes.values) { n.dispose(); } own.dispose(); super.dispose(); }

  // Only a pointer that stays opens it, not one that crosses it.
  void _over(bool v) { wait?.cancel(); wait = Timer(Duration(milliseconds: v ? 90 : 160), () { if (mounted) setState(() => over = v); }); }

  void focusHere() => _node(here).requestFocus();

  void _go(String icon) {
    setState(() => over = keys = false);
    wait?.cancel();
    if (icon == here && !widget.back) { widget.leave?.call(); return; }
    final kinds = Strip.kinds(context), kind = kinds.where((k) => Yours.icons[k] == icon).firstOrNull;
    if (kind != null || icon == 'heart' && kinds.isNotEmpty) { LibraryOf.read(context).choose('yours', kind ?? 'list'); icon = 'heart'; }
    switch (icon) {
      case 'search': Go.search(context, section: switch (widget.here) { 'tv' => 'live', 'film' => 'movies', 'shows' => 'shows', _ => '' });
      case 'clock': Go.history(context);
      case 'download': showDowns(context);
      case 'phone': Go.remote(context);
      case 'gear': Go.settings(context);
      default: Shell.to(context, tabs.indexWhere((t) => t.$1 == icon));
    }
  }

  KeyEventResult _key(FocusNode _, KeyEvent k) {
    if (k is KeyUpEvent) return KeyEventResult.ignored;
    final all = [if (widget.back) 'left', for (final p in Strip.of(LibraryOf.read(context), Strip.kinds(context))) p.$1, 'who', 'load', 'gear'], at = all.indexWhere((i) => nodes[i]?.hasFocus ?? false), key = k.logicalKey;
    if (key == LogicalKeyboardKey.arrowDown || key == LogicalKeyboardKey.arrowUp) { _node(all[(at + (key == LogicalKeyboardKey.arrowDown ? 1 : -1)).clamp(0, all.length - 1)]).requestFocus(); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.arrowLeft) return KeyEventResult.handled;
    if (key == LogicalKeyboardKey.arrowRight || key == LogicalKeyboardKey.escape) { widget.leave?.call(); return KeyEventResult.handled; }
    return KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) {
    final open = (over || keys) && !Room.touch, pad = MediaQuery.paddingOf(context), low = MediaQuery.sizeOf(context).height < 620;
    // The whole menu has to fit on a low window.
    final kinds = Strip.kinds(context), step = Strip._step(context, kinds.length), here = this.here;
    Widget row(String icon, String name, {Widget? mark, VoidCallback? tap}) {
      if (icon == 'heart' && kinds.isEmpty) name = yours.name;
      final on = icon == here, c = on ? const Color(0xFFFFFFFF) : LibraryOf.of(context).downs.alone ? inks(LibraryOf.of(context).downs, icon) : const Color(0xFF9A93A8);
      final r = Press(node: _node(icon), label: name, chosen: on, radius: 14, onTap: tap ?? () => _go(icon), child: _Warm(
        always: on && open, child: SizedBox(height: step, child: Row(children: [
          SizedBox(width: 46, child: Center(child: mark ?? Ic(icon, size: 22, color: c))),
          if (open) Expanded(child: Padding(padding: const EdgeInsets.only(left: 4), child: Text(name, maxLines: 1, softWrap: false, overflow: TextOverflow.clip, style: type(15, 600, open && !on ? Hue.soft : c)))),
        ]))));
      return Stack(clipBehavior: Clip.none, children: [
        Named(name, beside: true, off: !Room.touch, child: r),
        if (on) Positioned(left: -15, top: step / 2 - 10, child: Container(width: 3, height: 20, decoration: BoxDecoration(color: Hue.lilac, borderRadius: BorderRadius.circular(2)))),
      ]);
    }

    return Align(alignment: Alignment.centerLeft, child: FocusScope(
      node: scope, onKeyEvent: _key, onFocusChange: (v) { if (mounted && keys != v) setState(() => keys = v); },
      child: MouseRegion(
        onEnter: (_) => _over(true), onExit: (_) => _over(false),
        child: AnimatedContainer(
          duration: const Duration(milliseconds: 180), curve: Curves.easeOutCubic, width: (open ? Strip.open + 60 : Strip.width) + pad.left, height: double.infinity, clipBehavior: Clip.hardEdge,
          decoration: BoxDecoration(gradient: LinearGradient(colors: open ? const [Color(0xFF000000), Color(0xFF000000), Color(0x00000000)] : const [Color(0x00000000), Color(0x00000000), Color(0x00000000)], stops: const [0, .7, 1])),
          padding: EdgeInsets.fromLTRB(15 + pad.left, 26 + pad.top, open ? 75 : 15, 22 + MediaQuery.viewPaddingOf(context).bottom),
          child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            SizedBox(height: 27, child: OverflowBox(alignment: Alignment.centerLeft, maxHeight: 46, maxWidth: 220, child: widget.back
              ? Focus(focusNode: _node('left'), skipTraversal: true, canRequestFocus: false, child: Round('left', 'Back', () => Go.back(context), size: 46, inner: 22, color: const Color(0x00000000)))
              : Padding(padding: const EdgeInsets.only(left: 4), child: Opacity(opacity: open ? 1 : .62, child: NestLogo(height: 27, name: open))))),
            SizedBox(height: low ? 8 : 22),
            for (final (i, (icon, name)) in Strip.of(LibraryOf.of(context), kinds).indexed) ...[if (i == 6 + kinds.length) const SizedBox(height: 14), row(icon, name)],
            const Spacer(),
            SizedBox(height: step, child: OverflowBox(alignment: Alignment.centerLeft, minWidth: 0, maxWidth: 46, maxHeight: 46, child: Who(node: _node('who'), size: 28, beside: true))), // HOOK start.dart: also for one person, it is the way to add another
            ListenableBuilder(listenable: Loading.one, builder: (_, _) => row('load', LoadMark.words, mark: const LoadMark(), tap: () => LoadMark.show(context))),
            row('gear', 'Settings'),
          ])))));
  }
}

/// A breath of light under the pointer.
class _Warm extends StatefulWidget {
  const _Warm({required this.child, this.always = false});
  final Widget child;
  final bool always;
  @override
  State<_Warm> createState() => _WarmState();
}

class _WarmState extends State<_Warm> {
  bool on = false;
  @override
  Widget build(BuildContext context) => MouseRegion(onEnter: (_) => setState(() => on = true), onExit: (_) => setState(() => on = false), child: DecoratedBox(
    decoration: BoxDecoration(color: on || widget.always ? const Color(0x1AFFFFFF) : null, borderRadius: BorderRadius.circular(14)), child: widget.child));
}

/// What the lists are doing: a ring with a percentage while they come, a tick when they are there, a yellow sign when something is wrong. A press shows the steps.
class LoadMark extends StatelessWidget {
  const LoadMark({super.key, this.size = 30});
  final double size;
  static String get words => Loading.one.busy ? 'Loading' : Loading.one.wrong != null ? 'Problem' : 'Up to date';

  static void show(BuildContext context) => parts.panel<void>(context, 'Your lists', (_) => const _Steps());

  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: Loading.one, builder: (_, _) {
    final l = Loading.one;
    if (l.wrong != null) return Ic('alert', size: size * .75, color: Hue.wait);
    if (!l.busy) return Ic('check', size: size * .75, color: l.fresh ? Hue.good : const Color(0xFF9A93A8));
    final part = l.runs.values.where((r) => !r.over).map((r) => r.part).reduce(min);
    return SizedBox.square(dimension: size, child: CustomPaint(painter: _Ring(part), child: Center(child: Text('${(part * 100).floor()}', textScaler: TextScaler.noScaling, style: type(size * .36, 700, const Color(0xFFFFFFFF), size * .4)))));
  });
}

class _Ring extends CustomPainter {
  const _Ring(this.part);
  final double part;
  @override
  void paint(Canvas canvas, Size s) {
    final p = Paint()..style = PaintingStyle.stroke..strokeWidth = 2.5..strokeCap = StrokeCap.round..color = const Color(0x3DFFFFFF), r = (Offset.zero & s).deflate(1.5);
    canvas.drawArc(r, 0, 2 * pi, false, p);
    canvas.drawArc(r, -pi / 2, 2 * pi * max(.03, part), false, p..color = Hue.lilac);
  }

  @override
  bool shouldRepaint(_Ring old) => old.part != part;
}

class _Steps extends StatelessWidget {
  const _Steps();
  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context);
    return ListenableBuilder(listenable: Loading.one, builder: (_, _) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      for (final s in lib.services.where((s) => s.on)) ...[
        Row(children: [
          Expanded(child: Text(s.name, style: type(18, 600))),
          if (Loading.one.runs[s.id] case final r? when !r.over) Text('${(r.part * 100).floor()} %', style: type(15, 600, Hue.soft))
          else ...[Text(s.updated == null ? '' : parts.ago(lib.now.difference(s.updated!)), style: type(14, 500, Hue.dim)), const SizedBox(width: 8), Round('reload', 'Update ${s.name}', () => parts.Updates.one.start(lib, s.id), size: 44, inner: 20, color: const Color(0x00000000), named: false)],
        ]),
        if (Loading.one.runs[s.id] case final r?) for (final g in r.stages) Padding(padding: const EdgeInsets.symmetric(vertical: 7), child: Row(children: [
          Ic(g.icon, size: 20, color: g.running || g.done ? const Color(0xFFFFFFFF) : Hue.dim), const SizedBox(width: 14),
          Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text(g.name, style: type(16, 600, g.running || g.done || g.failed ? const Color(0xFFFFFFFF) : Hue.dim)),
            if (g.failed && g.why.isNotEmpty) Text(g.why, style: type(14, 500, Hue.wait)),
            if (g.running && !g.done && g.part != null) Padding(padding: const EdgeInsets.only(top: 6), child: Far(g.part!)),
          ])),
          const SizedBox(width: 12),
          if (g.count > 0) Text(parts.thousands(g.count), style: type(14, 500, Hue.soft)),
          SizedBox(width: 30, child: g.failed ? const Align(alignment: Alignment.centerRight, child: Ic('alert', size: 18, color: Hue.wait)) : g.done ? const Align(alignment: Alignment.centerRight, child: Ic('check', size: 18, color: Hue.good)) : null),
        ])),
        const SizedBox(height: 14),
      ],
    ]));
  }
}

/// A page beside the menu: main pages, and those opened from them (a title, search, history, settings). Left at the edge of the page goes into the menu, right comes back to where one was.
class Beside extends StatefulWidget {
  const Beside({super.key, required this.here, required this.child, this.pushed = true, this.scope, this.bar});
  final String here;
  final Widget child;

  /// Opened from another page.
  final bool pushed;

  /// The scope of the part of [child] that has the keyboard, when it changes.
  final FocusScopeNode? scope;

  /// In place of the menu, and what of it is seen.
  final Widget Function(Widget strip)? bar;
  @override
  State<Beside> createState() => _BesideState();
}

class _BesideState extends State<Beside> {
  final mine = FocusScopeNode(), menu = FocusScopeNode();
  FocusScopeNode get page => widget.scope ?? mine;
  @override
  void dispose() { mine.dispose(); menu.dispose(); super.dispose(); }

  KeyEventResult _key(FocusNode _, KeyEvent k) {
    if (k is KeyUpEvent) return KeyEventResult.ignored;
    final key = k.logicalKey, way = switch (key) { LogicalKeyboardKey.arrowLeft => TraversalDirection.left, LogicalKeyboardKey.arrowRight => TraversalDirection.right, LogicalKeyboardKey.arrowUp => TraversalDirection.up, LogicalKeyboardKey.arrowDown => TraversalDirection.down, _ => null };
    if (way == null) return KeyEventResult.ignored;
    Pointer.rests = true;
    final f = FocusManager.instance.primaryFocus, field = f?.context?.findAncestorStateOfType<EditableTextState>();
    if (field != null) {
      if (way == TraversalDirection.right || way == TraversalDirection.left && field.textEditingValue.selection.baseOffset > 0) return KeyEventResult.ignored;
    }
    // Nothing is highlighted yet: any arrow brings the highlight.
    if (f is FocusScopeNode) { f.nextFocus(); return KeyEventResult.handled; }
    if (f != null && f.focusInDirection(way)) return KeyEventResult.handled;
    if (way == TraversalDirection.left && k is KeyDownEvent && _strip) { menu.requestFocus(); _here(); }
    return KeyEventResult.handled;
  }

  bool get _strip => Room.of(context).aside(MediaQuery.sizeOf(context)) && Room.of(context) != Room.phone;
  void _here() { WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted && menu.hasFocus) _strips.currentState?.focusHere(); }); }
  final _strips = GlobalKey<_StripState>();

  @override
  Widget build(BuildContext context) {
    final strip = Strip(widget.here, key: _strips, scope: menu, leave: page.requestFocus, back: widget.pushed), child = Focus(canRequestFocus: false, skipTraversal: true, onKeyEvent: _key, child: widget.scope != null ? widget.child : FocusScope(node: mine, autofocus: true, child: widget.child));
    return Listener(
      // The button at the side of a mouse.
      onPointerDown: (e) { if (e.buttons & kBackMouseButton != 0 && widget.pushed) Go.back(context); },
      child: Stack(fit: StackFit.expand, children: [child, if (_strip) widget.bar?.call(strip) ?? strip]));
  }
}
