import 'dart:math';

import 'package:material_ui/material_ui.dart';

import '../browse.dart';
import '../data.dart';
import 'down_page.dart' show showDowns;
import '../go.dart';
import '../home_data.dart';
import '../look.dart';
import '../parts.dart';
import 'front.dart';
import 'home.dart' show listEquals2;
import 'options.dart' show resumeOf;

/// Movies, shows, or My list when [kind] is null: a preview, and rows that go on sideways. The full lists are in Search.
class LibraryScreen extends StatefulWidget {
  const LibraryScreen({super.key, this.kind, this.above});
  final Kind? kind;

  /// Stands in place of the preview.
  final Widget? above;
  @override
  State<LibraryScreen> createState() => _LibraryScreenState();
}

class _LibraryScreenState extends State<LibraryScreen> {
  List<Shelf>? shelves;
  List<Group> categories = const [];
  List<Channel> channels = const [];
  final feeds = <String, Feed>{};
  String? source;
  bool failed = false;

  String get section => widget.kind == Kind.show ? 'shows' : 'movies';

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final lib = LibraryOf.of(context), now = '${lib.me.id} ${lib.services.where((s) => s.on).map((s) => '${s.id} ${s.updated} ${s.movies} ${s.shows}').join()}';
    if (widget.kind == null) { lib.channels(group: 'Favourites').then((l) { if (mounted && !listEquals2(l, channels)) setState(() => channels = l); }, onError: (_) {}); return; }
    if (now != source) { source = now; _load(); }
  }

  @override
  void dispose() { _drop(); super.dispose(); }
  void _drop() { for (final f in feeds.values) { f.gone = true; } feeds.clear(); }

  Future<void> _load() async {
    final lib = LibraryOf.read(context), mine = source;
    _drop();
    failed = false;
    try {
      final l = await lib.pages.shelves(widget.kind!);
      if (!mounted || mine != source) return;
      setState(() => shelves = l);
      final c = await lib.pages.choices(widget.kind!);
      if (mounted && mine == source) setState(() => categories = c.categories.where((g) => g.count > 0).toList());
    } catch (_) { if (mounted && mine == source) setState(() => failed = true); }
  }

  Feed _feed(String id, Ask ask) => feeds[id] ??= Feed(LibraryOf.read(context), widget.kind!, ask, () { if (mounted) setState(() {}); });

  /// One good title that was not seen yet. Another one each time.
  Future<void> _surprise() async {
    final lib = LibraryOf.read(context), pages = lib.pages;
    try {
      for (final rating in [3, 2, 1, 0]) {
        final ask = Ask(all: true, rating: rating, sort: 3), many = (await pages.page(widget.kind!, ask, count: 1)).count;
        if (many == 0) continue;
        for (var n = 0; n < 6; n++) {
          final l = (await pages.page(widget.kind!, ask, from: many <= 40 ? 0 : _dice.nextInt(many - 40), count: 40)).items.where((i) => !pages.watchedAll(i.id) && resumeOf(lib, i.id) == null && i.id != _last).toList();
          if (!mounted) return;
          if (l.isEmpty) continue;
          final i = l[_dice.nextInt(l.length)];
          _last = i.id;
          return Go.title(context, i);
        }
      }
    } catch (_) {}
    if (mounted) say(context, 'You have seen everything here.');
  }

  static final _dice = Random();
  static String _last = '';

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), phone = !Room.of(context).big, button = Room.of(context).big ? 46.0 : 44.0;
    List<Slot> items(Iterable<Item> l, [Map<String, String> notes = const {}]) => [for (final i in l) Slot(item: i, note: notes[i.id])];
    List<Slot> going(Kind? k) => [for (final r in lib.resume) if (k == null || r.item.kind == k) Slot(item: r.item, resume: r, note: phone ? r.note.replaceFirst(RegExp(r' left$'), '') : null, said: r.note)];
    if (widget.kind == null) {
      final l = lib.list;
      return Front(
        above: widget.above, name: 'My list', lead: l.isEmpty ? const [] : items(l.take(6)),
        actions: phone || Room.of(context) == Room.upright ? [if (lib.downs.there) Round('download', 'Downloads', () => showDowns(context), size: button, inner: 22), Round('clock', 'History', () => Go.history(context), size: button, inner: 22), Round('search', 'Search', () => Go.search(context), size: button, inner: 22)] : const [],
        empty: const _Nothing('heart', 'Tap the heart on a film, a show or a channel to keep it here.'),
        lanes: [
          Lane('movies', 'Movies', slots: items(l.where((i) => i.kind == Kind.movie))), Lane('shows', 'Shows', slots: items(l.where((i) => i.kind == Kind.show))),
          Lane('channels', 'Channels', cut: Cut.station, slots: [for (final c in channels) Slot(channel: c)]),
        ]);
    }
    final kind = widget.kind!, all = shelves ?? const <Shelf>[], been = [for (final b in lib.pages.history) if (b.item.kind == kind) Slot(item: b.item, done: b.done)];
    final said = {for (final s in lib.suggestions(section)) s.title: s};
    Shelf? shelf(String n) => all.where((s) => s.name == n).firstOrNull;
    // A row that goes on: what is there at once, and more as it is scrolled.
    Lane? lane(String id, String title, Ask? ask) => ask == null ? null : Lane(id, title, feed: _feed(id, ask), open: () => Go.search(context, section: section, ask: ask));
    final you = said['For you'], own = shelf('For you'), popular = shelf('Popular'), added = shelf('Added lately');
    final lead = (you?.items ?? own?.items ?? popular?.items ?? const <Item>[]).where((i) => i.poster.isNotEmpty).take(5);
    return Front(
      name: kind == Kind.movie ? 'Movies' : 'Shows', lead: items(lead), loading: shelves == null && !failed, surprise: all.isEmpty ? null : _surprise,
      actions: [Round('filter', 'Filter', () => Go.search(context, section: section, ask: const Ask(all: true), filter: true), size: button, inner: 22), Round('search', 'Search', () => Go.search(context, section: section), size: button, inner: 22)],
      empty: failed ? _Nothing('reload', 'This could not be loaded.', again: () { setState(() => failed = false); _load(); }) : const _Nothing('film', 'Nothing here yet.'),
      lanes: [
        Lane('continue', 'Continue', slots: going(kind)),
        Lane('been', 'Recently watched', slots: been),
        ?lane('added', 'Recently added', added?.ask),
        Lane('you', 'For you', note: you?.note ?? own?.note ?? '', slots: items(you?.items ?? own?.items ?? const [], you?.notes ?? const {})),
        ?lane('popular', 'Popular', popular?.ask),
        if (shelf('Streaming services') case final s?) Lane('apps', 'Streaming services', cut: Cut.app, slots: [for (final a in s.apps) Slot(app: a, said: section)]),
        for (final s in all) if (s.ask?.kind != null) ...[
          for (final g in said.values) if (g.group == s.name) Lane('group ${g.title}', g.title, note: g.note, slots: items(g.items, g.notes)),
          ?lane('kind ${s.name}', s.name, s.ask),
        ],
        for (final c in categories) ?lane('category ${c.code}', c.name, Ask(all: true, category: c)),
      ]);
  }
}

