import 'dart:math';

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../look.dart';
import '../parts.dart' show Pulse;
import '../shelf.dart';
import '../light.dart' show picture;

/// How the text of a book becomes pages: letters, papers, and which lines stand on which page.

/// The letters of books, Literata, come when the first one is opened. Without them a book is read in the letters of the app.
Future<void> bookLetters() => _letters ??= () async {
  final f = FontLoader('Literata');
  for (final n in ['400', '700', '400i']) { f.addFont(rootBundle.load('assets/read/$n.ttf')); }
  await f.load();
}().catchError((Object _) { _letters = null; });
Future<void>? _letters;

/// What a page is made of.
class Paper {
  const Paper(this.name, this.ground, this.ink, this.strong, {this.light = false});
  final String name;
  final Color ground, ink, strong;
  final bool light;
  static const all = [Paper('Black', Color(0xFF000000), Color(0xFFD9D3C7), Color(0xFFFFFFFF)), Paper('Grey', Color(0xFF2B2730), Color(0xFFE9E4DA), Color(0xFFFFFFFF)), Paper('Paper', Color(0xFFF0E8D5), Color(0xFF2A2318), Color(0xFF14100A), light: true)];
  static const _night = Paper('Black', Color(0xFF000000), Color(0xFFA8A297), Color(0xFFCFC9BE));
}

/// How somebody likes to read. It goes with the person to all devices.
class ReadLook {
  const ReadLook({this.size = 20, this.paper = 0, this.evening = true, this.turned = false});
  factory ReadLook.of(Library lib) {
    final l = [for (final x in lib.choice('read', '').split(' ')) int.tryParse(x)];
    int at(int i, int other, int least, int most) => (i < l.length ? l[i] ?? other : other).clamp(least, most);
    return ReadLook(size: at(0, 20, sizes.first, sizes.last), paper: at(1, 0, 0, 2), evening: at(2, 1, 0, 1) == 1, turned: at(3, 0, 0, 1) == 1);
  }
  final int size, paper;

  /// From eight in the evening until six the page is black and the letters are dimmer.
  final bool evening;

  /// Pages of a PDF light on dark.
  final bool turned;
  static const sizes = [14, 16, 18, 20, 22, 25, 28, 32, 37, 43];
  void keep(Library lib) => lib.choose('read', '$size $paper ${evening ? 1 : 0} ${turned ? 1 : 0}');
  ReadLook but({int? size, int? paper, bool? evening, bool? turned}) => ReadLook(size: size ?? this.size, paper: paper ?? this.paper, evening: evening ?? this.evening, turned: turned ?? this.turned);
  Paper at(DateTime now) => evening && (now.hour >= 20 || now.hour < 6) ? Paper._night : Paper.all[paper];
}

/// The room of one page, and the letters on it.
class Sheet {
  const Sheet(this.width, this.height, this.size);
  final double width, height, size;
  @override
  bool operator ==(Object other) => other is Sheet && other.width == width && other.height == height && other.size == size;
  @override
  int get hashCode => Object.hash(width, height, size);

  double before(Piece p) => p.kind.startsWith('h') && p.kind != 'hr' ? size * 1.1 : 0;
  double after(Piece p) => p.kind == 'li' ? size * .3 : p.kind.startsWith('h') && p.kind != 'hr' ? size * .6 : size * .7;
  double inset(Piece p) => min(p.deep * size * 1.3, width * .4);
  double room(Piece p) => width - inset(p);

  /// How large a picture stands there: never larger than the page.
  Size shape(Piece p) {
    if (p.wide <= 0 || p.high <= 0) return Size(width, min(height, width * .66));
    final k = min(1.0, min(width / p.wide, height / p.high));
    return Size(p.wide * k, p.high * k);
  }

  static final _digits = RegExp(r'^\d+$');
  static bool isHead(Piece p) => p.kind.startsWith('h') && p.kind != 'hr';
  double _of(Piece p) => switch (p.kind) { 'h1' => size * 1.45, 'h2' => size * 1.3, 'h3' => size * 1.15, 'h4' || 'h5' || 'h6' => size, 'pre' => size * .85, _ => size };

