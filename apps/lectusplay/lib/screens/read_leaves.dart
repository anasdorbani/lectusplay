import 'dart:async';
import 'dart:math';

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../light.dart' show picture;
import '../look.dart';
import '../parts.dart';
import '../shelf.dart';
import 'photo.dart' show Zoom;
import 'read.dart' show PlaceKeeper;
import 'read_look.dart' show wheel;
import 'read_text.dart' show ReadLook;
import 'read_turn.dart';
import 'services.dart' show typed;
import 'sign_in.dart' show Turning;

/// A PDF or a comic, page by page: Home gives each page as a picture. On a wide window two stand beside each other, the first one alone.
class LeafBook extends StatefulWidget {
  const LeafBook(this.book, this.open, this.keeper, {super.key});
  final Book book;
  final OpenBook open;
  final PlaceKeeper keeper;
  @override
  State<LeafBook> createState() => _LeafBookState();
}

class _LeafBookState extends State<LeafBook> {
  late int at = (widget.open.place?.part ?? 0).clamp(0, max(0, widget.open.pages - 1));
  late ReadLook look = ReadLook.of(LibraryOf.read(context));
  final turner = GlobalKey<TurnerState>();
  bool two = false, signs = true, near = false;
  int fingers = 0;
  Timer? _rest;
  OpenBook get open => widget.open;