class _Nothing extends StatelessWidget {
  const _Nothing(this.icon, this.text, {this.again});
  final String icon, text;
  final VoidCallback? again;
  @override
  Widget build(BuildContext context) => Row(children: [
    if (again == null) Ic(icon, size: 40, color: Hue.lilac) else Round(icon, 'Try again', again, size: 56, inner: 26, named: false),
    const SizedBox(width: 20),
    Flexible(child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 340), child: Text(text, style: type(17, 500, Hue.soft, 24)))),
  ]);
}

typedef Light = Lit;

/// Saves a film or a show, or takes it off the list.
class Heart extends StatelessWidget {
  const Heart(this.item, {super.key, this.size = 52, this.inner = 24, this.color = Hue.glass});
  final Item item;
  final double size, inner;
  final Color color;
  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), on = lib.saved(item.id);
    return Round(on ? 'heart_full' : 'heart', on ? 'Remove from my list' : 'Save to my list', () => lib.save(item.id, !on), size: size, inner: inner, color: color);
  }
}

/// One line of [choose].
class Choice {
  const Choice(this.text, {this.icon, this.note = ''});
  final String text, note;
  final String? icon;
}

/// Asks for one of several lines and gives its place: a sheet from the bottom on phones and upright tablets. On wide windows a small panel in the middle, or from the left when [aside].
Future<int?> choose(BuildContext context, {required String title, String text = '', required List<Choice> choices, int? on, bool aside = false}) {
  final room = Room.of(context), size = MediaQuery.sizeOf(context), panel = _Choices(title, text, choices, on);
  if (room == Room.phone || room == Room.upright) {
    return showModalBottomSheet<int>(
      context: context, useRootNavigator: true, isScrollControlled: true, backgroundColor: Hue.sheet, barrierColor: const Color(0x8C000000), elevation: 0, clipBehavior: Clip.antiAlias,
      shape: const RoundedRectangleBorder(borderRadius: BorderRadius.vertical(top: Radius.circular(32))), constraints: BoxConstraints(maxWidth: 560, maxHeight: size.height * .8), builder: (_) => panel);
  }
  return showGeneralDialog<int>(
    context: context, barrierDismissible: true, barrierLabel: 'Close', barrierColor: const Color(0x8C000000), transitionDuration: const Duration(milliseconds: 240),
    pageBuilder: (_, _, _) => Align(alignment: aside ? Alignment.centerLeft : Alignment.center, child: Container(
      width: aside ? 360 : 420, height: aside ? double.infinity : null, constraints: aside ? null : BoxConstraints(maxHeight: size.height * .8), clipBehavior: Clip.antiAlias,
      decoration: BoxDecoration(color: Hue.sheet, borderRadius: aside ? const BorderRadius.horizontal(right: Radius.circular(32)) : BorderRadius.circular(32)), child: panel)),
    transitionBuilder: (_, a, _, child) {
      final c = CurvedAnimation(parent: a, curve: Curves.easeOutCubic, reverseCurve: Curves.easeInCubic);
      return aside ? SlideTransition(position: c.drive(Tween(begin: const Offset(-.3, 0), end: Offset.zero)), child: FadeTransition(opacity: c, child: child)) : FadeTransition(opacity: c, child: ScaleTransition(scale: c.drive(Tween(begin: .96, end: 1)), child: child));
    });
}

