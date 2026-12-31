import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../look.dart';
import '../parts.dart';
import '../shelf.dart';
import 'care_parts.dart' show careWhy;
import 'read_text.dart';
import 'services.dart' show Line, Toggle, panel;
import 'sign_in.dart' show Entry, Turning;

/// What stands over a book: how it looks, its chapters, and words to look for.

ReadLook larger(ReadLook l, int by) {
  const s = ReadLook.sizes;
  final at = s.indexWhere((x) => x >= l.size);
  return l.but(size: s[(at + by).clamp(0, s.length - 1)]);
}

/// The wheel of a mouse turns one page for each step.
DateTime _last = DateTime(0);
void wheel(PointerSignalEvent e, void Function(int by) go) {
  if (e is! PointerScrollEvent) return;
  final d = e.scrollDelta.dy.abs() > e.scrollDelta.dx.abs() ? e.scrollDelta.dy : e.scrollDelta.dx, now = DateTime.now();
  if (d.abs() < 4 || now.difference(_last).inMilliseconds < 260) return;
  _last = now;
  go(d > 0 ? 1 : -1);
}

/// The page behind changes at once.
Future<void> lookOf(BuildContext context, ReadLook look, ValueChanged<ReadLook> set) => panel<void>(context, 'Letters and paper', (c) {
  var now = look;
  return StatefulBuilder(builder: (c, put) {
    void to(ReadLook l) { put(() => now = l); set(l); }
    Widget size(int by, double z, String name) {
      final can = larger(now, by).size != now.size;
      return Expanded(child: Press(label: name, onTap: can ? () => to(larger(now, by)) : null, radius: 18, child: Opacity(opacity: can ? 1 : .4, child: Container(height: 56, alignment: Alignment.center, decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(18)), child: Text('A', textScaler: TextScaler.noScaling, style: type(z, 700))))));
    }
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: 16, children: [
      Row(spacing: 12, children: [size(-1, 17, 'Smaller letters'), size(1, 26, 'Larger letters')]),
      Row(spacing: 12, children: [for (final (i, p) in Paper.all.indexed) Expanded(child: Press(label: '${p.name} page', chosen: i == now.paper, onTap: () => to(now.but(paper: i)), radius: 18, child: Container(
        padding: const EdgeInsets.all(4), decoration: BoxDecoration(borderRadius: BorderRadius.circular(22), border: Border.all(color: i == now.paper ? const Color(0xFFFFFFFF) : const Color(0x00000000), width: 2.5)),
        child: Container(height: 52, alignment: Alignment.center, decoration: BoxDecoration(color: p.ground, borderRadius: BorderRadius.circular(16), border: Border.all(color: const Color(0x26FFFFFF))), child: Text('Aa', textScaler: TextScaler.noScaling, style: TextStyle(fontFamily: 'Literata', fontSize: 21, color: p.ink))))))]),
      Line('moon', 'Darker in the evening', chosen: now.evening, onTap: () => to(now.but(evening: !now.evening)), end: Toggle(now.evening)),
    ]);
  });
});

Future<Chapter?> chaptersOf(BuildContext context, List<Chapter> l, int here) => panel<Chapter>(context, 'Chapters', (c) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
  for (final (i, x) in l.indexed) Padding(padding: EdgeInsets.only(left: (x.deep.clamp(0, 3) * 18).toDouble()), child: _Seen(i == here, Line(null, x.name, chosen: i == here, onTap: () => Navigator.pop(c, x), end: i == here ? const Ic('check', size: 22, color: Hue.lilac) : null))),
]));

/// The chapter somebody is in comes into sight by itself.
class _Seen extends StatefulWidget {
  const _Seen(this.on, this.child);
  final bool on;
  final Widget child;
  @override
  State<_Seen> createState() => _SeenState();
}
class _SeenState extends State<_Seen> {
  @override
  void initState() { super.initState(); if (widget.on) WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) Scrollable.ensureVisible(context, alignment: .4); }); }
  @override
  Widget build(BuildContext context) => widget.child;
}

