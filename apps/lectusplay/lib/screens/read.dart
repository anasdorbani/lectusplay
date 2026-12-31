import 'dart:async';
import 'dart:math';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../shelf.dart';
import 'care_parts.dart' show careWhy;
import 'read_leaves.dart';
import 'read_look.dart';
import 'read_text.dart';
import 'read_turn.dart';
import 'sign_in.dart' show Turning;
import 'whole.dart';

/// A book to read: text that fits the window, or its pages as pictures. Where somebody is goes to Home with every page, for each person by themselves.
class ReadScreen extends StatefulWidget {
  const ReadScreen(this.book, this.home, {super.key});
  final Book book;
  final AtHome home;
  @override
  State<ReadScreen> createState() => _ReadScreenState();
}

class _ReadScreenState extends State<ReadScreen> {
  OpenBook? open;
  Object? wrong;
  late final keeper = PlaceKeeper(widget.home, widget.book.id);
  @override
  void initState() { super.initState(); stayLit(true); _load(); }
  @override
  void dispose() { stayLit(false); keeper.end(); super.dispose(); }
  Future<void> _load() async {
    setState(() => wrong = null);
    try { final o = await widget.home.open(widget.book.id); if (o.text) await bookLetters(); if (mounted) setState(() => open = o); } catch (e) { if (mounted) setState(() => wrong = e); }
  }

  @override
  Widget build(BuildContext context) {
    final o = open;
    if (o != null) return o.text ? TextBook(widget.book, o, widget.home, keeper) : LeafBook(widget.book, o, keeper);
    return Scaffold(backgroundColor: const Color(0xFF000000), body: SafeArea(child: Stack(children: [
      Center(child: Padding(padding: const EdgeInsets.all(32), child: wrong == null ? const Turning() : Column(mainAxisSize: MainAxisSize.min, spacing: 18, children: [Text(careWhy(wrong!), textAlign: TextAlign.center, style: type(17, 500, Hue.soft, 24)), MainButton('Try again', _load, icon: 'sync')]))),
      Padding(padding: const EdgeInsets.all(20), child: Round('left', 'Back', () => Go.back(context))),
    ])));
  }
}

/// Tells Home the place when somebody has rested on a page, and at the end. Without an answer the next page tries again.
class PlaceKeeper {
  PlaceKeeper(this.home, this.id) { _life = AppLifecycleListener(onInactive: _send); }
  final AtHome home;
  final String id;
  late final AppLifecycleListener _life;
  ReadAt? _new;
  Timer? _soon;
  void at(ReadAt p) { _new = p; _soon?.cancel(); _soon = Timer(const Duration(milliseconds: 1200), _send); }
  void _send() { _soon?.cancel(); final p = _new; _new = null; if (p != null) unawaited(home.keep(id, p).catchError((_) { _new ??= p; })); }
  void end() { _send(); _life.dispose(); }
}

class TextBook extends StatefulWidget {
  const TextBook(this.book, this.open, this.home, this.keeper, {super.key});
  final Book book;
  final OpenBook open;
  final AtHome home;
  final PlaceKeeper keeper;
  @override
  State<TextBook> createState() => _TextBookState();
}

class _TextBookState extends State<TextBook> {
  final pieces = <int, List<Piece>>{}, leaves = <int, List<Leaf>>{};
  final _loads = <int, Future<List<Piece>>>{};
  final turner = GlobalKey<TurnerState>();
  late ReadLook look = ReadLook.of(LibraryOf.read(context));
  Sheet? sheet;
  int cols = 1;

  /// The part here, the first letter of its page, and which pair of pages that is.
  late int part = min(widget.open.place?.part ?? 0, widget.open.parts.length - 1), letter = widget.open.place?.at ?? 0;
  int view = 0, _turn = 0;
  bool signs = false;
  Object? wrong;
  OpenBook get open => widget.open;

  Future<List<Piece>> _part(int n) => _loads[n] ??= widget.home.part(open.id, n).then((l) => pieces[n] = l, onError: (Object e) { _loads.remove(n); throw e; });

  /// Another window or other letters: all pages are cut anew, and the same words stay in sight.
  void _fit(Sheet s, int c) {
    if (s == sheet && c == cols) return;
    sheet = s; cols = c; leaves.clear(); _turn++;
    scheduleMicrotask(() => _bring(part, letter));
  }

  Future<void> _cut(int n) async {
    if (n < 0 || n >= open.parts.length || leaves.containsKey(n)) return;
    final mine = _turn, l = await _part(n), s = sheet!, got = await cut(l, s, () => !mounted || mine != _turn);
    if (got != null && mounted && mine == _turn) leaves[n] = got;
  }