class _Choices extends StatefulWidget {
  const _Choices(this.title, this.text, this.choices, this.on);
  final String title, text;
  final List<Choice> choices;
  final int? on;
  @override
  State<_Choices> createState() => _ChoicesState();
}

class _ChoicesState extends State<_Choices> {
  late final scroll = ScrollController(initialScrollOffset: max(0, (widget.on ?? 0) - 5) * 54);
  @override
  void dispose() { scroll.dispose(); super.dispose(); }
  @override
  Widget build(BuildContext context) => Semantics(scopesRoute: true, namesRoute: true, label: widget.title, explicitChildNodes: true, child: SafeArea(top: false, child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    Padding(padding: const EdgeInsets.fromLTRB(28, 28, 28, 12), child: Text(widget.title, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(24, 700, const Color(0xFFFFFFFF), 30))),
    Flexible(child: ListView(controller: scroll, shrinkWrap: true, padding: const EdgeInsets.fromLTRB(12, 0, 12, 20), children: [
      if (widget.text.isNotEmpty) Padding(padding: const EdgeInsets.fromLTRB(16, 0, 16, 14), child: Text(widget.text, style: type(16, 500, Hue.bright, 23))),
      for (final (i, c) in widget.choices.indexed) Padding(padding: const EdgeInsets.only(bottom: 2), child: Press(
        label: [c.text, if (c.note.isNotEmpty) c.note].join(', '), chosen: widget.on == null ? null : i == widget.on, radius: 16, onTap: () => Navigator.of(context).pop(i),
        child: Container(
          constraints: const BoxConstraints(minHeight: 52), padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8), decoration: BoxDecoration(color: i == widget.on ? Hue.here : null, borderRadius: BorderRadius.circular(16)),
          child: Row(children: [
            if (c.icon != null) ...[Ic(c.icon!, color: Hue.soft), const SizedBox(width: 16)],
            // A long note goes under it, where there is room for it.
            Expanded(child: c.note.length < 24 ? Text(c.text, style: type(17, 600)) : Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Text(c.text, style: type(17, 600)), Text(c.note, style: type(14, 500, Hue.dim, 19))])),
            if (c.note.isNotEmpty && c.note.length < 24) Text(c.note, style: type(14, 500, Hue.dim)),
            if (i == widget.on) const Ic('check', size: 20),
          ])))),
    ])),
  ])));
}
