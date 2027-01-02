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
import 'down.dart' show DownButton;
import 'library.dart' show Heart;
import 'marks.dart';
import 'rows.dart';
import 'season.dart' show episodeMenu;

/// Everything about one episode. As long as it was not seen, nothing here says what happens in it. One without an id is not in the lists: it cannot be played.
class EpisodeScreen extends StatefulWidget {
  const EpisodeScreen(this.show, this.episode, {super.key, this.version});
  final Item show;
  final Episode episode;
  final Version? version;
  @override
  State<EpisodeScreen> createState() => _EpisodeScreenState();
}

class _EpisodeScreenState extends State<EpisodeScreen> {
  late Episode e = widget.episode;
  Episode? before, after;
  EpisodeFacts? facts;
  bool read = false, reviews = false; // the whole story, and what people wrote, though it was not seen
  var strands = GlobalKey<StrandsState>();
  final play = FocusNode();
  StreamSubscription<EpisodeFacts>? heard;
  Item get show => widget.show;
  bool get here => e.id.isNotEmpty;
  bool get seen => e.part >= 1;

  @override
  void initState() { super.initState(); _look(); }
  @override
  void dispose() { heard?.cancel(); play.dispose(); super.dispose(); }

  void _look() {
    final lib = LibraryOf.read(context), mine = e;
    heard?.cancel();
    heard = lib.episodeFacts(show, e).listen((f) { if (mounted) setState(() => facts = f); }, onError: (_) {});
    _beside(lib, mine);
  }

  /// The two beside it, also over the end of a season.
  Future<void> _beside(Library lib, Episode mine) async {
    Future<List<Episode>> of(int n) async { if (n < 1 || n > max(show.seasons, mine.season)) return const []; try { return [for (final x in await lib.episodes(show, n)) if (x.season == n) x]; } catch (_) { return const []; } }
    final l = await of(mine.season), a = l.where((x) => x.number < mine.number).lastOrNull ?? (await of(mine.season - 1)).lastOrNull;
    var b = l.where((x) => x.number > mine.number).firstOrNull ?? (await of(mine.season + 1)).firstOrNull;
    if (!mounted || mine.id != e.id || mine.number != e.number) return;
    setState(() { before = a; after = b; e = l.where((x) => x.id == e.id && here).firstOrNull ?? e; });
    if (b != null) return;
    // One that is still to come.
    try {
      await for (final s in lib.season(show, mine.season)) {
        final n = s.episodes.where((x) => x.number == mine.number + 1).firstOrNull;
        if (!mounted || mine.number != e.number || mine.season != e.season) return;
        if (n != null) setState(() => after = Episode(id: '', season: n.season, number: n.number, name: n.name, picture: n.still, date: n.date, minutes: n.minutes > 0 ? n.minutes : null, marks: n.marks));
      }
    } catch (_) {}
  }

