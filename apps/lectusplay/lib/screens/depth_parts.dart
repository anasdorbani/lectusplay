import 'dart:math';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data.dart' hide Source;
import '../look.dart';
import '../outside.dart';
import '../parts.dart';
import 'marks.dart';
import 'person.dart';
import 'rows.dart';
import 'services.dart' show panel;

/// The parts that the pages of films, shows, seasons, episodes and people share.

const _white = Color(0xFFFFFFFF);

/// From which age: a small box.
class AgeBox extends StatelessWidget {
  const AgeBox(this.age, {super.key, this.size = 13, this.from = true});
  final String age;

  /// An age, and not another short mark such as "4K".
  final bool from;
  final double size;
  @override
  Widget build(BuildContext context) => Semantics(label: from ? 'From $age' : age, excludeSemantics: true, child: Container(
    padding: EdgeInsets.symmetric(horizontal: size * .5, vertical: size * .12), decoration: BoxDecoration(border: Border.all(color: const Color(0x80FFFFFF), width: 1.5), borderRadius: BorderRadius.circular(6)), child: Text(age, style: type(size, 700))));
}

/// "Next episode on Saturday"
class NextLine extends StatelessWidget {
  const NextLine(this.next, {super.key, required this.now, this.size = 17});
  final NextEpisode next;
  final DateTime now;
  final double size;
  static String words(NextEpisode n, DateTime now) => '${n.number == 1 ? 'Season ${n.season}' : 'Next episode'} ${soon(n.date, now)}';
  @override
  Widget build(BuildContext context) => Row(mainAxisSize: MainAxisSize.min, spacing: size * .5, children: [
    Ic('calendar', size: size * 1.15, color: Hue.lilac), Flexible(child: Text(words(next, now), maxLines: 1, overflow: TextOverflow.ellipsis, style: type(size, 600, Hue.lilac))),
  ]);
}

/// A story whose first sentence is clear and whose rest melts away until somebody wants it.
class Melting extends StatelessWidget {
  const Melting(this.story, {super.key, required this.style, this.clear = false, this.lines});
  final String story;
  final TextStyle style;
  final bool clear;

  /// So many at most.
  final int? lines;
  @override
  Widget build(BuildContext context) {
    final (first, rest) = opening(story);
    if (clear || rest.isEmpty) return Text(clear ? story : first, maxLines: lines, overflow: lines == null ? null : TextOverflow.ellipsis, style: style);
    return Semantics(label: first, excludeSemantics: true, child: LayoutBuilder(builder: (context, b) {
      final p = TextPainter(text: TextSpan(text: first, style: style), textDirection: TextDirection.ltr, textScaler: MediaQuery.textScalerOf(context))..layout(maxWidth: b.maxWidth);
      final n = p.computeLineMetrics().length, most = lines == null ? n + 1 : min(lines!, n + 1), one = p.preferredLineHeight, part = ((most - 1) * one) / (most * one);
      p.dispose();
      return ShaderMask(
        blendMode: BlendMode.dstIn,
        shaderCallback: (r) => LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter, colors: const [_white, _white, Color(0x00FFFFFF)], stops: [0, most > n ? part : 1 - .001, 1]).createShader(r),
        child: SizedBox(width: double.infinity, child: Text.rich(TextSpan(text: '$first ', children: [TextSpan(text: rest, style: TextStyle(color: style.color?.withValues(alpha: .5)))]), maxLines: most, overflow: TextOverflow.clip, style: style)));
    }));
  }
}

/// A quiet button of an icon and words, such as "Read all of it".
class Quiet extends StatelessWidget {
  const Quiet(this.icon, this.text, this.onTap, {super.key, this.node, this.lit, this.size = 16});
  final String icon, text;
  final VoidCallback onTap;
  final FocusNode? node;
  final ValueChanged<bool>? lit;
  final double size;
  @override
  Widget build(BuildContext context) => Press(label: text, radius: 10, space: 6, onTap: onTap, node: node, lit: lit, child: SizedBox(height: 44, child: Row(mainAxisSize: MainAxisSize.min, spacing: 10, children: [Ic(icon, size: size * 1.2, color: Hue.soft), Text(text, style: type(size, 600, Hue.soft))])));
}

// ---- people

