import 'package:material_ui/material_ui.dart';

import '../aloud.dart';
import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../shelf.dart';
import 'books.dart';
import 'depth_head.dart' show BigName, Frame;
import 'devices.dart' show homeOf;
import 'library.dart' show Choice, choose;
import 'listen.dart';
import 'music_album.dart' show MusicPageFrame;
import 'music_parts.dart' show tried;
import 'read.dart';
import 'whole.dart';

/// One book: what it is about, and Read. When Home has it read aloud, too, Listen is beside it.
class BookScreen extends StatefulWidget {
  const BookScreen(this.book, {super.key});
  final Book book;
  @override
  State<BookScreen> createState() => _BookScreenState();
}

class _BookScreenState extends State<BookScreen> {
  late final home = atHome(LibraryOf.read(context), homeOf(LibraryOf.read(context)));
  late Book book = widget.book;
  List<Book> more = const [];

  /// The same one to read, or read aloud.
  Book? twin;

  @override
  void initState() { super.initState(); _load(); }
  Future<void> _load() async {
    try {
      final b = await home.theBook(widget.book.id);
      if (mounted) setState(() => book = b);
      if (b.by.isEmpty) return;
      final l = (await home.booksBy(b.by.first)).where((x) => x.id != b.id).toList(), same = l.where((x) => x.heard != b.heard && _plain(x.name) == _plain(b.name)).firstOrNull;
      if (mounted) setState(() { twin = same; more = [for (final x in l) if (x.id != same?.id) x]; });
    } catch (_) { /* what the shelf knew stays */ }
  }
  static String _plain(String s) => s.toLowerCase().replaceAll(RegExp(r'[^\p{L}\p{N}]', unicode: true), '');

  Future<void> _read(Book b) async { await whole(context, ReadScreen(b, home)); if (mounted) await _load(); }
  Future<void> _hear(Book b) async {
    // Its chapters and files stand only on the page of the book itself.
    var full = b;
    if (b.id != book.id && !await tried(context, () async => full = await home.theBook(b.id)) || !mounted) return;
    await hear(context, home, Tale.of(full));
    if (mounted) await _load();
  }
  Future<void> _love() async { setState(() => book = book.but(loved: !book.loved)); if (!await tried(context, () => home.love(book.id, book.loved)) && mounted) setState(() => book = book.but(loved: !book.loved)); }

  Future<void> _more() async {
    final b = book, what = [
      (const Choice('Save on this device', icon: 'download'), () => saveIt(context, home, b.id)),
      if (!b.heard && (b.begun || b.done)) (const Choice('Begin again', icon: 'restart'), () async { if (await tried(context, () => home.forget(b.id)) && mounted) await _load(); }),
    ];
    final n = await choose(context, title: b.name, text: b.author, choices: [for (final w in what) w.$1]);
    if (n != null && mounted) await what[n].$2();
  }