  void _to(Episode x) {
    setState(() { e = x; facts = null; before = after = null; read = reviews = false; strands = GlobalKey<StrandsState>(); });
    _look();
    WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted && FocusManager.instance.highlightMode == FocusHighlightMode.traditional) play.requestFocus(); });
  }
  Future<void> _play() async { await Go.play(context, item: show, episode: e, version: widget.version); if (mounted) unawaited(_beside(LibraryOf.read(context), e)); }
  Future<void> _more() async { await episodeMenu(context, show, e, version: widget.version, page: false); if (mounted) unawaited(_beside(LibraryOf.read(context), e)); }

  KeyEventResult _key(FocusNode _, KeyEvent k) {
    if (k is KeyUpEvent || k.logicalKey != LogicalKeyboardKey.arrowDown || (strands.currentState?.hasFocus ?? true)) return KeyEventResult.ignored;
    return strands.currentState!.focus() ? KeyEventResult.handled : KeyEventResult.ignored;
  }

  String _name(Episode x, DateTime now) => x.id.isEmpty && x.date != null && x.date!.isAfter(now) ? '${x.number}. ${soon(x.date!, now).replaceFirstMapped(RegExp('^.'), (m) => m[0]!.toUpperCase())}' : '${x.season == e.season ? '' : 'S${x.season} '}${x.number}. ${x.name}';
  Widget _pill(Episode x, bool next, DateTime now, {Cell? c, double? width}) => Press(label: '${next ? 'Next' : 'Previous'} episode, ${_name(x, now)}', radius: 25, node: c?.node, lit: c?.lit, onTap: () => _to(x), child: Container(
    width: width, height: 48, constraints: const BoxConstraints(maxWidth: 230), padding: EdgeInsets.fromLTRB(next ? 20 : 14, 0, next ? 14 : 20, 0), decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(24)),
    child: Row(mainAxisSize: MainAxisSize.min, mainAxisAlignment: MainAxisAlignment.center, spacing: 10, children: [
      if (!next) const Ic('left', size: 19), Flexible(child: Text(_name(x, now), maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 600))), if (next) const Ic('right', size: 19)])));

  void _picture(List<String> l, int at) => Navigator.of(context, rootNavigator: true).push(PageRouteBuilder<void>(transitionDuration: const Duration(milliseconds: 220), transitionsBuilder: (_, a, _, child) => FadeTransition(opacity: a, child: child), pageBuilder: (_, _, _) => _Large(l, at)));

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), p = Frame(context), f = facts, story = e.plot.isNotEmpty && e.plot.trim() != show.plot.trim() ? e.plot : f?.about ?? '', date = e.date ?? f?.date, minutes = e.minutes ?? f?.minutes ?? 0, going = e.part > 0 && !seen;
    final marks = f?.marks.isNotEmpty ?? false ? f!.marks : e.marks, name = RegExp(r'^Episode \d+$').hasMatch(e.name) && (f?.name ?? '').isNotEmpty ? f!.name : e.name, words = p.words, all = [...?f?.reviews], open = seen || reviews, coming = !here && date != null && date.isAfter(lib.now);
    void every() => allReviews(context, name: name, item: show, marks: marks, reviews: open ? all : const [], from: f?.from ?? const []);
    final by = [if (f != null && f.writers.isNotEmpty) ('Written by', together(f.writers.take(4).toList())), if (f != null && f.directors.isNotEmpty) ('Directed by', together(f.directors.take(3).toList()))];
    final stills = f?.stills ?? const <String>[], w = p.phone ? 216.0 : (268 * p.k).roundToDouble();
    final rows = [
      if (f != null && f.guests.isNotEmpty) people(context, 'In this episode', f.guests, item: show, phone: p.phone, k: p.k, gap: p.gap, parts: seen || !here, id: 'guests'),
      if (by.isNotEmpty) Strand.block('', id: 'by', count: 0, block: (_) => FactGrid(by, phone: p.phone, k: p.k)),
      if (all.isNotEmpty && open) wrote(context, all, phone: p.phone, k: p.k, room: p.inner, gap: p.gap, all: every),
      if (all.isNotEmpty && !open) Strand.block('Reviews wait until you have seen it', id: 'wait', block: (c) => Align(alignment: Alignment.centerLeft, heightFactor: 1, child: Quiet('eye', 'Show them now', () => setState(() => reviews = true), node: c(0).node, lit: c(0).lit))),
      if (seen && stills.length > 1) Strand('Pictures', count: stills.length, width: w, height: w * 9 / 16, cell: (i, c) => Press(label: 'Picture ${i + 1} of ${stills.length}', radius: 12, lift: true, node: c.node, lit: c.lit, onTap: () => _picture(stills, i),
        child: ClipRRect(borderRadius: BorderRadius.circular(12), child: SizedBox(width: w, height: w * 9 / 16, child: Pic(stills[i], width: w, trim: true, wait: const Pulse(radius: 0)))))),
      if (p.tall && (before != null || after != null)) Strand.block('', id: 'beside', count: before != null && after != null ? 2 : 1, between: 16, block: (c) => Row(spacing: 10, children: [
        Expanded(child: before == null ? const SizedBox() : _pill(before!, false, lib.now, c: c(0))), Expanded(child: after == null ? const SizedBox() : _pill(after!, true, lib.now, c: c(before == null ? 0 : 1))),
      ])),
      if (f != null && f.from.isNotEmpty) Strand.block('', id: 'from', count: 0, block: (_) => Text('From ${together(once(f.from))}', style: type(14, 500, Hue.dim))),
    ];
    final (_, rest) = opening(story);
    final more = Round('more', 'More', here ? _more : null, size: p.tall ? 44 : p.button, inner: p.tall ? 22 : p.button * .44, color: p.tall ? const Color(0x80000000) : Hue.glass);
    final head = DeepHead(
      picture: stills.firstOrNull ?? (e.picture.isNotEmpty ? e.picture : f?.still ?? ''), above: p.tall ? 'Season ${e.season}, episode ${e.number}' : '${show.name}, season ${e.season}, episode ${e.number}', name: name,
      corner: [Heart(show, size: 44, inner: 22, color: const Color(0x80000000)), if (here && lib.downs.may(show)) DownButton(show, episode: e, version: widget.version, size: 44, inner: 22, color: const Color(0x80000000)), if (here) more],
      lines: [
        Wrap(spacing: 14, runSpacing: 4, crossAxisAlignment: WrapCrossAlignment.center, children: [
          if ([if (date != null) day(date), if (minutes > 0) spell(minutes)].join(', ') case final s when s.isNotEmpty) Text(s, style: type(words, 600)),
          if (seen) Row(mainAxisSize: MainAxisSize.min, spacing: 7, children: [const Ic('check', size: 17, color: Hue.soft), Text('Seen', style: type(words, 600, Hue.soft))]),
          if (coming) Row(mainAxisSize: MainAxisSize.min, spacing: 8, children: [const Ic('calendar', size: 19, color: Hue.lilac), Text('Comes ${soon(date, lib.now)}', style: type(words, 600, Hue.lilac))]),
          if (switch (f?.finale) { 'series' => 'The last episode', 'season' => 'The end of the season', 'middle' => 'Before a longer break', _ => '' } case final s when s.isNotEmpty) Text(s, style: type(words, 600, Hue.soft)),
        ]),
        if (marks.isNotEmpty) Align(alignment: Alignment.centerLeft, heightFactor: 1, child: Press(label: [for (final m in marks) '${m.from} ${m.value}', if (all.isNotEmpty && open) 'Reviews'].join(', '), radius: 10, space: 6, onTap: marks.length > 1 || all.isNotEmpty && open ? every : null,
          child: ConstrainedBox(constraints: const BoxConstraints(minHeight: 40), child: Align(alignment: Alignment.centerLeft, widthFactor: 1, heightFactor: 1, child: OneLine(marks, more: marks.length > 1 || all.isNotEmpty && open))))),
      ],
      story: story.isEmpty ? null : Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Melting(story, clear: seen || read, style: type(words, 500, Hue.bright, (words * 1.5).roundToDouble())),
        if (!seen && !read && rest.isNotEmpty) Quiet('eye', 'Read all of it', () => setState(() => read = true)),
      ]),
      buttons: [
        if (here) MainButton(seen ? 'Play again' : going ? 'Continue' : 'Play', _play, height: p.button, node: play),
        if (!p.tall) ...[Heart(show, size: p.button, inner: p.button * .44), if (here && lib.downs.may(show)) DownButton(show, episode: e, version: widget.version, size: p.button), if (here) more],
      ],
      aside: p.tall || before == null && after == null ? null : Wrap(spacing: 12, runSpacing: 10, children: [if (before != null) _pill(before!, false, lib.now), if (after != null) _pill(after!, true, lib.now)]));
    final page = Strands(rows, key: strands, left: p.left, right: p.right, gap: p.gap, between: p.between, head: p.head, bottom: p.pad.bottom + 28, up: () { play.requestFocus(); return play.context != null; }, above: head);
    return Scaffold(backgroundColor: const Color(0xFF000000), body: Beside(here: 'shows', child: Focus(canRequestFocus: false, skipTraversal: true, onKeyEvent: _key, child: Lit(show.poster, name: show.name, strength: .3, child: page))));
  }
}