/// Somebody in a round: their picture, or the first letters of their name.
class Face extends StatelessWidget {
  const Face(this.r, {super.key, required this.size});
  final Role r;
  final double size;
  static String letters(String name) {
    final l = name.split(RegExp(r'\s+')).where((w) => w.isNotEmpty).toList();
    return l.isEmpty ? '' : (l.first.characters.first + (l.length > 1 ? l.last.characters.first : '')).toUpperCase();
  }
  @override
  Widget build(BuildContext context) => ClipOval(child: SizedBox.square(dimension: size, child: Pic(r.picture, width: size, align: const Alignment(0, -.5),
    other: ColoredBox(color: const Color(0xFF241C33), child: Center(child: Text(letters(r.name), style: type(size * .31, 600, Hue.soft))))))) ;
}

const _made = {'director': 'Director', 'writer': 'Writer', 'creator': 'Made the show', 'composer': 'Music', 'producer': 'Producer'};

/// Who plays, then who made it: one person once, with what they did.
List<Role> cast(List<Role> all, {int most = 40}) {
  final plays = [for (final r in all) if (r.plays) r], had = {for (final r in plays) r.name}, made = <String, Role>{};
  for (final r in all) {
    if (r.plays || had.contains(r.name) || !_made.containsKey(r.job)) continue;
    final m = made[r.name], did = _made[r.job]!;
    made[r.name] = Role(r.name, id: r.id, job: m?.job ?? r.job, picture: r.picture, part: m == null ? did : m.part.contains(did) ? m.part : '${m.part}, ${did.toLowerCase()}');
  }
  // With very many, those who made it are not lost behind them.
  return [...plays.take(most - min(made.length, 6)), ...made.values.take(6)];
}

/// [parts] false: who they play would tell too much.
Strand people(BuildContext context, String title, List<Role> l, {required Item item, required bool phone, required double k, required double gap, bool parts = true, String? id}) {
  final round = phone ? 76.0 : (104 * k).roundToDouble(), wide = phone ? 92.0 : (155 * k).roundToDouble() - gap, scale = MediaQuery.textScalerOf(context), name = phone ? 13.0 : (16 * k).clamp(14, 20).toDouble(), part = phone ? 12.0 : (14 * k).clamp(13, 17).toDouble();
  // Only as high as the longest of these names and parts.
  int lines(String s, TextStyle style, int most) {
    if (s.isEmpty) return 0;
    final p = TextPainter(text: TextSpan(text: s, style: style), textDirection: TextDirection.ltr, textScaler: scale, maxLines: most)..layout(maxWidth: wide), n = p.computeLineMetrics().length;
    p.dispose();
    return n;
  }
  double low = 0;
  for (final r in l) {
    low = max(low, scale.scale(name * 1.35 * lines(r.name, type(name, 600), phone ? 2 : 1)) + scale.scale(part * 1.4 * lines(parts || !r.plays ? r.part : '', type(part, 500), 2)));
  }
  return Strand(title, id: id, count: l.length, width: wide, height: round + 10 + low + 4, shift: (wide - round) / 2,
    cell: (i, c) {
      final r = l[i], did = parts || !r.plays ? r.part : '';
      return SizedBox(width: wide, child: Column(children: [
        Press(label: [r.name, if (did.isNotEmpty) did].join(', '), radius: round / 2, lift: true, node: c.node, lit: c.lit, onTap: () => PersonScreen.open(context, r, item), child: Face(r, size: round)),
        const SizedBox(height: 10),
        ExcludeSemantics(child: Text(r.name, maxLines: phone ? 2 : 1, textAlign: TextAlign.center, overflow: TextOverflow.ellipsis, style: type(name, 600))),
        if (did.isNotEmpty) ExcludeSemantics(child: Text(did, maxLines: 2, textAlign: TextAlign.center, overflow: TextOverflow.ellipsis, style: type(part, 500, Hue.soft))),
      ]));
    });
}

// ---- what people wrote

