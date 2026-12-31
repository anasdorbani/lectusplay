import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../shelf.dart';
import 'book.dart';
import 'depth_head.dart' show Frame;
import 'devices.dart' show homeOf;
import 'music_album.dart' show MusicPageFrame;
import 'music_home.dart' show barSpace2;
import 'photos.dart' show pageHead;
import 'rows.dart';
import 'sign_in.dart' show Entry;
import 'yours.dart' show Above;

/// The cover of a book. Without a picture its name stands on a colour. Covers of audiobooks are square, so they are shown whole.
class BookCover extends StatelessWidget {
  const BookCover(this.book, this.width, {super.key, this.badge = true});
  final Book book;
  final double width;
  final bool badge;
  static double high(double width) => (width * 1.5).roundToDouble();
  @override
  Widget build(BuildContext context) {
    final b = book, ear = width < 200 ? 32.0 : 44.0;
    final plain = Container(color: tone(b.name), padding: EdgeInsets.all(width * .09), child: ClipRect(child: OverflowBox(alignment: Alignment.topLeft, maxHeight: double.infinity, child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(b.name, maxLines: 5, overflow: TextOverflow.ellipsis, textScaler: TextScaler.noScaling, style: type((width * .115).clamp(12, 34).toDouble(), 700)), SizedBox(height: width * .05),
      Text(b.author, maxLines: 2, overflow: TextOverflow.ellipsis, textScaler: TextScaler.noScaling, style: type((width * .068).clamp(10, 20).toDouble(), 500, const Color(0xCCFFFFFF)))]))));
    return ClipRRect(borderRadius: BorderRadius.circular(8), child: SizedBox(width: width, height: high(width), child: Stack(fit: StackFit.expand, children: [
      if (b.cover.isEmpty) plain else if (b.heard) ColoredBox(color: tone(b.name), child: Pic(b.cover, width: width, clear: true, other: plain)) else Pic(b.cover, width: width, wait: const Pulse(radius: 0), other: plain),
      if (b.heard && badge) Positioned(right: 8, bottom: 8, child: Container(width: ear, height: ear, alignment: Alignment.center, decoration: const BoxDecoration(color: Hue.shade, shape: BoxShape.circle), child: Ic('headphones', size: ear * .55))),
    ])));
  }
}

/// How far somebody is in it: "12 %", "5 h left".
String farOf(Book b) => !b.begun ? '' : b.heard && b.length > b.at ? leftOf(b.length - b.at) : '${(b.part * 100).clamp(1, 99).round()} %';

/// A cover with its name under it, and a line when somebody is in it.
class BookCard extends StatelessWidget {
  const BookCard(this.book, this.width, {super.key, this.going = false, this.sub, required this.onTap, this.node, this.lit, this.text = 15});
  final Book book;
  final double width, text;

  /// With how far they are.
  final bool going;
  final String? sub;
  final VoidCallback onTap;
  final FocusNode? node;
  final ValueChanged<bool>? lit;
  static double height(BuildContext context, double width, double text, {bool going = false}) => BookCover.high(width) + (going ? 25 : 10) + MediaQuery.textScalerOf(context).scale((text * 1.35).roundToDouble()) * 2 + 4;
  @override
  Widget build(BuildContext context) {
    final b = book, under = going ? farOf(b) : sub ?? b.author;
    return SizedBox(width: width, child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Press(label: [b.name, b.author, if (b.heard) 'audiobook', if (going) farOf(b)].where((s) => s.isNotEmpty).join(', '), onTap: onTap, node: node, lit: lit, lift: true, radius: 8, child: BookCover(b, width)),
      if (going) Padding(padding: const EdgeInsets.only(top: 12), child: SizedBox(width: width, child: Far(b.part))),
      SizedBox(height: going ? 10 : 10),
      ExcludeSemantics(child: Text(b.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(text, 600))),
      if (under.isNotEmpty) ExcludeSemantics(child: Text(under, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(text, 500, Hue.soft))),
    ]));
  }
}

double _wide(Frame p) => p.phone ? 128 : (150 * p.k).roundToDouble();

/// Books and audiobooks: those somebody is in, the new ones, and all of them.
class BooksPage extends StatefulWidget {
  const BooksPage({super.key, required this.above, this.up});
  final Above above;
  final bool Function()? up;
  @override
  State<BooksPage> createState() => _BooksPageState();
}

class _BooksPageState extends State<BooksPage> {
  late final home = atHome(LibraryOf.read(context), homeOf(LibraryOf.read(context)));
  List<Book> going = const [], fresh = const [];
  List<Book>? all;
  int count = 0;
  Object? wrong;

  @override
  void initState() { super.initState(); _load(); }
  Future<void> _load() async {
    try {
      final (l, n) = await home.books(count: 40);
      final g = await home.begun(), f = n > 12 ? (await home.books(count: 20, fresh: true)).$1 : const <Book>[];
      if (mounted) setState(() { all = l; count = n; going = g; fresh = f; wrong = null; });
    } catch (e) { if (mounted && all == null) setState(() => wrong = e); }
  }
  Future<void> _open(Book b) async { await Go.to(context, BookScreen(b)); if (mounted) await _load(); }