  @override
  void initState() { super.initState(); if (Room.touch) _rest = Timer(const Duration(seconds: 3), () { if (mounted) setState(() => signs = false); }); }
  @override
  void didChangeDependencies() { super.didChangeDependencies(); WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) _ready(); }); }
  @override
  void dispose() { _rest?.cancel(); super.dispose(); }

  /// The first page of a pair.
  int _first(int n) => !two || n == 0 ? n : n - (n - 1) % 2;
  int? _next(int by) { final f = _first(at), to = by == 0 ? f : by > 0 ? f + (two && f > 0 ? 2 : 1) : f - (two && f > 1 ? 2 : 1); return to < 0 || to >= open.pages ? null : to; }
  int _last(int first) => two && first > 0 && first + 1 < open.pages ? first + 1 : first;
  int get share => _last(_first(at)) >= open.pages - 1 ? 1000 : min(994, at * 1000 ~/ max(1, open.pages));

  int _px() { final s = MediaQuery.sizeOf(context), w = (two ? s.width / 2 : s.width) * MediaQuery.devicePixelRatioOf(context) * 1.3; return const [800, 1200, 1600, 2000, 2600].firstWhere((x) => x >= w, orElse: () => 2600); }
  void _ready() { for (final by in const [1, -1]) { if (_next(by) case final n?) { for (var i = n; i <= _last(n); i++) { unawaited(precacheImage(picture(open.page(i, _px())), context, onError: (_, _) {})); } } } }
  void _to(int n) { setState(() { at = n; near = false; }); widget.keeper.at(ReadAt(at, 0, share)); _ready(); }

  Future<void> _ask() => typed(context, 'Go to page', [('Page', '${at + 1}', false)], (l) async {
    final n = int.tryParse(l.first.trim());
    if (n == null || n < 1 || n > open.pages) return 'The book has ${open.pages} pages.';
    _to(n - 1); return null;
  }, button: 'Go', keyboard: TextInputType.number);

  KeyEventResult _key(FocusNode n, KeyEvent k) {
    if (k is KeyUpEvent) return KeyEventResult.ignored;
    final back = open.back ? 1 : -1;
    switch (k.logicalKey) {
      case LogicalKeyboardKey.arrowRight: turner.currentState?.go(-back);
      case LogicalKeyboardKey.arrowLeft: turner.currentState?.go(back);
      case LogicalKeyboardKey.pageDown || LogicalKeyboardKey.arrowDown: turner.currentState?.go(1);
      case LogicalKeyboardKey.pageUp || LogicalKeyboardKey.arrowUp: turner.currentState?.go(-1);
      case LogicalKeyboardKey.space when n.hasPrimaryFocus: turner.currentState?.go(1);
      case LogicalKeyboardKey.home when k is KeyDownEvent: _to(0);
      case LogicalKeyboardKey.end when k is KeyDownEvent: _to(open.pages - 1);
      default: return KeyEventResult.ignored;
    }
    return KeyEventResult.handled;
  }

  static const _dark = ColorFilter.matrix([-.9, 0, 0, 0, 230, 0, -.9, 0, 0, 230, 0, 0, -.9, 0, 230, 0, 0, 0, 1, 0]);
  Widget _leaf(int n) {
    final img = Image(key: ValueKey('$n ${_px()}'), image: picture(open.page(n, _px())), fit: BoxFit.contain, alignment: !two || n == 0 ? Alignment.center : (n.isOdd != open.back) ? Alignment.centerRight : Alignment.centerLeft, gaplessPlayback: true, filterQuality: FilterQuality.medium, semanticLabel: 'Page ${n + 1}',
      errorBuilder: (_, _, _) => Center(child: Text('This page cannot be shown.', style: type(16, 500, Hue.soft))), frameBuilder: (_, child, frame, now) => now || frame != null ? child : const Center(child: Turning()));
    return open.kind == 'pdf' && look.turned ? ColorFiltered(colorFilter: _dark, child: img) : img;
  }
  Widget? _page(int by) {
    final n = _next(by);
    if (n == null) return null;
    final b = _last(n), l = [for (var i = n; i <= b; i++) Expanded(child: _leaf(i))];
    return l.length == 1 ? _leaf(n) : Row(children: open.back ? l.reversed.toList() : l);
  }

  @override
  Widget build(BuildContext context) {
    LibraryOf.of(context);
    final size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), phone = !Room.of(context).big, side = phone ? 20.0 : 40.0;
    two = size.width > size.height * 1.25 && size.width > 800;
    final first = _first(at), end = _last(first), shade = Color.alphaBlend(Hue.glass, const Color(0xCC000000));
    void down(int by) => setState(() => fingers = max(0, fingers + by));
    Widget sign(String i, String n, VoidCallback f, {bool on = false}) => Round(i, n, f, size: phone ? 44 : 46, color: on ? Hue.purple : shade);
    return Scaffold(backgroundColor: const Color(0xFF000000), body: Focus(autofocus: true, onKeyEvent: _key, child: Listener(
      onPointerSignal: (e) { if (!near && !HardwareKeyboard.instance.isControlPressed) wheel(e, (by) => turner.currentState?.go(by)); },
      onPointerDown: (e) { if (e.kind == PointerDeviceKind.touch) down(1); }, onPointerUp: (e) { if (e.kind == PointerDeviceKind.touch) down(-1); }, onPointerCancel: (e) { if (e.kind == PointerDeviceKind.touch) down(-1); },
      child: Stack(fit: StackFit.expand, children: [
        Zoom(key: ValueKey(first), wheel: false, press: null, near: (v) { if (v != near) setState(() => near = v); }, child: Turner(key: turner, back: open.back, still: near || fingers > 1, page: _page, turned: (by) { final n = _next(by); if (n != null) _to(n); }, middle: () { _rest?.cancel(); setState(() => signs = !signs); })),
        IgnorePointer(ignoring: !signs, child: ExcludeFocus(excluding: !signs, child: AnimatedOpacity(opacity: signs ? 1 : 0, duration: const Duration(milliseconds: 160), child: Stack(fit: StackFit.expand, children: [
          Positioned(top: pad.top + (phone ? 10 : 30), left: side + pad.left, right: side + pad.right, child: Row(spacing: 10, children: [sign('left', 'Back', () => Go.back(context)), const Spacer(),
            if (open.kind == 'pdf') sign('moon', look.turned ? 'Light page' : 'Dark page', () { setState(() => look = look.but(turned: !look.turned)); look.keep(LibraryOf.read(context)); }, on: look.turned)])),
          Positioned(left: 0, right: 0, bottom: max(pad.bottom, 10) + 12, child: Center(child: Press(label: 'Page ${first + 1} of ${open.pages}. Go to another page', onTap: _ask, radius: 20, child: Container(padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 9), decoration: BoxDecoration(color: shade, borderRadius: BorderRadius.circular(20)),
            child: Text('${end > first ? '${first + 1} and ${end + 1}' : '${first + 1}'} of ${open.pages}', style: type(15, 600)))))),
        ])))),
      ]))));
  }
}