  TextSpan span(Piece p, Paper paper, {GestureRecognizer? Function(Run r)? tap}) {
    final head = isHead(p), z = _of(p), base = head
      ? type(z, 700, paper.strong, z * 1.3)
      : TextStyle(fontFamily: p.kind == 'pre' ? 'monospace' : 'Literata', fontFamilyFallback: const ['Literata', 'Noto Serif', 'Georgia', 'serif'], fontSize: z, height: 1.55, color: paper.ink, fontWeight: FontWeight.w400, letterSpacing: 0, decoration: TextDecoration.none);
    return TextSpan(style: base, children: [
      if (p.mark.isNotEmpty) TextSpan(text: '${p.mark}\u2002'),
      for (final r in p.runs) TextSpan(text: r.look & Run.small != 0 ? r.text.toUpperCase() : r.text, recognizer: tap?.call(r), style: TextStyle(
        fontWeight: r.look & Run.bold != 0 ? FontWeight.w700 : null, fontStyle: r.look & Run.slanted != 0 ? FontStyle.italic : null, fontFamily: r.look & Run.typed != 0 ? 'monospace' : null,
        // The letters have small raised digits of their own; everything else only gets smaller.
        fontSize: r.look & (Run.up | Run.down) != 0 && !_digits.hasMatch(r.text) ? z * .68 : r.look & Run.small != 0 ? z * .8 : null,
        fontFeatures: !_digits.hasMatch(r.text) ? null : r.look & Run.up != 0 ? const [FontFeature.superscripts()] : r.look & Run.down != 0 ? const [FontFeature.subscripts()] : null,
        color: r.to != null ? (paper.light ? const Color(0xFF5B21B6) : const Color(0xFFC4B5FD)) : null)),
    ]);
  }
  TextAlign align(Piece p) => switch (p.side) { 'center' => TextAlign.center, 'right' => TextAlign.end, _ => TextAlign.start };
  TextPainter painter(Piece p) => TextPainter(text: span(p, Paper.all.first), textDirection: way(p.text), textAlign: align(p), textScaler: TextScaler.noScaling)..layout(maxWidth: room(p), minWidth: room(p));
}

/// Hebrew and Arabic go from right to left: the first letter that has a way says it.
TextDirection way(String s) {
  for (final r in s.runes.take(200)) {
    if (r >= 0x590 && r <= 0x8FF || r >= 0xFB1D && r <= 0xFDFF || r >= 0xFE70 && r <= 0xFEFC) return TextDirection.rtl;
    if (r >= 0x41 && r <= 0x5A || r >= 0x61 && r <= 0x7A || r >= 0xC0 && r <= 0x58F) return TextDirection.ltr;
  }
  return TextDirection.ltr;
}

/// Some lines of a piece on a page: which part of its height, and where they stand.
class Slice {
  const Slice(this.piece, this.from, this.high, this.top);
  final int piece;
  final double from, high, top;
}

/// One page: its lines, and the first letter on it as a place in the part.
class Leaf {
  const Leaf(this.slices, this.at);
  final List<Slice> slices;
  final int at;
}