Strand wrote(BuildContext context, List<Review> l, {required bool phone, required double k, required double room, required VoidCallback all, required double gap}) {
  final size = phone ? 16.0 : (17 * k).clamp(15, 22).toDouble(), line = (size * 1.48).roundToDouble(), scale = MediaQuery.textScalerOf(context);
  final wide = phone ? min(286.0, room) : max(300.0, (room - gap * 2) / 3 - 24 * k), lines = phone ? 5 : 3;
  return Strand('What people wrote', count: l.length, width: wide + (phone ? 20 : 24 * k), height: scale.scale(line * lines) + 10 + max(22, scale.scale(20)) + 4, open: all, cell: (i, c) {
    final r = l[i];
    return SizedBox(width: wide, child: Press(label: '${r.who}, ${r.from}${r.mark > 0 ? ', ${r.mark} of 10' : ''}. ${r.text}', radius: 12, space: 10, lift: true, node: c.node, lit: c.lit, onTap: () => oneReview(context, r), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(r.text.replaceAll(RegExp(r'\s+'), ' '), maxLines: lines, overflow: TextOverflow.ellipsis, style: type(size, 500, Hue.bright, line)),
      const SizedBox(height: 10),
      Row(mainAxisSize: MainAxisSize.min, spacing: 11, children: [
        Flexible(child: Text(r.who, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 600))), Source(r.from, height: 18), if (r.mark > 0) Text('${r.mark}/10', style: type(15, 700)),
      ]),
    ])));
  });
}

// ---- awards

class _Award extends StatelessWidget {
  const _Award(this.a, {this.size = 17});
  final Award a;
  final double size;
  String get note => [if (!a.won) 'Nominated', if (a.of.isNotEmpty) a.of, if (a.year > 0) '${a.year}'].join(', ');
  @override
  Widget build(BuildContext context) => Row(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, spacing: size * .76, children: [
    Ic('trophy', size: size * 1.4, color: a.won ? Hue.wait : Hue.dim),
    Flexible(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(a.name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(size, 600, a.won ? _white : Hue.soft)),
      if (note.isNotEmpty) Text(note, maxLines: 2, overflow: TextOverflow.ellipsis, style: type((size * .86).roundToDouble(), 500, a.won ? Hue.soft : Hue.dim)),
    ])),
  ]);
}

void allAwards(BuildContext context, List<Award> l) => panel<void>(context, 'Awards', (_) => Column(crossAxisAlignment: CrossAxisAlignment.start, children: [for (final a in l) Padding(padding: const EdgeInsets.symmetric(vertical: 9), child: MergeSemantics(child: _Award(a)))]));

/// The first ones side by side, under each other on a phone; a press opens all.
Strand awards(BuildContext context, List<Award> l, {required bool phone, required double k}) {
  final size = phone ? 17.0 : (17 * k).clamp(15, 22).toDouble(), some = l.take(4).toList();
  void all() => allAwards(context, l);
  return Strand.block('Awards', open: all, block: (c) => Container(alignment: Alignment.centerLeft, padding: const EdgeInsets.only(top: 6), child: Press(
    label: ['Awards', for (final a in some) '${a.name}${_Award(a).note.isEmpty ? '' : ', ${_Award(a).note}'}'].join('. '), radius: 12, space: 9, node: c(0).node, lit: c(0).lit, lift: true, onTap: all,
    child: phone ? Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: 14, children: [for (final a in some) _Award(a, size: size)])
      : Wrap(spacing: 44 * k, runSpacing: 16, children: [for (final a in some) ConstrainedBox(constraints: BoxConstraints(maxWidth: 300 * k), child: _Award(a, size: size))]))));
}

// ---- facts

/// A few words under each other: what it is, and what is known. Two in a line on a phone.
class FactGrid extends StatelessWidget {
  const FactGrid(this.facts, {super.key, required this.phone, this.k = 1});
  final List<(String, String)> facts;
  final bool phone;
  final double k;
  @override
  Widget build(BuildContext context) => LayoutBuilder(builder: (_, b) {
    final size = phone ? 16.0 : (17 * k).clamp(15, 22).toDouble();
    Widget one((String, String) f) => MergeSemantics(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(f.$1, style: type((size * .88).roundToDouble(), 500, Hue.dim)), Text(f.$2, maxLines: 3, overflow: TextOverflow.ellipsis, style: type(size, 600)),
    ]));
    return Wrap(spacing: phone ? 20 : 56 * k, runSpacing: phone ? 14 : 18, children: [for (final f in facts) phone ? SizedBox(width: (b.maxWidth - 20) / 2, child: one(f)) : ConstrainedBox(constraints: BoxConstraints(maxWidth: 380 * k), child: one(f))]);
  });
}

String _some(List<String> l, [int n = 2]) => l.length <= n + 1 ? together(l) : '${l.take(n).join(', ')} and ${l.length - n} more';