  @override
  Widget build(BuildContext context) {
    final p = Frame(context), w = _wide(p), text = p.phone ? 15.0 : 16.0, l = all, side = p.phone ? 44.0 : 46.0;
    final above = widget.above([Round('search', 'Search books', () => Go.to(context, AllBooks(home, find: true)), size: side, inner: side * .48)]);
    if (wrong != null && l == null) return Column(children: [above, const SizedBox(height: 60), Text(whyNot(wrong!), textAlign: TextAlign.center, style: type(17, 500, Hue.soft, 24)), const SizedBox(height: 18), MainButton('Try again', _load, icon: 'sync')]);
    Strand row(String name, List<Book> l, {bool on = false, VoidCallback? open, int soon = 0}) => Strand(name, count: l.length, soon: soon, width: w, height: BookCard.height(context, w, text, going: on), open: open,
      cell: (i, c) => BookCard(l[i], w, going: on, text: text, node: c.node, lit: c.lit, onTap: () => _open(l[i])));
    return Strands([
      if (going.isNotEmpty) row('Continue', going, on: true),
      if (fresh.isNotEmpty) row('New books', fresh),
      row('All books', l ?? const [], soon: l == null ? 5 : 0, open: () => Go.to(context, AllBooks(home))),
    ], left: p.left, right: p.right, gap: p.phone ? 14 : 20, between: p.phone ? 26 : 36 * p.k, head: p.head, bottom: barSpace2(context), above: above, up: widget.up);
  }
}

/// All books by name, and those with some words in their name or author.
class AllBooks extends StatefulWidget {
  const AllBooks(this.home, {super.key, this.find = false});
  final AtHome home;
  final bool find;
  @override
  State<AllBooks> createState() => _AllBooksState();
}

class _AllBooksState extends State<AllBooks> {
  final words = TextEditingController(), field = FocusNode();
  var all = <Book>[];
  int count = -1, _turn = 0;
  bool busy = false;
  Object? wrong;
  Timer? _soon;

  @override
  void initState() { super.initState(); _more(); if (widget.find) WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) field.requestFocus(); }); }
  @override
  void dispose() { _soon?.cancel(); words.dispose(); field.dispose(); super.dispose(); }

  Future<void> _more({bool anew = false}) async {
    if (!anew && (busy || count >= 0 && all.length >= count)) return;
    final mine = anew ? ++_turn : _turn;
    busy = true;
    try {
      final (l, n) = await widget.home.books(from: anew ? 0 : all.length, words: words.text.trim());
      if (mounted && mine == _turn) setState(() { all = anew ? l : [...all, ...l]; count = l.isEmpty ? all.length : n; wrong = null; });
    } catch (e) { if (mounted && mine == _turn) setState(() => wrong = e); }
    if (mine == _turn) busy = false;
  }

  @override
  Widget build(BuildContext context) => MusicPageFrame(light: '', name: '', child: Builder(builder: (context) {
    final p = Frame(context), least = p.phone ? 100.0 : 140 * p.k, gap = p.phone ? 14.0 : 22.0, n = ((p.inner + gap) / (least + gap)).floor().clamp(2, 20), w = ((p.inner - gap * (n - 1)) / n).floorToDouble(), text = p.phone ? 14.0 : 16.0;
    return CustomScrollView(slivers: [
      SliverToBoxAdapter(child: pageHead(context, 'Books')),
      SliverToBoxAdapter(child: Padding(padding: EdgeInsets.fromLTRB(p.left, 0, p.right, 24), child: Align(alignment: Alignment.centerLeft, child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 520), child: Entry('Search books', words, focus: field, named: false, last: true, onChanged: (_) { _soon?.cancel(); _soon = Timer(const Duration(milliseconds: 250), () => _more(anew: true)); }))))),
      if (wrong != null) SliverToBoxAdapter(child: Center(child: Column(spacing: 18, children: [Text(whyNot(wrong!), style: type(17, 500, Hue.soft)), MainButton('Try again', () => _more(anew: true), icon: 'sync')])))
      else if (count == 0) SliverToBoxAdapter(child: Padding(padding: EdgeInsets.only(left: p.left), child: Text('No book is called that.', style: type(17, 500, Hue.soft))))
      else SliverPadding(padding: EdgeInsets.fromLTRB(p.left, 0, p.right, p.pad.bottom + 28), sliver: SliverGrid.builder(
        itemCount: count < 0 ? n * 2 : all.length, gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(crossAxisCount: n, crossAxisSpacing: gap, mainAxisSpacing: gap, mainAxisExtent: BookCard.height(context, w, text)),
        itemBuilder: (context, i) {
          if (count < 0) return Align(alignment: Alignment.topLeft, child: Pulse(width: w, height: BookCover.high(w)));
          if (i > all.length - 20) WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) _more(); });
          return BookCard(all[i], w, text: text, onTap: () => Go.to(context, BookScreen(all[i])));
        })),
    ]);
  }));
}