/// Cuts a part into pages. It rests now and then, so that the app goes on moving; null when it is no longer wanted.
Future<List<Leaf>?> cut(List<Piece> l, Sheet s, bool Function() gone) async {
  final out = <Leaf>[], clock = Stopwatch()..start();
  var now = <Slice>[], y = 0.0, letters = 0, first = 0;
  void turn(int at) { if (now.isNotEmpty) out.add(Leaf(now, first)); now = []; y = 0; first = at; }
  void put(int i, double from, double high) { now.add(Slice(i, from, high, y)); y += high; }
  for (var i = 0; i < l.length; i++) {
    if (clock.elapsedMilliseconds > 10) { await Future<void>.delayed(Duration.zero); if (gone()) return null; clock.reset(); }
    final p = l[i], n = p.letters;
    if (now.isNotEmpty) y += s.before(p);
    if (p.kind == 'img' || p.kind == 'hr') {
      final h = p.kind == 'hr' ? s.size * 1.5 : s.shape(p).height;
      if (now.isNotEmpty && y + h > s.height) turn(letters);
      put(i, 0, h);
    } else if (n > 0) {
      final t = s.painter(p), lines = t.computeLineMetrics();
      // A heading does not stand alone at the foot of a page.
      if (now.isNotEmpty && Sheet.isHead(p) && y + t.height + s.size * 3.5 > s.height) turn(letters);
      var from = 0.0, high = 0.0;
      for (final (k, m) in lines.indexed) {
        if (y + high + m.height > s.height && (now.isNotEmpty || high > 0)) {
          if (high > 0) put(i, from, high);
          from += high; high = 0;
          final at = t.getPositionForOffset(Offset(way(p.text) == TextDirection.rtl ? s.room(p) : 0, from + m.height / 2)).offset - (p.mark.isEmpty ? 0 : p.mark.length + 1), text = p.text;
          turn(letters + text.substring(0, at.clamp(0, text.length)).runes.length);
        }
        high += m.height;
        if (k == lines.length - 1) put(i, from, high);
      }
      t.dispose();
      letters += n;
    }
    y += s.after(p);
  }
  if (now.isNotEmpty) out.add(Leaf(now, first));
  return out;
}

/// The page with this letter.
int leafAt(List<Leaf> l, int at) { var n = 0; for (var i = 0; i < l.length; i++) { if (l[i].at <= at) n = i; } return n; }

/// One page of text.
class LeafView extends StatefulWidget {
  const LeafView(this.pieces, this.leaf, this.sheet, this.paper, {super.key, required this.picture, required this.go});
  final List<Piece> pieces;
  final Leaf leaf;
  final Sheet sheet;
  final Paper paper;
  final String Function(String src, int width) picture;
  final void Function(int part, String at) go;
  @override
  State<LeafView> createState() => _LeafViewState();
}

class _LeafViewState extends State<LeafView> {
  final taps = <GestureRecognizer>[];
  @override
  void dispose() { for (final t in taps) { t.dispose(); } super.dispose(); }

  Widget _one(Slice c) {
    final p = widget.pieces[c.piece], s = widget.sheet;
    if (p.kind == 'hr') return Center(child: Container(width: s.width * .2, height: 1, color: widget.paper.ink.withValues(alpha: .4)));
    if (p.kind == 'img') {
      final z = s.shape(p), px = (z.width * MediaQuery.devicePixelRatioOf(context)).ceil();
      return Center(child: SizedBox.fromSize(size: z, child: Image(image: picture(widget.picture(p.src, px)), fit: BoxFit.contain, gaplessPlayback: true, errorBuilder: (_, _, _) => const SizedBox.shrink(), frameBuilder: (_, child, frame, now) => now || frame != null ? child : const Pulse(radius: 4))));
    }
    final text = RichText(textScaler: TextScaler.noScaling, textDirection: way(p.text), textAlign: s.align(p), text: s.span(p, widget.paper, tap: (r) {
      if (r.to case (final part, final at)) { final t = TapGestureRecognizer()..onTap = () => widget.go(part, at); taps.add(t); return t; }
      return null;
    }));
    return ClipRect(child: OverflowBox(alignment: Alignment.topLeft, minHeight: 0, maxHeight: double.infinity, child: Transform.translate(offset: Offset(0, -c.from), child: text)));
  }

  @override
  Widget build(BuildContext context) {
    for (final t in taps) { t.dispose(); }
    taps.clear();
    final s = widget.sheet;
    return SizedBox(width: s.width, height: s.height, child: Stack(children: [
      for (final c in widget.leaf.slices) Positioned(left: s.inset(widget.pieces[c.piece]), top: c.top, width: s.room(widget.pieces[c.piece]), height: c.high, child: _one(c)),
    ]));
  }
}