/// "About the movie", and quietly under it where all of this is from. A press opens the rest of what is known.
Strand? about(BuildContext context, Item item, TitleFacts f, {required DateTime now, DateTime? ended, required bool phone, required double k}) {
  final show = item.kind == Kind.show, over = const {'Ended', 'Canceled', 'Cancelled'}.contains(f.state), next = f.next;
  final l = <(String, String)>[
    if (show && next != null) ('It goes on', NextLine.words(next, now)) else if (show && over) ('It is over', ended == null ? 'No more episodes come' : 'The last episode was on ${day(ended)}') else if (show && f.state == 'Running') ('It goes on', 'No day is known yet'),
    if (show && f.companies.isNotEmpty) ('First shown on', f.companies.first),
    if (f.languages.isNotEmpty) ('Language', _some(f.languages)), if (f.countries.isNotEmpty) ('Made in', _some(f.countries)), if (f.places.isNotEmpty) ('Filmed at', _some(f.places)),
    if (f.cost.isNotEmpty) ('Cost', f.cost), if (f.earned.isNotEmpty) ('Earned', f.earned),
  ];
  final rest = <(String, String)>[
    if (f.original.isNotEmpty) ('Original name', f.original), if (f.after.isNotEmpty) ('Based on', together(f.after)), if (f.music.isNotEmpty) ('Music', together(f.music)), if (!show && f.companies.isNotEmpty) ('Made by', together(f.companies)),
  ];
  final from = f.from.isEmpty ? '' : 'From ${together(once(f.from))}';
  if (l.isEmpty && rest.isEmpty && from.isEmpty && f.links.isEmpty) return null;
  final title = l.isEmpty && rest.isEmpty ? '' : show ? 'About the show' : 'About the movie';
  final all = [...l.where((x) => !(x.$1 == 'Filmed at' && f.places.length > 3)), if (f.places.length > 3) ('Filmed at', together(f.places)), ...rest];
  void open() => panel<void>(context, title.isEmpty ? item.name : title, (c) => Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
    for (final (a, b) in all) Padding(padding: const EdgeInsets.only(bottom: 14), child: MergeSemantics(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Text(a, style: type(14, 500, Hue.dim)), Text(b, style: type(17, 600))]))),
    if (from.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 4), child: Text(from, style: type(14, 500, Hue.dim))),
    if (f.links.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 14), child: Wrap(spacing: 10, runSpacing: 10, children: [for (final (n, u) in f.links.take(8)) Pill(n, () => Outside.open(u))])),
  ]));
  final some = l.isEmpty ? rest.take(4).toList() : l;
  return Strand.block(title, id: 'about', block: (c) => Align(alignment: Alignment.centerLeft, child: Press(
    label: [if (title.isNotEmpty) title, for (final (a, b) in some) '$a: $b', if (from.isNotEmpty) from].join('. '), radius: 12, space: 10, lift: true, node: c(0).node, lit: c(0).lit, onTap: open,
    child: Column(crossAxisAlignment: CrossAxisAlignment.start, spacing: 18, children: [if (some.isNotEmpty) FactGrid(some, phone: phone, k: k), if (from.isNotEmpty) Text(from, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(14, 500, Hue.dim))]))));
}

// ---- how good the episodes are

/// One row of dots for each season: the better an episode, the larger and brighter its dot. The arrows walk through them; a press opens the episode, or its season where the dots are too small to press.
class Dots extends StatefulWidget {
  const Dots(this.seasons, {super.key, required this.from, required this.now, required this.phone, this.k = 1, required this.node, required this.lit, required this.onLit, required this.open, required this.season});
  final List<SeasonFacts> seasons;
  final String from;
  final DateTime now;
  final bool phone;
  final double k;
  final FocusNode node;
  final ValueChanged<bool> lit;

  /// The dot under the highlight or the pointer, or null.
  final ValueChanged<EpisodeFacts?> onLit;
  final ValueChanged<EpisodeFacts> open;
  final ValueChanged<int> season;
  @override
  State<Dots> createState() => _DotsState();
}

