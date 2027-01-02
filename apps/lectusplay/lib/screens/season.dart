import 'dart:async';
import 'dart:math';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../browse.dart';
import '../channels.dart';
import '../data.dart' hide Source;
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../strip.dart';
import 'depth_head.dart';
import 'depth_parts.dart';
import 'down.dart';
import 'library.dart' show Choice, choose;
import 'marks.dart';
import 'options.dart' show resumeOf;
import 'rows.dart';

const _white = Color(0xFFFFFFFF);

/// The order of a show's episodes, kept for each show and person: the newest first, or the first one.
/// Before there were records for it, it was a choice of this device.
bool newestFirst(Library lib, Item show) => lib is OwnChannels && (lib as OwnChannels).newestFirst(show) || lib.choice('order:${lib.me.id}:${show.id}', 'old') == 'new';
void turnOrder(Library lib, Item show) {
  final to = !newestFirst(lib, show), was = 'order:${lib.me.id}:${show.id}';
  if (lib is! OwnChannels) return lib.choose(was, to ? 'new' : 'old');
  if (lib.choice(was, 'old') == 'new') lib.choose(was, 'old');
  unawaited((lib as OwnChannels).showNewestFirst(show, to).catchError((_) {}));
}

/// The round button that turns the episodes round, with its words beside it where there is room.
class OrderButton extends StatelessWidget {
  const OrderButton(this.show, this.onTap, {super.key, this.words = true, this.after = false, this.node});
  final Item show;
  final VoidCallback onTap;
  final bool words, after;
  final FocusNode? node;
  @override
  Widget build(BuildContext context) {
    final text = newestFirst(LibraryOf.of(context), show) ? 'Newest first' : 'Oldest first', word = Text(text, maxLines: 1, style: type(15, 600, Hue.soft));
    return Press(label: 'Order of the episodes, $text', radius: 23, onTap: onTap, node: node, child: Row(mainAxisSize: MainAxisSize.min, children: [
      if (words) Padding(padding: const EdgeInsets.only(right: 10), child: word),
      Container(width: 44, height: 44, alignment: Alignment.center, decoration: const BoxDecoration(color: Hue.glass, shape: BoxShape.circle), child: const Ic('order', size: 21)),
    ]));
  }
}

/// What can be done with one episode.
Future<void> episodeMenu(BuildContext context, Item show, Episode e, {Version? version, bool page = true}) async {
  final lib = LibraryOf.read(context), seen = e.part >= 1, here = lib.downs.of(show, e);
  final l = [
    if (page) (const Choice('Details', icon: 'info'), () => Go.episode(context, show, e)),
    (const Choice('Play from the start', icon: 'restart'), () => Go.play(context, item: show, episode: e, version: version, fromStart: true)),
    if (lib.downs.may(show) && e.id.isNotEmpty) here == null ? (const Choice('Download', icon: 'download'), () => takeAlong(context, show, episodes: [e], version: version)) : (Choice(here.here ? 'Take away from this ${thisDevice(context)}' : 'Stop the download', icon: here.here ? 'trash' : 'stop'), () => lib.downs.away(here)),
    (Choice(seen ? 'Mark as not watched' : 'Mark as watched', icon: seen ? 'eye_off' : 'eye'), () async => lib.pages.mark(show, !seen, episodes: [e])),
    (const Choice('Mark everything up to here', icon: 'check_list'), () async {
      final all = <Episode>[];
      for (var s = 1; s <= e.season; s++) { try { all.addAll([for (final x in await lib.episodes(show, s)) if (s < e.season || x.number <= e.number) x]); } catch (_) {} }
      lib.pages.mark(show, true, episodes: all);
    }),
  ];
  final i = await choose(context, title: '${e.number}. ${e.name}', text: clear(e), choices: [for (final (c, _) in l) c]);
  if (i != null && context.mounted) await l[i].$2();
}

/// One season: its own picture, story and marks, and every episode in a list.
class SeasonScreen extends StatefulWidget {
  const SeasonScreen(this.show, this.number, {super.key, this.version});
  final Item show;
  final int number;
  final Version? version;
  @override
  State<SeasonScreen> createState() => _SeasonScreenState();
}

class _SeasonScreenState extends State<SeasonScreen> {
  List<Episode>? episodes;
  SeasonFacts facts = const SeasonFacts(0);
  NextEpisode? next;
  bool failed = false;

  /// Play was pressed before the episodes were there: it begins as soon as they are.
  bool begin = false;
  final strands = GlobalKey<StrandsState>(), play = FocusNode();
  final heard = <StreamSubscription<Object>>[];
  Item get show => widget.show;