  /// Opens the page with this letter, or with this anchor.
  Future<void> _bring(int n, int at, {String id = ''}) async {
    n = n.clamp(0, open.parts.length - 1);
    final mine = _turn;
    try {
      await _cut(n);
      if (!mounted || mine != _turn) return;
      if (id.isNotEmpty) at = _anchor(pieces[n]!, id) ?? 0;
      // A part without a word in it, such as a picture that is not there: the next one.
      if (leaves[n]?.isEmpty ?? false) { if (n + 1 < open.parts.length) return await _bring(n + 1, 0); return; }
      setState(() { wrong = null; part = n; letter = at; view = leafAt(leaves[n]!, at) ~/ cols; });
      _here(false);
    } catch (e) { if (mounted && mine == _turn) setState(() => wrong = e); }
  }
  static int? _anchor(List<Piece> l, String id) { var n = 0; for (final p in l) { if (p.ids.contains(id)) return n; n += p.letters; } return null; }

  int _views(int n) => ((leaves[n]?.length ?? 0) + cols - 1) ~/ cols;

  /// Where one page on or back is; null at the ends of the book, and while a part is on its way.
  (int, int)? _next(int by) {
    var n = part, v = view + by;
    if (by == 0) return leaves[n] == null ? null : (n, v);
    if (v >= 0 && v < _views(n)) return (n, v);
    for (n += by; n >= 0 && n < open.parts.length; n += by) {
      if (leaves[n] == null) return null;
      if (_views(n) > 0) return (n, by > 0 ? 0 : _views(n) - 1);
    }
    return null;
  }

  /// The place goes to Home, and the parts beside this one are made ready.
  void _here(bool turned) {
    if (turned) letter = leaves[part]![view * cols].at;
    widget.keeper.at(ReadAt(part, letter, share));
    unawaited(() async {
      for (final by in const [1, -1]) {
        for (var n = part + by; n >= 0 && n < open.parts.length; n += by) { await _cut(n); if (!mounted || (leaves[n]?.isNotEmpty ?? true)) break; }
        if (mounted) setState(() {});
      }
      // The rest is asked for again when somebody comes there.
      leaves.removeWhere((n, _) => (n - part).abs() > 3); pieces.removeWhere((n, _) => (n - part).abs() > 3); _loads.removeWhere((n, _) => (n - part).abs() > 3);
    }().catchError((_) {}));
  }
  void _turned(int by) { final to = _next(by); if (to == null) return; setState(() { part = to.$1; view = to.$2; }); _here(true); }

  int _before(int n) => open.parts.take(n).fold(0, (a, b) => a + b);
  bool get last => leaves[part] != null && view >= _views(part) - 1 && _next(1) == null && part >= _lastPart;
  int get _lastPart { for (var n = open.parts.length - 1; n > part; n--) { if (open.parts[n] > 0) return n; } return part; }
  int get share => last ? 1000 : open.letters == 0 ? 0 : min(994, (_before(part) + letter) * 1000 ~/ open.letters);

  /// Where a chapter begins, in letters of the whole book. In a part that is not here yet, its start.
  int _start(Chapter c) => _before(c.part) + (c.at.isEmpty || pieces[c.part] == null ? 0 : _anchor(pieces[c.part]!, c.at) ?? 0);
  int get chapter {
    final l = leaves[part], end = _before(part) + (l == null || view * cols + cols >= l.length ? open.parts[part] - 1 : l[view * cols + cols].at - 1);
    var n = -1;
    for (final (i, c) in open.chapters.indexed) { if (c.part <= part && _start(c) <= max(end, _before(part))) n = i; }
    return n;
  }
  String get _left {
    final here = _before(part) + letter, n = chapter, next = n < 0 ? null : open.chapters.skip(n + 1).map(_start).where((s) => s > here).firstOrNull, end = n < 0 ? open.letters : next ?? open.letters;
    final m = max(1, ((end - here) / 1100).round());
    return '${m >= 60 ? '${(m / 60).round()} h' : '$m min'} left ${n < 0 ? 'in this book' : 'in this chapter'}';
  }

  void _look(ReadLook l) { setState(() => look = l); l.keep(LibraryOf.read(context)); }
  Future<void> _chapters() async { final c = await chaptersOf(context, open.chapters, chapter); if (c != null) { _turn++; await _bring(c.part, 0, id: c.at); } }
  Future<void> _search() async { final f = await findIn(context, open, _part); if (f != null) { _turn++; await _bring(f.$1, f.$2); } }
  void _go(int n, String id) { _turn++; _bring(n, 0, id: id); }