class _DotsState extends State<Dots> {
  int row = 0, at = 0;
  bool on = false;
  double slot = 58, start = 100, line = 50;
  @override
  void initState() { super.initState(); widget.node.addListener(_focus); }
  @override
  void didUpdateWidget(Dots old) {
    super.didUpdateWidget(old);
    if (old.node != widget.node) { old.node.removeListener(_focus); widget.node.addListener(_focus); }
    row = min(row, widget.seasons.length - 1); at = min(at, max(0, widget.seasons[row].episodes.length - 1));
  }
  @override
  void dispose() { widget.node.removeListener(_focus); super.dispose(); }

  bool get rowsOnly => slot < 40;
  EpisodeFacts? get _here => widget.seasons[row].episodes.elementAtOrNull(at);
  void _focus() {
    final f = widget.node.hasFocus && FocusManager.instance.highlightMode == FocusHighlightMode.traditional;
    if (f == on) return;
    setState(() => on = f);
    if (f) widget.lit(true);
    widget.onLit(f ? _here : null);
  }
  void _to(int r, int a) { setState(() { row = r; at = a.clamp(0, max(0, widget.seasons[r].episodes.length - 1)); }); widget.onLit(_here); }

  KeyEventResult _key(FocusNode _, KeyEvent k) {
    if (k is KeyUpEvent) return KeyEventResult.ignored;
    final key = k.logicalKey, l = widget.seasons;
    if (key == LogicalKeyboardKey.arrowRight) { if (at + 1 < l[row].episodes.length) _to(row, at + 1); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.arrowLeft && at > 0) { _to(row, at - 1); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.arrowDown && row + 1 < l.length) { _to(row + 1, at); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.arrowUp && row > 0) { _to(row - 1, at); return KeyEventResult.handled; }
    if (k is KeyDownEvent && (key == LogicalKeyboardKey.enter || key == LogicalKeyboardKey.space || key == LogicalKeyboardKey.select)) { final e = _here; e == null ? widget.season(l[row].number) : widget.open(e); return KeyEventResult.handled; }
    return KeyEventResult.ignored;
  }

  (int, int)? _under(Offset p) {
    final r = (p.dy / line).floor(), a = ((p.dx - start) / slot).floor();
    return r < 0 || r >= widget.seasons.length ? null : (r, a);
  }
  void _press(Offset p) {
    final u = _under(p);
    if (u == null) return;
    final e = u.$2 < 0 ? null : widget.seasons[u.$1].episodes.elementAtOrNull(u.$2);
    if (rowsOnly || e == null) { widget.season(widget.seasons[u.$1].number); } else { widget.open(e); }
  }
  void _hover(Offset? p) {
    final u = p == null ? null : _under(p), e = u == null || u.$2 < 0 ? null : widget.seasons[u.$1].episodes.elementAtOrNull(u.$2);
    if (e != null) { row = u!.$1; at = u.$2; }
    widget.onLit(e ?? (on ? _here : null));
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(builder: (context, b) {
    final many = widget.seasons.map((s) => s.episodes.length).fold(1, max), long = widget.phone && many > 13 || widget.seasons.length > 9, phone = widget.phone, k = phone ? 1.0 : widget.k, scale = MediaQuery.textScalerOf(context).scale(1);
    start = (long ? 30 : phone ? 42 : 102 * k) * max(1, scale * .9);
    slot = min(phone ? 29.0 * (many < 9 ? 1.2 : 1) : 58 * k, (b.maxWidth - start) / many);
    line = phone ? 44 : widget.seasons.length > 6 ? 38 * k : 50 * k;
    return Focus(focusNode: widget.node, onKeyEvent: _key, child: MouseRegion(
      cursor: SystemMouseCursors.click, onHover: (e) => _hover(e.localPosition), onExit: (_) => _hover(null),
      child: GestureDetector(behavior: HitTestBehavior.opaque, onTapUp: (t) => _press(t.localPosition), child: SizedBox(width: double.infinity, height: line * widget.seasons.length, child: CustomPaint(
        painter: _DotPainter(this, on ? (row, at) : null, Hue.lilac.withValues(), widget.seasons, slot, start, line),
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [for (final s in widget.seasons) SizedBox(height: line, child: Semantics(
          button: true, onTap: () => widget.season(s.number), label: _said(s), excludeSemantics: true,
          child: Align(alignment: Alignment.centerLeft, child: Text(long ? '${s.number}' : phone ? 'S${s.number}' : 'Season ${s.number}', maxLines: 1, style: type(phone || long ? 15 : (16 * k).clamp(14, 20).toDouble(), 600, Hue.soft)))))]))))));
  });