/// One picture over the whole screen; the arrows and a swipe go to the next, anything else closes it.
class _Large extends StatefulWidget {
  const _Large(this.all, this.at);
  final List<String> all;
  final int at;
  @override
  State<_Large> createState() => _LargeState();
}

class _LargeState extends State<_Large> {
  late final pages = PageController(initialPage: widget.at);
  @override
  void dispose() { pages.dispose(); super.dispose(); }
  void _turn(int way) { final to = (pages.page!.round() + way).clamp(0, widget.all.length - 1); pages.animateToPage(max(0, to), duration: const Duration(milliseconds: 260), curve: Curves.easeOutCubic); }
  @override
  Widget build(BuildContext context) => Scaffold(backgroundColor: const Color(0xFF000000), body: Focus(autofocus: true, onKeyEvent: (_, k) {
    if (k is KeyUpEvent) return KeyEventResult.ignored;
    if (k.logicalKey == LogicalKeyboardKey.arrowRight) { _turn(1); return KeyEventResult.handled; }
    if (k.logicalKey == LogicalKeyboardKey.arrowLeft) { _turn(-1); return KeyEventResult.handled; }
    if (const [LogicalKeyboardKey.escape, LogicalKeyboardKey.enter, LogicalKeyboardKey.space, LogicalKeyboardKey.goBack, LogicalKeyboardKey.select].contains(k.logicalKey)) { Go.back(context); return KeyEventResult.handled; }
    return KeyEventResult.ignored;
  }, child: Stack(fit: StackFit.expand, children: [
    PageView.builder(controller: pages, itemCount: widget.all.length, itemBuilder: (_, i) => Semantics(label: 'Picture ${i + 1} of ${widget.all.length}', child: GestureDetector(onTap: () => Go.back(context), child: Pic(widget.all[i], clear: true)))),
    Positioned(left: MediaQuery.paddingOf(context).left + 20, top: max(MediaQuery.paddingOf(context).top, 16), child: Round('left', 'Back', () => Go.back(context), color: Hue.shade)),
  ])));
}