  @override
  void initState() {
    super.initState();
    final lib = LibraryOf.read(context);
    _load();
    heard.add(lib.season(show, widget.number).listen((s) { if (mounted) setState(() => facts = s); }, onError: (_) {}));
    heard.add(lib.facts(show).listen((f) { if (mounted) setState(() => next = f.next?.season == widget.number ? f.next : null); }, onError: (_) {}));
  }
  @override
  void dispose() { for (final h in heard) { h.cancel(); } play.dispose(); super.dispose(); }

  Future<void> _load() async {
    List<Episode>? l;
    try { l = await LibraryOf.read(context).episodes(show, widget.number); } catch (_) {}
    if (!mounted) return;
    final go = begin && (ModalRoute.of(context)?.isCurrent ?? true);
    setState(() { failed = l == null; episodes = l ?? episodes; begin = false; });
    if (!go) return;
    if (_next(l ?? const []) case final e?) { await _play(e); } else { say(context, l == null ? 'The episodes could not be loaded.' : 'No episodes yet.'); }
  }
  /// The one that Play begins.
  Episode? _next(List<Episode> l) {
    final going = resumeOf(LibraryOf.read(context), show.id)?.episode;
    return l.where((e) => e.id == going?.id).firstOrNull ?? l.where((e) => e.part < 1).firstOrNull ?? l.firstOrNull;
  }
  void _soon() { if (episodes != null && !failed) return say(context, 'No episodes yet.'); setState(() => begin = true); if (failed) _load(); }

  Future<void> _play(Episode e) async { await Go.play(context, item: show, episode: e, version: widget.version); if (mounted) _load(); }
  Future<void> _menu(Episode e) async { await episodeMenu(context, show, e, version: widget.version); if (mounted) _load(); }
  Future<void> _open(Episode e) async { await Go.episode(context, show, e, version: widget.version); if (mounted) _load(); }

  void _all() {
    final l = episodes ?? const <Episode>[], seen = l.isNotEmpty && l.every((e) => e.part >= 1);
    LibraryOf.read(context).pages.mark(show, !seen, episodes: l);
    _load();
  }

  KeyEventResult _key(FocusNode _, KeyEvent k) {
    if (k is KeyUpEvent || k.logicalKey != LogicalKeyboardKey.arrowDown || (strands.currentState?.hasFocus ?? true)) return KeyEventResult.ignored;
    return strands.currentState!.focus() ? KeyEventResult.handled : KeyEventResult.ignored;
  }