  /// For a screen reader: how good the season is as a whole, and its best episode.
  String _said(SeasonFacts s) {
    final l = [for (final e in s.episodes) if (markOf(e.marks, widget.from) case final m?) (e, m)];
    if (l.isEmpty) return 'Season ${s.number}, no marks yet';
    final b = l.reduce((a, b) => b.$2.ten > a.$2.ten ? b : a);
    return 'Season ${s.number}, ${l.length} episodes with marks, the best is ${b.$1.number}. ${b.$1.name} with ${b.$2.value} at ${widget.from}';
  }
}

class _DotPainter extends CustomPainter {
  const _DotPainter(this.s, this.here, this.light, this.seasons, this.slot, this.start, this.line);
  final _DotsState s;
  final (int, int)? here;
  final Color light;
  final List<SeasonFacts> seasons;
  final double slot, start, line;
  @override
  void paint(Canvas canvas, Size size) {
    final most = min(s.widget.phone ? 22.0 : 26 * s.widget.k, max(slot * .92, 9.0)), least = min(6.0, most * .4), edge = Paint()..style = PaintingStyle.stroke;
    final dark = Color.lerp(light, const Color(0xFF000000), .5)!;
    for (final (r, x) in seasons.indexed) {
      for (final (i, e) in x.episodes.indexed) {
        final at = Offset(start + slot * (i + .5), line * (r + .5)), m = markOf(e.marks, s.widget.from);
        double d;
        if (m != null) {
          final q = pow(((m.ten - 6) / 3.2).clamp(0, 1), 1.7).toDouble();
          d = least + (most - least) * q;
          canvas.drawCircle(at, d / 2, Paint()..color = Color.lerp(dark, Color.lerp(light, const Color(0xFFFFFFFF), .25), q)!);
        } else if (e.shown(s.widget.now)) {
          d = least;
          canvas.drawCircle(at, 2.5, Paint()..color = const Color(0xFF4A4356));
        } else {
          d = 7;
          canvas.drawCircle(at, min(3.5, slot * .3), edge..strokeWidth = 1.6..color = Hue.dim);
        }
        if (here == (r, i)) canvas.drawCircle(at, d / 2 + 4.5, edge..strokeWidth = 2.5..color = _white);
      }
    }
  }
  @override
  bool shouldRepaint(_DotPainter old) => true;
}

/// One episode beside the dots: the best so far, or the one under the highlight.
class Beheld extends StatelessWidget {
  const Beheld(this.e, {super.key, required this.from, required this.best, required this.phone, this.k = 1});
  final EpisodeFacts e;
  final String from;
  final bool best, phone;
  final double k;
  @override
  Widget build(BuildContext context) {
    final wide = phone ? 150.0 : 300 * k, m = markOf(e.marks, from), size = phone ? 17.0 : 20 * k;
    return Row(crossAxisAlignment: CrossAxisAlignment.center, children: [
      ClipRRect(borderRadius: BorderRadius.circular(12), child: SizedBox(width: wide, height: wide * 9 / 16, child: Pic(e.still, width: wide, trim: true, other: Container(color: Hue.field, alignment: Alignment.center, child: Text('${e.number}', style: type(wide * .2, 700, const Color(0x40FFFFFF))))))),
      SizedBox(width: 20 * k),
      Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisSize: MainAxisSize.min, children: [
        if (best) Text('The best so far', style: type(size * .76, 600, Hue.lilac)),
        Text('${e.number}. ${e.name.isEmpty ? 'Episode ${e.number}' : e.name}', maxLines: 2, overflow: TextOverflow.ellipsis, style: type(size, 700)),
        Text('Season ${e.season}', style: type(size * .76, 500, Hue.soft)),
        if (m != null) Padding(padding: const EdgeInsets.only(top: 6), child: MarkSign(m, height: phone ? 17 : 20 * k)),
      ])),
    ]);
  }
}

/// The best of these at one place; none while hardly anything is marked.
EpisodeFacts? bestOf(Iterable<EpisodeFacts> l, String from) {
  final all = [for (final e in l) if (markOf(e.marks, from) case final m?) (e, m.ten)];
  return all.length < 3 ? null : all.reduce((a, b) => b.$2 > a.$2 ? b : a).$1;
}