  KeyEventResult _key(FocusNode n, KeyEvent k) {
    if (k is KeyUpEvent) return KeyEventResult.ignored;
    final back = open.back ? 1 : -1;
    switch (k.logicalKey) {
      case LogicalKeyboardKey.arrowRight: turner.currentState?.go(-back);
      case LogicalKeyboardKey.arrowLeft: turner.currentState?.go(back);
      case LogicalKeyboardKey.pageDown || LogicalKeyboardKey.arrowDown: turner.currentState?.go(1);
      case LogicalKeyboardKey.pageUp || LogicalKeyboardKey.arrowUp: turner.currentState?.go(-1);
      case LogicalKeyboardKey.space when n.hasPrimaryFocus: turner.currentState?.go(1);
      case LogicalKeyboardKey.home when k is KeyDownEvent: _turn++; _bring(0, 0);
      case LogicalKeyboardKey.equal || LogicalKeyboardKey.add when k is KeyDownEvent: _look(larger(look, 1));
      case LogicalKeyboardKey.minus when k is KeyDownEvent: _look(larger(look, -1));
      default: return KeyEventResult.ignored;
    }
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), room = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), paper = look.at(lib.now), phone = !Room.of(context).big, low = room.height < 500;
    // With a pointer the signs stay, and the text begins under them.
    final stays = !Room.touch && !low, top = pad.top + (stays ? 96 : phone ? 22 : 56), foot = max(pad.bottom, 10) + (low ? 34 : 54), size = look.size * MediaQuery.textScalerOf(context).scale(10) / 10;
    final two = room.width - pad.horizontal > max(size * 44, 860), edge = phone ? 28.0 : 48.0, gap = two ? size * 4 : 0.0;
    // Lines of about 65 letters are read best.
    final w = min(size * 28, (room.width - pad.horizontal - 2 * edge - gap) / (two ? 2 : 1)).floorToDouble(), h = (room.height - top - foot).floorToDouble(), all = two ? w * 2 + gap : w;
    _fit(Sheet(w, max(h, size * 3), size), two ? 2 : 1);

    Widget? page(int by) {
      final at = _next(by);
      if (at == null) return null;
      final (n, v) = at;
      final l = leaves[n]!, s = sheet!;
      return Stack(children: [for (var c = 0; c < cols; c++) if (v * cols + c < l.length) Positioned(top: top, left: (room.width - all) / 2 + (open.back ? cols - 1 - c : c) * (w + gap), child: LeafView(pieces[n]!, l[v * cols + c], s, paper, picture: open.picture, go: _go))]);
    }
    final here = leaves[part] != null, dim = paper.ink.withValues(alpha: .62), seen = signs || stays, icon = paper.light ? const Color(0x14000000) : Hue.glass;
    Widget sign(String i, String n, VoidCallback f) => Round(i, n, f, size: phone ? 44 : 46, color: signs && !stays ? Color.alphaBlend(icon, paper.ground) : icon, ink: paper.strong);
    return AnnotatedRegion<SystemUiOverlayStyle>(value: paper.light ? SystemUiOverlayStyle.dark : SystemUiOverlayStyle.light, child: Scaffold(backgroundColor: paper.ground, body: Focus(autofocus: true, onKeyEvent: _key, child: Listener(
      onPointerSignal: (e) => wheel(e, (by) => turner.currentState?.go(by)),
      child: Stack(fit: StackFit.expand, children: [
        if (here) Semantics(label: _said(), child: Turner(key: turner, ground: paper.ground, back: open.back, page: page, turned: _turned, middle: () => setState(() => signs = !signs)))
        else GestureDetector(onTap: () => setState(() => signs = !signs), behavior: HitTestBehavior.opaque, child: Center(child: wrong == null ? const Turning() : Column(mainAxisSize: MainAxisSize.min, spacing: 18, children: [Text(careWhy(wrong!), style: type(17, 500, paper.ink)), MainButton('Try again', () => _bring(part, letter), icon: 'sync')]))),
        if (here) Positioned(left: (room.width - all) / 2, width: all, bottom: max(pad.bottom, 10) + (low ? 2 : 8), child: IgnorePointer(child: Column(children: [
          Far(share / 1000, color: paper.light ? const Color(0xFF7C3AED) : Hue.lilac), SizedBox(height: low ? 4 : 9),
          Row(children: [Expanded(child: Text(last ? 'The end' : _left, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(13, 500, dim))), Text('${last ? 100 : share ~/ 10} %', style: type(13, 500, dim))]),
        ]))),
        Positioned(top: 0, left: 0, right: 0, child: IgnorePointer(ignoring: !seen, child: ExcludeFocus(excluding: !seen, child: AnimatedOpacity(opacity: seen ? 1 : 0, duration: const Duration(milliseconds: 160), child: Container(
          // Over the first lines of the page, where it has no room of its own.
          decoration: stays ? null : BoxDecoration(gradient: LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter, colors: [paper.ground, paper.ground, paper.ground.withValues(alpha: 0)], stops: const [0, .72, 1])),
          padding: EdgeInsets.fromLTRB((phone ? 20 : 40) + pad.left, pad.top + (phone ? 10 : 30), (phone ? 20 : 40) + pad.right, 20), child: Row(spacing: phone ? 10 : 12, children: [
            sign('left', 'Back', () => Go.back(context)), const Spacer(),
            if (open.chapters.isNotEmpty) sign('list', 'Chapters', _chapters), sign('search', 'Search in the book', _search), sign('type', 'Letters and paper', () => lookOf(context, look, _look)),
          ])))))),
      ])))));
  }

  /// The words of the page, for who hears them.
  String _said() {
    final l = leaves[part]!, from = view * cols, to = min(l.length, from + cols), a = l[from].at, b = to < l.length ? l[to].at : open.parts[part];
    final all = pieces[part]!.map((p) => p.text).join().runes;
    return String.fromCharCodes(all.skip(a).take(b - a));
  }
}
