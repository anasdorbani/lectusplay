import 'dart:async';
import 'dart:math';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data.dart' hide Source;
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../strip.dart';
import 'depth_head.dart';
import 'depth_parts.dart';
import 'marks.dart' show Source;
import 'options.dart';
import 'rows.dart';
import 'services.dart' show panel;

/// Somebody: who they are, what of theirs is here, and everything they worked on.
class PersonScreen extends StatefulWidget {
  const PersonScreen(this.role, this.item, {super.key});
  final Role role;

  /// Where they were found; it also says which one of a name is meant.
  final Item item;
  static Future<void> open(BuildContext context, Role r, Item item) => Go.person(context, r, item);
  @override
  State<PersonScreen> createState() => _PersonScreenState();
}

const _kinds = [('Acting', ['Actor', 'Voice']), ('Directing', ['Director']), ('Writing', ['Writer', 'Creator']), ('Music', ['Composer']), ('Producing', ['Producer'])];

class _PersonScreenState extends State<PersonScreen> {
  late Somebody who = Somebody(widget.role.name, picture: widget.role.picture, jobs: [widget.role.job], here: [(widget.item, widget.role.plays ? widget.role.part : '')]);
  String kind = '';
  int most = 40; // of a long list
  final strands = GlobalKey<StrandsState>(), prize = FocusNode();
  StreamSubscription<Somebody>? heard;
  @override
  void initState() { super.initState(); heard = LibraryOf.read(context).somebody(widget.role, widget.item).listen((s) { if (mounted) setState(() => who = s); }, onError: (_) {}); }
  @override
  void dispose() { heard?.cancel(); prize.dispose(); super.dispose(); }

  KeyEventResult _key(FocusNode _, KeyEvent k) {
    if (k is KeyUpEvent || k.logicalKey != LogicalKeyboardKey.arrowDown || (strands.currentState?.hasFocus ?? true)) return KeyEventResult.ignored;
    return strands.currentState!.focus() ? KeyEventResult.handled : KeyEventResult.ignored;
  }

  void _open(Work w) => w.item != null ? Go.title(context, w.item!) : say(context, '${w.name} is not in your home.');