/// Looks for words in the whole book, part after part. Gives the part and the letter in it.
Future<(int, int)?> findIn(BuildContext context, OpenBook open, Future<List<Piece>> Function(int n) part) => panel<(int, int)>(context, 'Search in the book', (_) => _Find(open, part));

class _Find extends StatefulWidget {
  const _Find(this.open, this.part);
  final OpenBook open;
  final Future<List<Piece>> Function(int n) part;
  @override
  State<_Find> createState() => _FindState();
}

class _FindState extends State<_Find> {
  final words = TextEditingController(), field = FocusNode();
  final hits = <(int, int, String, String, String)>[];
  int _turn = 0;
  bool busy = false;
  Object? wrong;
  Timer? _soon;
  static const _most = 60;
  @override
  void initState() { super.initState(); WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) field.requestFocus(); }); }
  @override
  void dispose() { _turn++; _soon?.cancel(); words.dispose(); field.dispose(); super.dispose(); }

  Future<void> _look() async {
    final mine = ++_turn, w = words.text.trim().toLowerCase();
    setState(() { hits.clear(); wrong = null; busy = w.length > 1; });
    if (w.length < 2) return;
    try {
      for (var n = 0; n < widget.open.parts.length && hits.length < _most; n++) {
        if (widget.open.parts[n] == 0) continue;
        final l = await widget.part(n);
        if (!mounted || mine != _turn) return;
        var at = 0;
        for (final p in l) {
          final t = p.text, low = t.toLowerCase();
          // Where small letters are as many as large ones, which is nearly always, the places are the same.
          if (low.length == t.length) {
            for (var i = low.indexOf(w); i >= 0 && hits.length < _most; i = low.indexOf(w, i + w.length)) {
              final a = _word(t, i - 34), b = _word(t, i + w.length + 40);
              hits.add((n, at + t.substring(0, i).runes.length, t.substring(a, i).trimLeft(), t.substring(i, i + w.length), t.substring(i + w.length, b)));
            }
          }
          at += p.letters;
        }
        if (hits.isNotEmpty) setState(() {});
      }
    } catch (e) { wrong = e; }
    if (mounted && mine == _turn) setState(() => busy = false);
  }
  /// The space nearest to a place, so that no word is cut.
  static int _word(String t, int i) { if (i <= 0) return 0; if (i >= t.length) return t.length; final n = t.indexOf(' ', i); return n < 0 ? t.length : n; }
  String _chapter(int part) => widget.open.chapters.lastWhere((c) => c.part <= part, orElse: () => const Chapter('', 0, '', 0)).name;

  @override
  Widget build(BuildContext context) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    Entry('Words in the book', words, focus: field, named: false, last: true, onChanged: (_) { _soon?.cancel(); _soon = Timer(const Duration(milliseconds: 350), _look); }), const SizedBox(height: 14),
    for (final (part, at, a, w, b) in hits) Press(label: '$a$w$b', onTap: () => Navigator.pop(context, (part, at)), radius: 10, space: 6, child: Padding(padding: const EdgeInsets.symmetric(vertical: 10), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text.rich(TextSpan(children: [TextSpan(text: a), TextSpan(text: w, style: const TextStyle(color: Hue.lilac, fontWeight: FontWeight.w700)), TextSpan(text: b)]), maxLines: 3, overflow: TextOverflow.ellipsis, style: type(16, 500, Hue.bright, 22)),
      if (_chapter(part).isNotEmpty) Text(_chapter(part), maxLines: 1, overflow: TextOverflow.ellipsis, style: type(14, 500, Hue.dim))]))),
    if (wrong != null) Text(careWhy(wrong!), style: type(16, 500, Hue.bad))
    else if (busy) const Padding(padding: EdgeInsets.all(14), child: Center(child: Turning()))
    else if (hits.isEmpty && words.text.trim().length > 1) Text('That is not in this book.', style: type(16, 500, Hue.soft)),
  ]);
}