  /// "2026, 8 of 10 episodes so far"
  String _line(Library lib, List<Episode> l) {
    final all = facts.episodes.length, y = facts.date?.year ?? [for (final e in l) ?e.date?.year].fold<int?>(null, (a, b) => a == null ? b : min(a, b)), out = [for (final e in facts.episodes) if (e.shown(lib.now)) e].length;
    final n = l.length, more = all > n && out < all;
    return [if (y != null) '$y', if (n > 0) more ? '$n of $all episodes so far' : '$n episode${n == 1 ? '' : 's'}'].join(', ');
  }

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), p = Frame(context), l = episodes ?? const <Episode>[], from = oneSource([for (final e in facts.episodes) e.marks]), best = bestOf(facts.episodes, from), up = newestFirst(lib, show);
    final rows = up ? l.reversed.toList() : l, narrow = p.size.width < 760, line = p.phone ? 14.0 : 24 * p.k;
    final here = [
      Strand.block('', id: 'order', block: (c) => Row(children: [
        OrderButton(show, () { turnOrder(lib, show); setState(() {}); }, node: c(0).node), const Spacer(),
        if (from.isNotEmpty) Padding(padding: EdgeInsets.only(right: narrow ? 58 : 106 * p.k), child: ExcludeSemantics(child: Source(from, height: 18))),
      ]), count: rows.length > 1 ? 1 : 0, between: p.phone ? 12 : 22 * p.k),
      for (final e in rows) Strand.block('', id: 'e${e.id}', count: 2, between: line, block: (c) => EpisodeLine(e, told: facts.of(e), from: from, best: best != null && facts.of(e)?.number == best.number, narrow: narrow, k: p.k, row: c(0), info: c(1), onTap: () => _play(e), hold: () => _menu(e), open: () => _open(e))),
      if (episodes == null && !failed) for (var i = 0; i < 4; i++) Strand.block('', id: 'soon $i', count: 0, between: line, block: (_) => Align(alignment: Alignment.centerLeft, child: Pulse(width: p.phone ? 118 : 200 * p.k, height: p.phone ? 66 : 112 * p.k, radius: 12))),
      if (failed && l.isEmpty) Strand.block('', id: 'failed', block: (c) => Align(alignment: Alignment.centerLeft, child: MainButton('Load the episodes again', _load, icon: 'restart', node: c(0).node))),
      if (facts.from.isNotEmpty && l.isNotEmpty) Strand.block('', id: 'from', count: 0, block: (_) => Text('From ${together(facts.from)}', style: type(14, 500, Hue.dim))),
    ];
    final page = Strands(here, key: strands, left: p.left, right: p.right, gap: p.gap, between: p.between, head: p.head, bottom: p.pad.bottom + 28, up: () { play.requestFocus(); return true; }, above: _head(lib, p, l));
    return Scaffold(backgroundColor: const Color(0xFF000000), body: Beside(here: 'shows', child: Focus(canRequestFocus: false, skipTraversal: true, onKeyEvent: _key, child: Lit(facts.picture.isEmpty ? show.poster : facts.picture, name: show.name, strength: .6, child: page))));
  }

  Widget _head(Library lib, Frame p, List<Episode> l) {
    final going = resumeOf(lib, show.id)?.episode, to = _next(l), seen = l.isNotEmpty && l.every((e) => e.part >= 1);
    final button = MainButton(to == null ? 'Play' : to.part > 0 && to.part < 1 || to.id == going?.id ? 'Continue E${to.number}' : 'Play E${to.number}', to == null ? _soon : () => _play(to), height: p.button, node: play, busy: begin);
    final check = Round('check', seen ? 'Mark all as not watched' : 'Mark all as watched', l.isEmpty ? null : _all, size: p.tall ? 44 : p.button, inner: p.tall ? 22 : p.button * .44, ink: seen ? Hue.lilac : _white);
    final along = lib.downs.may(show) && l.isNotEmpty ? DownButton(show, episodes: l, version: widget.version, size: p.tall ? 44 : p.button, inner: p.tall ? 22 : null) : null;
    final own = facts.picture.isEmpty ? show.poster : facts.picture, w = p.tall ? 116.0 : p.flat ? 120.0 : 240 * p.k, size = p.words;
    final cover = ClipRRect(borderRadius: BorderRadius.circular(p.phone ? 12 : 16), child: SizedBox(width: w, height: w * 1.5, child: Pic(own, width: w, other: ColoredBox(color: tone(show.name)))));
    final name = facts.name.isNotEmpty && !RegExp(r'^Season \d+$').hasMatch(facts.name) ? facts.name : '';
    final words = Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(show.name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(p.tall ? 15 : size, 600, Hue.soft)),
      BigName('Season ${widget.number}', size: p.tall ? 32 : p.flat ? 32 : p.z.name),
      if (name.isNotEmpty) Text(name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(size, 600)),
      const SizedBox(height: 6),
      Wrap(spacing: 14, runSpacing: 4, crossAxisAlignment: WrapCrossAlignment.center, children: [
        if (_line(lib, l) case final s when s.isNotEmpty) Text(s, style: type(p.tall ? 14 : size * .95, 600)), if (next case final n?) NextLine(n, now: lib.now, size: p.tall ? 14 : size * .95),
      ]),
      if (facts.marks.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 10), child: Semantics(label: [for (final m in facts.marks) '${m.from} ${m.value}'].join(', '), excludeSemantics: true, child: OneLine(facts.marks, height: p.tall ? 18 : 20))),
    ]);
    final story = facts.about.isEmpty ? null : Text(facts.about, maxLines: 5, overflow: TextOverflow.ellipsis, style: type(size, 500, Hue.bright, (size * 1.5).roundToDouble()));
    final back = Round('left', 'Back', () => Go.back(context), inner: 22);
    if (p.tall) {
      return Padding(padding: EdgeInsets.fromLTRB(20, max(p.pad.top, 12), 20, 22), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Row(spacing: 10, children: [back, const Spacer(), ?along, check]), const SizedBox(height: 14),
        Row(spacing: 18, children: [cover, Expanded(child: words)]),
        if (story != null) Padding(padding: const EdgeInsets.only(top: 16), child: story), const SizedBox(height: 16), button,
      ]));
    }
    return Padding(padding: EdgeInsets.fromLTRB(p.left, p.pad.top + (p.flat ? 14 : 62 * p.k), p.right, p.flat ? 22 : 46 * p.k), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      if (!p.side) back, SizedBox(height: p.flat ? 12 : p.side ? 0 : 34 * p.k),
      Row(crossAxisAlignment: CrossAxisAlignment.center, children: [
        cover, SizedBox(width: p.flat ? 24 : 44 * p.k),
        Expanded(child: Align(alignment: Alignment.centerLeft, child: ConstrainedBox(constraints: BoxConstraints(maxWidth: 620 * p.k), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          words, if (story != null) Padding(padding: const EdgeInsets.only(top: 12), child: story), SizedBox(height: p.flat ? 12 : 22 * p.k), Wrap(spacing: 12, children: [button, ?along, check]),
        ])))),
      ]),
    ]));
  }
}