  @override
  Widget build(BuildContext context) {
    LibraryOf.of(context);
    final b = book, p = Frame(context), tall = p.size.height > p.size.width, text = b.heard ? twin : b, ear = b.heard ? b : twin, high = p.tall ? 52.0 : p.button, white = const Color(0xFFFFFFFF);
    final facts = [if (b.year != null) '${b.year}', if (b.genres.isNotEmpty) b.genres.first.toLowerCase(), if (b.series.isNotEmpty) b.number == null ? b.series : '${b.series} ${b.number}', if (b.kind.isNotEmpty && !b.heard) b.kind.toUpperCase(), if (b.heard && b.length > Duration.zero) spell(b.length.inMinutes)].join(', ');
    final in_ = [b, ?twin].where((x) => x.begun).firstOrNull, far = in_ != null ? farOf(in_) : [?text].any((x) => x.done) ? 'Read to the end' : [?ear].any((x) => x.done) ? 'Heard to the end' : '';
    final heart = Round(b.loved ? 'heart_full' : 'heart', b.loved ? 'Not a favourite any more' : 'Favourite', _love, size: tall ? 44 : high), dots = Round('more', 'More', _more, size: tall ? 44 : high);
    final read = text == null ? null : MainButton(text.begun ? 'Go on' : 'Read', () => _read(text), icon: 'book', height: high);
    final listen = ear == null ? null : MainButton(ear.begun && !(text?.begun ?? false) ? 'Go on' : 'Listen', () => _hear(ear), icon: 'headphones', height: high);
    final buttons = [?read, ?listen];
    final words = [
      Semantics(header: true, child: tall ? Text(b.name, textAlign: TextAlign.center, maxLines: 4, overflow: TextOverflow.ellipsis, style: type(b.name.length > 30 ? 25 : 30, 700, white, b.name.length > 30 ? 31 : 37, -.45)) : BigName(b.name, size: p.flat ? 30 : p.z.name, lines: 3)),
      const SizedBox(height: 8),
      if (b.author.isNotEmpty) Text(b.author, textAlign: tall ? TextAlign.center : null, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(tall ? 17 : p.words, 600)),
      if (facts.isNotEmpty) Text(facts, textAlign: tall ? TextAlign.center : null, style: type(tall ? 15 : p.words * .92, 500, Hue.soft)),
      if (far.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 10), child: SizedBox(width: 220, child: Column(crossAxisAlignment: tall ? CrossAxisAlignment.center : CrossAxisAlignment.start, spacing: 8, children: [if (in_ != null) Far(in_.part), Text(far, style: type(14, 600, Hue.soft))]))),
    ];
    final story = b.about.isEmpty ? null : Text(b.about.replaceAll(RegExp(r'\n{2,}'), '\n'), maxLines: 40, overflow: TextOverflow.ellipsis, style: type(p.words, 500, Hue.bright, (p.words * 1.5).roundToDouble()));
    final w = p.phone ? 122.0 : (150 * p.k).roundToDouble(), size = p.phone ? 15.0 : 16.0, cover = tall ? (p.size.width * .46).clamp(150, 300).toDouble() : p.flat ? 130.0 : (300 * p.k).roundToDouble();
    final others = more.isEmpty ? null : Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Padding(padding: EdgeInsets.only(left: p.left, right: p.right), child: Text('More by ${b.by.first}', maxLines: 1, overflow: TextOverflow.ellipsis, style: type(p.head, 600))), const SizedBox(height: 14),
      SizedBox(height: BookCard.height(context, w, size), child: ListView.separated(scrollDirection: Axis.horizontal, clipBehavior: Clip.none, padding: EdgeInsets.only(left: p.left, right: p.right), itemCount: more.length, separatorBuilder: (_, _) => SizedBox(width: p.phone ? 14 : 20),
        itemBuilder: (_, i) => BookCard(more[i], w, text: size, sub: more[i].year == null ? '' : '${more[i].year}', onTap: () => Go.to(context, BookScreen(more[i]))))),
    ]);
    return MusicPageFrame(light: b.cover, name: b.name, child: ListView(padding: EdgeInsets.only(top: p.pad.top + (p.side ? 112 * p.k : 10), bottom: p.pad.bottom + 28), children: [
      if (!p.side) Padding(padding: EdgeInsets.fromLTRB(p.left, 0, p.right, 10), child: Row(spacing: 10, children: [Round('left', 'Back', () => Go.back(context)), const Spacer(), if (tall) ...[heart, dots]])),
      Padding(padding: EdgeInsets.only(left: p.left, right: p.right), child: tall
        ? Column(children: [
            BookCover(b, cover, badge: false), const SizedBox(height: 22), ...words, const SizedBox(height: 18),
            Row(mainAxisAlignment: MainAxisAlignment.center, spacing: 12, children: [for (final x in buttons) Flexible(child: ConstrainedBox(constraints: const BoxConstraints(minWidth: 150), child: x))]), const SizedBox(height: 22), ?story])
        : Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
            BookCover(b, cover, badge: false), SizedBox(width: p.flat ? 28 : 56 * p.k),
            Expanded(child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 720), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [...words, const SizedBox(height: 20), Wrap(spacing: 12, runSpacing: 12, children: [...buttons, heart, dots]), const SizedBox(height: 24), ?story]))),
          ])),
      if (others != null) Padding(padding: EdgeInsets.only(top: p.phone ? 34 : 56 * p.k), child: others),
    ]));
  }
}