  Strand _posters(String title, List<(Item?, String, String)> l, Frame p, {required void Function(int) open}) {
    final w = p.phone ? 118.0 : (180 * p.k).roundToDouble(), scale = MediaQuery.textScalerOf(context), a = p.phone ? 14.0 : (16 * p.k).clamp(14, 20).toDouble(), b = p.phone ? 13.0 : (15 * p.k).clamp(13, 18).toDouble();
    return Strand(title, count: l.length, width: w, height: w * 1.5 + 10 + scale.scale(a * 1.4) + scale.scale(b * 1.45) + 4, hold: (i) { if (l[i].$1 case final x?) options(context, x); }, cell: (i, c) {
      final (item, name, note) = l[i];
      return SizedBox(width: w, child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Poster(item ?? Item(id: name, kind: Kind.movie, name: name, poster: ''), width: w, node: c.node, lit: c.lit, onTap: () => open(i), hold: item == null ? null : () => options(context, item), said: [if (note.isNotEmpty) note, if (item == null) 'not in your home'].join(', ')),
        const SizedBox(height: 10), ExcludeSemantics(child: Text(name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(a, 600, item == null ? Hue.soft : const Color(0xFFFFFFFF)))),
        ExcludeSemantics(child: Text(note, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(b, 500, item == null ? Hue.dim : Hue.soft))),
      ]));
    });
  }

  @override
  Widget build(BuildContext context) {
    LibraryOf.of(context);
    final p = Frame(context), known = who.works.take(12).toList(), here = {for (final (i, _) in who.here) i.id}, words = p.words;
    final groups = [for (final (name, jobs) in _kinds) if (who.works.where((w) => w.jobs.any(jobs.contains)).toList() case final l when l.isNotEmpty) (name, l..sort((a, b) => a.year == b.year ? 0 : a.year == 0 ? 1 : b.year == 0 ? -1 : b.year - a.year))];
    final at = max(0, groups.indexWhere((g) => g.$1 == kind)), list = groups.isEmpty ? const <Work>[] : groups[at].$2, from = oneSource([for (final w in who.works) w.marks]);
    final rows = [
      if (who.here.isNotEmpty) _posters('In your home', [for (final (i, part) in who.here) (i, i.name, part.isNotEmpty ? part : '${i.year ?? ''}')], p, open: (i) => Go.title(context, who.here[i].$1)),
      if (known.any((w) => w.item == null || !here.contains(w.item!.id))) _posters('Best known for', [for (final w in known) (w.item, w.name, w.year > 0 ? '${w.year}' : '')], p, open: (i) => _open(known[i])),
      if (groups.isNotEmpty) Strand('', id: 'kinds', tabs: true, count: 0, width: 0, height: 0, between: 4, cell: (_, _) => const SizedBox(), chips: [for (final g in groups) g.$1], chip: at, onChip: (i) => setState(() { kind = groups[i].$1; most = 40; }),
        tail: null),
      if (from.isNotEmpty && list.any((w) => markOf(w.marks, from) != null)) Strand.block('', id: 'source', count: 0, between: 10, block: (_) => ConstrainedBox(constraints: const BoxConstraints(), child: Align(alignment: Alignment.centerLeft, child: SizedBox(width: _wide(p), child: Align(alignment: Alignment.centerRight, child: ExcludeSemantics(child: Source(from, height: 18))))))),
      for (final (i, w) in list.take(most).indexed) Strand.block('', id: 'w$i', between: p.phone ? 8 : 14 * p.k, block: (c) => Align(alignment: Alignment.centerLeft, child: _line(w, from, p, c(0)))),
      if (list.length > most) Strand.block('', id: 'more', block: (c) => Align(alignment: Alignment.centerLeft, child: Quiet('down', '${list.length - most} more', () => setState(() => most = 1000), node: c(0).node, lit: c(0).lit))),
      if (who.from.isNotEmpty || who.credit.isNotEmpty) Strand.block('', id: 'from', block: (c) => Align(alignment: Alignment.centerLeft, child: Press(
        label: 'From ${together(once(who.from))}, about the picture', radius: 10, space: 8, node: c(0).node, lit: c(0).lit, lift: true, onTap: _where, child: Text(who.from.isEmpty ? 'About the picture' : 'From ${together(once(who.from))}', style: type(14, 500, Hue.dim))))),
    ];
    final won = who.awards.where((a) => a.won).toList(), best = won.firstOrNull ?? who.awards.firstOrNull, others = (won.isEmpty ? who.awards.length : won.length) - 1;
    final head = DeepHead(picture: who.picture, name: who.name, high: .44, buttons: const [], lines: [
      if (who.line.isNotEmpty) Text(who.line, style: type(words, 600)),
      if (who.about.isNotEmpty) _About(who.about, style: type(words, 500, Hue.bright, (words * 1.5).roundToDouble()), lines: p.tall ? 5 : p.flat ? 3 : 4, name: who.name),
      if (best != null) Align(alignment: Alignment.centerLeft, heightFactor: 1, child: Press(label: 'Awards, ${best.name}${others > 0 ? ', and $others more' : ''}', radius: 10, space: 8, node: prize, onTap: () => allAwards(context, who.awards), child: ConstrainedBox(constraints: const BoxConstraints(minHeight: 44), child: Row(mainAxisSize: MainAxisSize.min, children: [
        Ic('trophy', size: words * 1.3, color: best.won ? Hue.wait : Hue.dim), const SizedBox(width: 12),
        Flexible(child: Text('${best.name}${best.year > 0 ? ' ${best.year}' : ''}${others > 0 ? ', and $others more' : ''}', maxLines: 2, overflow: TextOverflow.ellipsis, style: type(words * .94, 600))), const SizedBox(width: 10), Ic('right', size: words, color: Hue.soft),
      ])))),
    ]);
    final page = Strands(rows, key: strands, left: p.left, right: p.right, gap: p.gap, between: p.between, head: p.head, bottom: p.pad.bottom + 28, up: () { if (prize.context == null) return false; prize.requestFocus(); return true; }, above: head);
    return Scaffold(backgroundColor: const Color(0xFF000000), body: Beside(here: widget.item.kind == Kind.show ? 'shows' : 'film', child: Focus(canRequestFocus: false, skipTraversal: true, onKeyEvent: _key, child: Lit(who.picture.isEmpty ? widget.item.poster : who.picture, name: who.name, strength: who.picture.isEmpty ? .6 : .3, child: page))));
  }

  double _wide(Frame p) => min(p.inner, 1080 * p.k);

  /// White with a play sign is here, grey is not.
  Widget _line(Work w, String from, Frame p, Cell c) {
    final here = w.item != null, size = p.phone ? 16.0 : (18 * p.k).clamp(16, 23).toDouble(), m = markOf(w.marks, from), ink = here ? const Color(0xFFFFFFFF) : Hue.soft;
    return SizedBox(width: _wide(p), child: Press(label: [w.name, if (w.year > 0) '${w.year}', if (w.part.isNotEmpty) w.part, if (m != null) '$from ${m.value}', if (!here) 'not in your home'].join(', '), radius: 12, space: 10, above: 0, lift: true, node: c.node, lit: c.lit, onTap: () => _open(w), child: ConstrainedBox(constraints: const BoxConstraints(minHeight: 46), child: Row(children: [
      SizedBox(width: size * 3.5, child: Text(w.year > 0 ? '${w.year}' : '', maxLines: 1, style: type(size * .92, 500, Hue.dim))),
      Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(w.name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(size, 600, ink)), if (w.part.isNotEmpty) Text(w.part, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(size * .86, 500, here ? Hue.soft : Hue.dim)),
      ])),
      if (here) const Padding(padding: EdgeInsets.symmetric(horizontal: 12), child: Ic('play', size: 15)),
      if (from.isNotEmpty) SizedBox(width: size * 2.6, child: m == null ? null : Text(m.value, textAlign: TextAlign.right, maxLines: 1, style: type(size, 700, ink))),
    ]))));
  }

  void _where() => panel<void>(context, who.name, (_) => Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
    if (who.credit.isNotEmpty) ...[Text('Picture', style: type(14, 500, Hue.dim)), Text(who.credit, style: type(16, 500)), const SizedBox(height: 14)],
    if (who.from.isNotEmpty) ...[Text('Facts', style: type(14, 500, Hue.dim)), Text(together(once(who.from)), style: type(16, 500))],
  ]));
}

/// The first lines of a life; a press shows all of it when there is more.
class _About extends StatelessWidget {
  const _About(this.text, {required this.style, required this.lines, required this.name});
  final String text, name;
  final TextStyle style;
  final int lines;
  @override
  Widget build(BuildContext context) => LayoutBuilder(builder: (context, b) {
    final t = TextPainter(text: TextSpan(text: text, style: style), textDirection: TextDirection.ltr, textScaler: MediaQuery.textScalerOf(context), maxLines: lines)..layout(maxWidth: b.maxWidth), long = t.didExceedMaxLines;
    t.dispose();
    final words = Text(text, maxLines: lines, overflow: TextOverflow.ellipsis, style: style);
    return long ? Press(label: '$text, read all of it', radius: 10, space: 8, onTap: () => panel<void>(context, name, (_) => Text(text, style: type(17, 500, Hue.bright, 26))), child: words) : words;
  });
}