/// An episode in the list of its season: a press plays, the i opens its page.
class EpisodeLine extends StatelessWidget {
  const EpisodeLine(this.e, {super.key, this.told, this.from = '', this.best = false, required this.narrow, this.k = 1, required this.row, required this.info, required this.onTap, required this.hold, required this.open});
  final Episode e;
  final EpisodeFacts? told;
  final String from;
  final bool best, narrow;
  final double k;
  final Cell row, info;
  final VoidCallback onTap, hold, open;
  @override
  Widget build(BuildContext context) {
    final w = narrow ? 118.0 : 200 * k, seen = e.part >= 1, date = e.date ?? told?.date, min = e.minutes ?? told?.minutes ?? 0, mark = markOf(told?.marks ?? e.marks, from), story = e.plot.isNotEmpty ? e.plot : told?.about ?? '', size = narrow ? 16.0 : (18 * k).clamp(16, 24).toDouble();
    final when = date == null ? '' : narrow ? day(date).replaceFirst(RegExp(r' \d{4}$'), '') : day(date), note = [if (when.isNotEmpty) when, if (min > 0) spell(min)].join(', '), name = '${e.number}. ${e.name}';
    return Row(children: [
      Expanded(child: Press(label: [name, if (best) 'the best so far', if (note.isNotEmpty) note, if (seen) 'watched', if (mark != null) '$from ${mark.value}', if (!narrow && story.isNotEmpty) seen ? story : opening(story).$1].join(', '), radius: 14, space: 6, lift: true, node: row.node, lit: row.lit, onTap: onTap, hold: hold, child: Row(children: [
        ClipRRect(borderRadius: BorderRadius.circular(12), child: SizedBox(width: w, height: w * .56, child: Stack(fit: StackFit.expand, children: [
          Pic(e.picture.isNotEmpty ? e.picture : told?.still ?? '', width: w, trim: true, wait: const Pulse(radius: 0), other: Container(color: Hue.field, alignment: Alignment.center, child: Text('${e.number}', style: type(w * .2, 700, const Color(0x40FFFFFF))))),
          if (e.part > 0 && !seen) Positioned(left: 8, right: 8, bottom: 8, child: Far(e.part)),
          if (seen && narrow) Positioned(right: 6, bottom: 6, child: Container(width: 22, height: 22, alignment: Alignment.center, decoration: const BoxDecoration(color: Hue.shade, shape: BoxShape.circle), child: const Ic('check', size: 14))),
        ]))),
        SizedBox(width: narrow ? 13 : 22 * k),
        Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Row(children: [Flexible(child: Text(name, maxLines: narrow ? 2 : 1, overflow: TextOverflow.ellipsis, style: type(size, 600))), if (best) const Padding(padding: EdgeInsets.only(left: 8), child: Ic('star', size: 17, color: Hue.wait))]),
          if (note.isNotEmpty) Text(note, maxLines: 1, overflow: TextOverflow.ellipsis, style: type((size * .84).roundToDouble(), 500, Hue.soft)),
          if (!narrow && story.isNotEmpty) ConstrainedBox(constraints: BoxConstraints(maxWidth: 660 * k), child: Padding(padding: const EdgeInsets.only(top: 4), child: Melting(story, clear: seen, lines: 2, style: type((size * .88).roundToDouble(), 500, Hue.bright, (size * 1.24).roundToDouble())))),
        ])),
        if (!narrow) SizedBox(width: 44 * k, child: seen ? const Center(child: Ic('check', size: 20, color: Hue.soft)) : null),
        SizedBox(width: narrow ? 46 : 56 * k, child: mark == null ? null : Text(mark.value, textAlign: TextAlign.right, maxLines: 1, style: type(size, 700))),
      ]))),
      SizedBox(width: narrow ? 4 : 18 * k),
      Press(label: 'About $name', radius: 24, node: info.node, lit: info.lit, lift: true, onTap: open, child: const SizedBox(width: 48, height: 48, child: Center(child: Ic('info', size: 23, color: Hue.soft)))),
    ]);
  }
}
