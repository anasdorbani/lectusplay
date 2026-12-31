import 'dart:math';

import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../outside.dart';
import '../parts.dart';
import '../strip.dart';
import 'services.dart' show panel;

/// The logo of a place that gives marks, or its name when it has none. Fresh and rotten are two pictures.
class Source extends StatelessWidget {
  const Source(this.from, {super.key, this.value = '', this.height = 20});
  final String from, value;
  final double height;
  @override
  Widget build(BuildContext context) {
    final n = switch (from) {
      'Rotten Tomatoes' => (int.tryParse(value.replaceAll(RegExp(r'\D'), '')) ?? 100) < 60 ? 'rotten' : 'fresh',
      'IMDb' || 'Metacritic' || 'TMDB' || 'Trakt' || 'TVmaze' => from.toLowerCase(), _ => '',
    };
    if (n.isEmpty) return Text(from, maxLines: 1, style: type((height * .72).roundToDouble(), 600, Hue.soft));
    return Image.asset('assets/logos/$n.png', height: height, semanticLabel: from, filterQuality: FilterQuality.medium);
  }
}

/// Marks in one line, each as the logo of its place and what it says. What does not fit is behind the arrow, never on a second line.
class OneLine extends StatelessWidget {
  const OneLine(this.marks, {super.key, this.height = 20, this.more = false});
  final List<Mark> marks;
  final double height;
  final bool more;
  @override
  Widget build(BuildContext context) => _OneLine(gap: height * .9, more: more, children: [
    for (final m in marks) MarkSign(m, height: height),
    Ic('right', size: height * .9, color: Hue.soft),
  ]);
}

class MarkSign extends StatelessWidget {
  const MarkSign(this.mark, {super.key, this.height = 20});
  final Mark mark;
  final double height;
  @override
  Widget build(BuildContext context) => Row(mainAxisSize: MainAxisSize.min, spacing: height * .4, children: [
    Source(mark.from, value: mark.value, height: height), Text(mark.value, maxLines: 1, style: type((height * .82).roundToDouble(), 700)),
  ]);
}

class _OneLine extends MultiChildRenderObjectWidget {
  const _OneLine({required this.gap, required this.more, required super.children});
  final double gap;
  final bool more;
  @override
  RenderObject createRenderObject(BuildContext context) => _RenderOneLine(gap, more);
  @override
  void updateRenderObject(BuildContext context, _RenderOneLine r) => r..gap = gap..more = more..markNeedsLayout();
}

class _Place extends ContainerBoxParentData<RenderBox> { bool shown = false; }

/// The last child is the arrow.
class _RenderOneLine extends RenderBox with ContainerRenderObjectMixin<RenderBox, _Place>, RenderBoxContainerDefaultsMixin<RenderBox, _Place> {
  _RenderOneLine(this.gap, this.more);
  double gap;
  bool more;
  @override
  void setupParentData(RenderBox child) { if (child.parentData is! _Place) child.parentData = _Place(); }
  @override
  Size computeDryLayout(BoxConstraints constraints) {
    final l = [for (final c in getChildrenAsList()) c.getDryLayout(const BoxConstraints())];
    return constraints.constrain(_fit([for (final s in l) s.width], constraints.maxWidth).$2 == 0 ? Size.zero : Size(_fit([for (final s in l) s.width], constraints.maxWidth).$2, l.map((s) => s.height).reduce(max)));
  }

  /// How many marks fit, and how wide that is.
  (int, double) _fit(List<double> w, double room) {
    final n = w.length - 1, arrow = w.last;
    for (var k = n; k >= 0; k--) {
      final x = w.take(k).fold(0.0, (a, b) => a + b) + gap * max(0, k - 1) + (more || k < n ? arrow + (k > 0 ? gap : 0) : 0);
      if (x <= room + .01 || k == 0) return (k, min(x, room));
    }
    return (0, 0);
  }

  @override
  void performLayout() {
    final l = getChildrenAsList();
    for (final c in l) { c.layout(const BoxConstraints(), parentUsesSize: true); }
    final (k, wide) = _fit([for (final c in l) c.size.width], constraints.maxWidth);
    final n = l.length - 1, high = l.map((c) => c.size.height).reduce(max);
    var x = 0.0;
    for (final (i, c) in l.indexed) {
      final p = c.parentData! as _Place;
      p.shown = i < k || i == n && (more || k < n);
      if (!p.shown) continue;
      p.offset = Offset(x, (high - c.size.height) / 2);
      x += c.size.width + gap;
    }
    size = constraints.constrain(Size(wide, high));
  }

  @override
  void paint(PaintingContext context, Offset offset) { for (final c in getChildrenAsList()) { final p = c.parentData! as _Place; if (p.shown) context.paintChild(c, offset + p.offset); } }
  @override
  void visitChildrenForSemantics(RenderObjectVisitor visitor) { for (final c in getChildrenAsList()) { if ((c.parentData! as _Place).shown) visitor(c); } }
}

/// The marks of a title in one line, for its page: what is known is there at once, the rest comes a moment later. A press opens what critics and viewers said.
/// It is nothing while there are none; [below] is the space it then takes under itself.
class Marks extends StatefulWidget {
  const Marks(this.item, {super.key, this.height = 20, this.below = 0, this.most = 8});
  final Item item;
  final double height, below;
  final int most;
  @override
  State<Marks> createState() => _MarksState();
}

class _MarksState extends State<Marks> {
  Told told = const Told();
  @override
  void initState() { super.initState(); _look(); }
  @override
  void didUpdateWidget(Marks old) { super.didUpdateWidget(old); if (old.item.id != widget.item.id) { told = const Told(); _look(); } }
  void _look() { final id = widget.item.id; LibraryOf.read(context).reviews(widget.item).then((t) { if (mounted && id == widget.item.id) setState(() => told = t); }, onError: (_) {}); }

  @override
  Widget build(BuildContext context) {
    final l = LibraryOf.of(context).marks(widget.item).take(widget.most).toList(), any = told.reviews.isNotEmpty || told.critics.isNotEmpty || l.length > 1, h = widget.height;
    final row = OneLine(l, height: h, more: any);
    return AnimatedSize(duration: const Duration(milliseconds: 200), curve: Curves.easeOut, alignment: Alignment.topLeft, child: l.isEmpty && !any ? const SizedBox.shrink() : Padding(
      padding: EdgeInsets.only(bottom: widget.below),
      child: Align(alignment: Alignment.centerLeft, heightFactor: 1, child: Press(
        label: [for (final m in l) '${m.from} ${m.value}', if (any) 'Reviews'].join(', '), radius: 10, space: 6, onTap: any ? () => reviews(context, widget.item, Told(marks: l, reviews: told.reviews, critics: told.critics, from: told.from)) : null,
        child: ConstrainedBox(constraints: const BoxConstraints(minHeight: 44), child: Align(alignment: Alignment.centerLeft, widthFactor: 1, heightFactor: 1, child: row))))));
  }
}

void reviews(BuildContext context, Item item, Told told) => _open(context, ReviewsScreen(item, told));
void _open(BuildContext context, Widget page) => Navigator.of(context, rootNavigator: true).push(PageRouteBuilder<void>(
  pageBuilder: (_, _, _) => page, transitionDuration: const Duration(milliseconds: 220), transitionsBuilder: (_, a, _, child) => FadeTransition(opacity: a, child: child)));

/// Marks large at the left, what critics and viewers wrote at the right; one below the other on a phone. A press opens the whole of a text.
class ReviewsScreen extends StatelessWidget {
  const ReviewsScreen(this.item, this.told, {super.key, this.name = ''});

  /// Of an episode; without it the one of the title.
  final String name;
  final Item item;
  final Told told;

  @override
  Widget build(BuildContext context) {
    final room = Room.of(context), size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), z = Sizes.of(context), aside = room.aside(size) && room != Room.phone, two = size.width > 740;
    final all = [if (told.critics.isNotEmpty) Review('What critics said', 'Wikipedia', told.critics.join('\n\n')), ...told.reviews];
    final name = this.name.isEmpty ? item.name : this.name, big = two ? z.name * (name.length > 26 ? .6 : name.length > 14 ? .8 : 1) : name.length > 20 ? 28.0 : 34.0, mark = two ? 45 * z.k : 30.0;
    final head = <Widget>[
      Semantics(header: true, child: Text(name, maxLines: 3, overflow: TextOverflow.ellipsis, style: type(big.roundToDouble(), 700, const Color(0xFFFFFFFF), null, -.5))),
      SizedBox(height: two ? 24 : 18),
      if (two) for (final m in told.marks) Padding(padding: EdgeInsets.only(bottom: 16 * z.k), child: MergeSemantics(child: Row(children: [
        SizedBox(width: 128 * z.k, child: Align(alignment: Alignment.centerLeft, child: Source(m.from, value: m.value, height: 34 * z.k))), Flexible(child: Text(m.value, maxLines: 1, style: type(mark.roundToDouble(), 700)))])))
      else Wrap(spacing: 26, runSpacing: 14, children: [for (final m in told.marks) MergeSemantics(child: Row(mainAxisSize: MainAxisSize.min, spacing: 10, children: [Source(m.from, value: m.value, height: 26), Text(m.value, style: type(24, 700))]))]),
      const SizedBox(height: 18),
      Text(told.from.join(', '), style: type(14, 500, Hue.dim, 19)),
    ];
    final list = <Widget>[for (final r in all) _Said(r)];
    final Widget page = two
      ? Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          SizedBox(width: min(size.width * .32, 420 * z.k), child: SingleChildScrollView(padding: EdgeInsets.only(top: pad.top + (aside ? z.top : 84), bottom: pad.bottom + 32), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: head))),
          SizedBox(width: aside ? 40 * z.k : 32),
          Expanded(child: ListView.separated(padding: EdgeInsets.fromLTRB(0, pad.top + (aside ? z.top - 18 : 66), 0, pad.bottom + 48), itemCount: list.length, separatorBuilder: (_, _) => const SizedBox(height: 6),
            itemBuilder: (_, i) => Align(alignment: Alignment.topLeft, child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 860), child: list[i])))),
        ])
      : ListView(padding: EdgeInsets.fromLTRB(0, max(pad.top, 12) + 60, 0, pad.bottom + 32), children: [...head, const SizedBox(height: 16), for (final w in list) ...[Transform.translate(offset: const Offset(-16, 0), child: SizedBox(width: size.width - 8, child: w)), const SizedBox(height: 4)]]);
    final body = Stack(fit: StackFit.expand, children: [
      Padding(padding: EdgeInsets.only(left: pad.left + (aside ? z.left : 20), right: pad.right + (aside ? z.right : two ? 28 : 0)), child: page),
      if (!aside) Positioned(left: pad.left + 20, top: max(pad.top, 12), child: Round('left', 'Back', () => Go.back(context), color: Hue.shade)),
    ]);
    return Scaffold(body: Beside(here: item.kind == Kind.show ? 'shows' : 'film', child: Lit(item.poster, name: item.name, strength: .5, child: body)));
  }
}

/// What is known of one episode, on a page of its own.
void allReviews(BuildContext context, {required String name, required Item item, required List<Mark> marks, required List<Review> reviews, List<String> from = const []}) =>
  _open(context, ReviewsScreen(item, Told(marks: marks, reviews: reviews, from: from), name: name));

class _Said extends StatelessWidget {
  const _Said(this.r);
  final Review r;
  Widget _head() => Row(children: [
    Expanded(child: Text(r.who, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(18, 700))),
    if (r.mark > 0) Padding(padding: const EdgeInsets.only(left: 16), child: Text('${r.mark}/10', style: type(17, 700))),
    Padding(padding: const EdgeInsets.only(left: 14), child: Source(r.from)),
  ]);

  @override
  Widget build(BuildContext context) => Press(label: '${r.who}, ${r.from}${r.mark > 0 ? ', ${r.mark} of 10' : ''}. ${r.text}', radius: 20, onTap: () => oneReview(context, r),
    child: Padding(padding: const EdgeInsets.all(18), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      _head(), const SizedBox(height: 8), Text(r.text, maxLines: 4, overflow: TextOverflow.ellipsis, style: type(16, 500, Hue.soft, 23)),
    ])));
}

/// The whole of what somebody wrote.
void oneReview(BuildContext context, Review r) => panel<void>(context, r.who, (_) => Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
  Row(spacing: 14, children: [Source(r.from), if (r.mark > 0) Text('${r.mark}/10', style: type(16, 700)), if (DateTime.tryParse(r.day) case final d?) Text(day(d), style: type(15, 500, Hue.dim))]), const SizedBox(height: 16),
  SelectableText(r.text, style: type(17, 500, Hue.bright, 26)),
]));

/// Opens the trailer in the browser; without one it is looked for at YouTube.
void trailer(BuildContext context, Item item) => Outside.trailer(context, item: item);
