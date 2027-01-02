import 'dart:async';
import 'dart:math';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../outside.dart';
import '../parts.dart';
import '../strip.dart';
import '../version_pick.dart';
import 'depth_head.dart' show BigName;
import 'depth_parts.dart';
import 'down.dart' show DownButton;
import 'front.dart' show Cinema;
import 'library.dart' show Heart;
import 'marks.dart' show Marks, reviews;
import 'options.dart';
import 'rows.dart';
import 'title_rows.dart';
import 'season.dart' show OrderButton, episodeMenu, newestFirst, turnOrder;

/// A film or a show.
class TitleScreen extends StatefulWidget {
  const TitleScreen(this.item, {super.key});
  final Item item;
  @override
  State<TitleScreen> createState() => _TitleScreenState();
}

const _dark = Color(0x80000000), _black = Color(0xFF000000), _white = Color(0xFFFFFFFF);

class _TitleScreenState extends State<TitleScreen> {
  late Item item = widget.item;
  late int season = resume?.episode?.season ?? 1;
  List<Item> alike = const [];
  List<Episode>? episodes;
  Episode? first, over; // of the season shown at first, and the one under the highlight
  Version? version;
  TitleFacts facts = const TitleFacts();
  Told told = const Told();
  List<Together> sets = const [];
  List<SeasonFacts> all = const []; // what is known of every season, for the dots
  EpisodeFacts? dot; // the one under the highlight
  final heard = <StreamSubscription<Object>>[];
  bool failed = false;

  /// Play was pressed before the episodes were there: it begins as soon as they are.
  bool begin = false;
  final strands = GlobalKey<StrandsState>(), play = FocusNode();

  Resume? get resume => resumeOf(LibraryOf.read(context), widget.item.id);
  Version? get chosen => version ?? item.versions.firstOrNull;
  bool get show => item.kind == Kind.show;
  String get picture => item.wide.isNotEmpty ? item.wide : told.wide;

  @override
  void initState() {
    super.initState();
    final lib = LibraryOf.read(context);
    lib.item(item.id).then((i) { if (mounted) setState(() => item = i); }, onError: (_) {});
    lib.similar(item).then((l) { if (mounted) setState(() => alike = l); }, onError: (_) {});
    lib.reviews(item).then((t) { if (mounted) setState(() => told = t); }, onError: (_) {});
    lib.sets(item).then((l) { if (mounted) setState(() => sets = l); }, onError: (_) {});
    heard.add(lib.facts(item).listen((f) { if (mounted) setState(() => facts = f); }, onError: (_) {}));
    if (!show) return;
    _load(season);
    heard.add(lib.seasons(item).listen((l) { if (mounted) setState(() => all = l); }, onError: (_) {}));
  }

  @override
  void dispose() { _quiet(); for (final h in heard) { h.cancel(); } play.dispose(); super.dispose(); }

  Future<void> _load(int n) async {
    setState(() { if (n != season) episodes = null; season = n; failed = false; over = null; });
    List<Episode>? l;
    try { l = await LibraryOf.read(context).episodes(item, n); } catch (_) {}
    if (mounted && n == season) setState(() { failed = l == null; episodes = l ?? episodes; first ??= l?.firstOrNull; });
    if (!mounted || !begin || n != season) return;
    setState(() => begin = false);
    if (!(ModalRoute.of(context)?.isCurrent ?? true)) return;
    if (l == null) return say(context, 'The episodes could not be loaded.');
    if (first == null) return say(context, 'No episodes yet.');
    await _play(resume?.episode ?? first);
  }

  Future<void> _play([Episode? e]) async {
    // The player asks once whether to continue, and goes on by itself.
    await Go.play(context, item: item, episode: e, version: chosen);
    // The place, and what was watched, are others now.
    if (mounted && show) _load(season);
  }

  void _use(Version v) => setState(() => version = v);
  void _more() => options(context, item, page: false, version: chosen, onVersion: _use, onChanged: _wait);

  // Somebody changed it at Home: its list comes anew in a few seconds, and this page follows.
  Library? _heardFrom;
  Timer? _enough;
  void _wait() {
    _fresh();
    _enough?.cancel(); _enough = Timer(const Duration(seconds: 40), _quiet);
    if (_heardFrom != null) return;
    (_heardFrom = LibraryOf.read(context)).addListener(_fresh);
  }
  void _quiet() { _heardFrom?.removeListener(_fresh); _heardFrom = null; _enough?.cancel(); }
  Future<void> _fresh() async {
    final lib = LibraryOf.read(context);
    try { final i = await lib.item(item.id); if (mounted) setState(() => item = i); } catch (_) { return; }
    if (!mounted) return;
    unawaited(heard.removeAt(0).cancel());
    heard.insert(0, lib.facts(item).listen((f) { if (mounted) setState(() => facts = f); }, onError: (_) {}));
  }

  Future<void> _episode(Episode e) async { await episodeMenu(context, item, e, version: chosen); if (mounted) _load(season); }

  /// A dot was pressed. An episode that is not in the lists has a page as well, only nothing to play.
  Future<void> _dot(EpisodeFacts f) async {
    Episode? e;
    try { e = (await LibraryOf.read(context).episodes(item, f.season)).where((x) => x.number == f.number).firstOrNull; } catch (_) {}
    if (!mounted) return;
    await Go.episode(context, item, e ?? Episode(id: '', season: f.season, number: f.number, name: f.name.isEmpty ? 'Episode ${f.number}' : f.name, picture: f.still, date: f.date, minutes: f.minutes > 0 ? f.minutes : null, marks: f.marks), version: chosen);
    if (mounted) _load(season);
  }
  Future<void> _seasonPage(int n) async { await Go.season(context, item, n, version: chosen); if (mounted) _load(season); }

  // ---- keyboard

  KeyEventResult _key(FocusNode _, KeyEvent k) {
    if (k is KeyUpEvent || k.logicalKey != LogicalKeyboardKey.arrowDown || (strands.currentState?.hasFocus ?? true)) return KeyEventResult.ignored;
    return strands.currentState!.focus() ? KeyEventResult.handled : KeyEventResult.ignored;
  }

  // ---- the page

  @override
  Widget build(BuildContext context) {
    final room = Room.of(context), size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), z = Sizes.of(context), phone = room == Room.phone, tall = size.width < 600 && size.height > size.width;
    final side = room.aside(size) && !phone, left = side ? z.left + pad.left : room.side + pad.left, right = side ? z.right + pad.right : room.side + pad.right;
    final gap = phone ? 10.0 : z.gap, k = phone ? 1.0 : z.k, inner = size.width - left - right, lib = LibraryOf.of(context);
    final who = facts.roles.isNotEmpty ? cast(facts.roles) : [for (final n in item.cast) Role(n)], said = [if (told.critics.isNotEmpty) Review('What critics said', 'Wikipedia', told.critics.join('\n\n')), ...told.reviews];
    final page = Strands([
      if (show) _season(phone, z),
      if (show) ?_good(lib, phone, k, inner),
      if (who.isNotEmpty) people(context, who.any((r) => !r.plays) && show ? 'Cast and makers' : who.every((r) => !r.plays) ? 'Makers' : 'Cast', who, item: item, phone: phone, k: k, gap: gap, id: 'cast'),
      ?comesWith(context, item, facts.extras, phone: phone, k: k),
      for (final s in sets) belongs(context, s, width: phone ? 102 : z.poster, open: () => Go.collection(context, s)),
      if (said.isNotEmpty) wrote(context, said, phone: phone, k: k, room: inner, gap: gap, all: () => reviews(context, item, Told(marks: lib.marks(item), reviews: told.reviews, critics: told.critics, from: told.from))),
      if (facts.awards.isNotEmpty) awards(context, facts.awards, phone: phone, k: k),
      ?about(context, item, facts, now: lib.now, ended: all.lastOrNull?.ended, phone: phone, k: k),
      if (alike.isNotEmpty) _alike(phone, z),
    ], key: strands, left: left, right: right, gap: gap, between: phone ? 28 : z.between * 1.25, head: phone ? 20 : z.head, bottom: pad.bottom + 28,
      up: () { play.requestFocus(); return true; }, above: tall ? _phone(size, pad) : _wide(size, pad, z, left, right, side, phone));
    final body = Focus(canRequestFocus: false, skipTraversal: true, onKeyEvent: _key, child: Lit(item.poster, name: item.name, strength: picture.isEmpty ? .8 : .35, child: page));
    return Scaffold(backgroundColor: _black, body: Beside(here: show ? 'shows' : 'film', child: body));
  }

  // One column with the picture at the top.
  Widget _phone(Size size, EdgeInsets pad) {
    final high = show && picture.isNotEmpty ? min(330.0, size.height * .391) : min(500.0, size.height * .592), wide = show && picture.isNotEmpty;
    final double top = max(high - (wide ? 114 : 96), max(pad.top, 12) + 56);
    return Padding(padding: const EdgeInsets.only(bottom: 28), child: Stack(children: [
      Positioned(left: 0, right: 0, top: 0, height: high, child: Pic(wide ? picture : item.poster, align: wide ? Alignment.center : const Alignment(0, -.6), other: const SizedBox.expand())),
      Positioned(left: 0, right: 0, top: 0, height: high + 2, child: Fade(LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter,
        colors: wide ? const [_dark, Color(0x00000000), _black] : const [Color(0x8C000000), Color(0x00000000), Color(0x00000000), _black], stops: wide ? const [0, .3, 1] : const [0, .26, .45, 1]))),
      Positioned(left: 20, right: 20, top: max(pad.top, 12), child: Row(spacing: 10, children: [
        Round('left', 'Back', () => Go.back(context), inner: 22, color: _dark), const Spacer(),
        Heart(item, size: 44, inner: 22, color: _dark), Round('more', 'More', _more, inner: 22, color: _dark),
      ])),
      Padding(padding: EdgeInsets.fromLTRB(20, top, 20, 0), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        BigName(item.name, size: 34, logo: facts.logo),
        const SizedBox(height: 8),
        _line(type(15, 600)),
        _marks(0),
        const SizedBox(height: 8),
        Row(children: [
          Expanded(child: _button(52)),
          if (item.versions.length < 2 && !_keeps) ...[const SizedBox(width: 10), Round('trailer', 'Trailer', _trailer, size: 52, inner: 22)],
          if (item.versions.length > 1) ...[const SizedBox(width: 10), ConstrainedBox(constraints: BoxConstraints(maxWidth: size.width * .46), child: VersionPick(versions: item.versions, chosen: chosen, onPick: _use, height: 52))],
        ]),
        if (item.versions.length > 1 || _keeps) Padding(padding: const EdgeInsets.only(top: 10), child: Row(spacing: 10, children: [
          Expanded(child: Press(label: 'Trailer', radius: 23, onTap: _trailer, child: Container(height: 46, decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(23)), child: Row(mainAxisAlignment: MainAxisAlignment.center, spacing: 10, children: [const Ic('trailer', size: 20), Text('Trailer', style: type(15, 600))])))),
          if (_keeps) Expanded(child: _along(46, wide: true)),
        ])),
        if (item.plot.isNotEmpty) ...[const SizedBox(height: 14), Text(item.plot, maxLines: show ? 4 : null, overflow: show ? TextOverflow.ellipsis : null, style: type(16, 500, Hue.bright, 23))],
      ])),
    ]));
  }

  bool get _keeps => LibraryOf.of(context).downs.may(item);
  Widget _along(double size, {bool wide = false}) => DownButton(item, version: chosen, from: resume?.episode ?? first, size: size, wide: wide);

  /// One line of facts, from which age, and when the next episode comes. The service's own number only stands there while no mark is known.
  Widget _line(TextStyle style) {
    final lib = LibraryOf.of(context), s = item.facts(rated: lib.marks(item).isEmpty), age = ageBox(facts.age);
    return Wrap(spacing: 14, runSpacing: 4, crossAxisAlignment: WrapCrossAlignment.center, children: [if (s.isNotEmpty) Text(s, style: style), if (age.isNotEmpty) AgeBox(age), for (final m in VersionWords.marks(chosen ?? item.versions.firstOrNull)) AgeBox(m, from: false), if (facts.next case final n? when !n.date.isBefore(DateTime(lib.now.year, lib.now.month, lib.now.day))) NextLine(n, now: lib.now, size: style.fontSize!)]);
  }

  /// What places say about it, in one line on every screen; a press opens the reviews.
  Widget _marks(double gap) => Padding(padding: EdgeInsets.only(top: gap * .4), child: Marks(item));

  // Words at the left, the poster at the right, or a wide picture behind both.
  Widget _wide(Size size, EdgeInsets pad, Sizes z, double left, double right, bool side, bool flat) {
    final pw = flat ? 128.0 : z.tall, cinema = picture.isNotEmpty, words = flat ? 15.0 : z.words, button = flat ? 44.0 : 50 * z.k.clamp(.92, 1.2).toDouble(), e = over;
    final top = flat ? 16.0 : z.picture * (side ? 1.0 : 1.3);
    // What follows begins below the poster: its button on the right lay over it.
    final high = flat ? 0.0 : max((show ? 372.0 : 400.0) * z.k, cinema ? 0.0 : pad.top + top + pw * 1.5), room = min(700 * max(1.0, z.k), size.width - left - right - (cinema ? 20 : pw + 40));
    return Stack(clipBehavior: Clip.none, children: [
      if (cinema) Positioned(right: 0, top: 0, width: size.width * .82, height: flat ? size.height : 520 * z.k, child: Cinema(picture))
      else Positioned(right: right, top: pad.top + top, child: ClipRRect(borderRadius: BorderRadius.circular(14), child: SizedBox(width: pw, height: pw * 1.5, child: Pic(item.poster, width: pw, label: item.name, other: ColoredBox(color: tone(item.name)))))),
      ConstrainedBox(constraints: BoxConstraints(minHeight: high, minWidth: size.width), child: Padding(
        padding: EdgeInsets.fromLTRB(left, pad.top + (side ? z.top - 12 * z.k - (show ? 26 * z.k : 0) : 14), 0, flat ? 22 : 30 * z.k),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          if (!side) Padding(padding: EdgeInsets.only(bottom: flat ? 8 : 26), child: Round('left', 'Back', () => Go.back(context), inner: 22, color: _dark)),
          SizedBox(width: room.toDouble(), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            BigName(item.name, size: flat ? 32 : z.name, logo: facts.logo),
            SizedBox(height: flat ? 6 : 8),
            if (e == null) _line(type(words, 600)) else Text('Season ${e.season}, episode ${e.number}, ${e.name}', maxLines: 1, overflow: TextOverflow.ellipsis, style: type(words, 600)),
            _marks(flat ? 0 : 8),
            if ((e == null || e.plot.isEmpty ? item.plot : clear(e)) case final plot when plot.isNotEmpty) ...[SizedBox(height: flat ? 6 : 10), Text(plot, maxLines: show ? 2 : 4, overflow: TextOverflow.ellipsis, style: type(words, 500, Hue.soft, (words * 1.45).roundToDouble()))],
            SizedBox(height: flat ? 12 : 22 * z.k),
            Wrap(spacing: 12, runSpacing: 10, crossAxisAlignment: WrapCrossAlignment.center, children: [
              // Too narrow for one line, the round ones stand together in the second.
              if (item.versions.length > 1) Wrap(spacing: 12, runSpacing: 10, children: [_button(button), VersionPick(versions: item.versions, chosen: chosen, onPick: _use, height: button)]) else _button(button),
              Row(mainAxisSize: MainAxisSize.min, spacing: 12, children: [
                Round('trailer', 'Trailer', _trailer, size: button, inner: button * .44), Heart(item, size: button, inner: button * .44), if (_keeps) _along(button), Round('more', 'More', _more, size: button, inner: button * .44),
              ]),
            ]),
          ])),
        ]))),
    ]);
  }

  /// The one that lies beside the film, else the page of one.
  void _trailer() {
    final l = facts.extras.where((x) => x.kind == 'trailer'), here = l.where((x) => x.id.isNotEmpty).firstOrNull;
    here != null ? playExtra(context, item, here) : Outside.trailer(context, item: item, url: l.firstOrNull?.url ?? told.trailer);
  }

  Widget _button(double height) {
    final r = resume, e = r?.episode ?? first;
    final text = r == null ? !show || e == null ? 'Play' : 'Play S${e.season} E${e.number}' : e == null ? 'Continue' : 'Continue S${e.season} E${e.number}';
    void soon() { if (episodes != null && !failed) return say(context, 'No episodes yet.'); setState(() => begin = true); if (failed) _load(season); }
    return MainButton(text, show && e == null ? soon : () => _play(e), height: height, node: play, busy: begin);
  }

  Strand _alike(bool phone, Sizes z) {
    final w = phone ? 102.0 : z.poster;
    return Strand('More like this', count: alike.length, width: w, height: w * 1.5, lit: (_) { if (over != null) setState(() => over = null); }, hold: (i) => options(context, alike[i]), play: (i) => playItem(context, alike[i]),
      cell: (i, c) => Poster(alike[i], width: w, onTap: () => Go.title(context, alike[i]), hold: () => options(context, alike[i]), lit: c.lit, node: c.node));
  }

  Strand _season(bool phone, Sizes z) {
    final lib = LibraryOf.of(context), up = newestFirst(lib, item), w = phone ? 220.0 : (268 * z.k).roundToDouble(), picture = (w * 9 / 16).roundToDouble(), going = resume?.episode, scale = MediaQuery.textScalerOf(context);
    final l = episodes == null ? null : up ? episodes!.reversed.toList() : episodes!, numbers = [for (var n = 1; n <= max(1, item.seasons); n++) n], tabs = up ? numbers.reversed.toList() : numbers;
    final start = l == null ? 0 : max(0, l.indexWhere((e) => e.id == going?.id)), told = all.where((s) => s.number == season).firstOrNull, best = bestOf(told?.episodes ?? const [], _from)?.number;
    void turn() { turnOrder(lib, item); setState(() {}); }
    return Strand(failed ? 'The episodes could not be loaded' : l != null && l.isEmpty ? 'No episodes yet' : 'Episodes', id: 'episodes', turn: '$season $up ${l == null}', count: l?.length ?? 0, soon: l == null && !failed ? 5 : 0, start: start,
      tabs: !failed && (l == null || l.isNotEmpty || numbers.length > 1), chips: failed || l != null && l.isEmpty && numbers.length < 2 ? const [] : [for (final n in tabs) 'Season $n'], chip: max(0, tabs.indexOf(season)), onChip: (i) => _load(tabs[i]), open: failed ? () => _load(season) : () => _seasonPage(season),
      tail: l == null || l.length < 2 && numbers.length < 2 ? null : (node) => OrderButton(item, turn, node: node, words: !phone),
      width: w, height: l != null && l.isEmpty || failed ? 1 : picture + 10 + scale.scale(44), hold: (i) => _episode(l![i]), play: (i) => Go.play(context, item: item, episode: l![i], version: chosen), lit: (i) { if (over != l![i]) setState(() => over = l[i]); },
      cell: (i, c) => EpisodeCard(l![i], width: w, high: picture, next: l[i].id == going?.id, best: best == l[i].number, onTap: () => _play(l[i]), hold: () => _episode(l[i]), cell: c));
  }

  String get _from => oneSource([for (final s in all) for (final e in s.episodes) e.marks]);

  /// How good the episodes are: nothing while hardly any is marked.
  Strand? _good(Library lib, bool phone, double k, double inner) {
    final from = _from, l = [for (final s in all) if (s.episodes.isNotEmpty) s]..sort((a, b) => b.number - a.number), best = bestOf([for (final s in l) ...s.episodes], from);
    if (best == null) return null;
    final e = dot ?? best, two = !phone && inner > 900;
    return Strand.block('How good the episodes are', id: 'good', block: (c) {
      final cell = c(0), dots = Dots(l, from: from, now: lib.now, phone: phone, k: k, node: cell.node, lit: cell.lit, onLit: (x) { if (x != dot) setState(() => dot = x); }, open: _dot, season: _seasonPage);
      final beside = Press(label: '${dot == null ? 'The best so far, ' : ''}season ${e.season}, ${e.number}. ${e.name}', radius: 12, space: 8, onTap: () => _dot(e), child: Beheld(e, from: from, best: e == best, phone: phone, k: k));
      return two ? Row(children: [Expanded(flex: 53, child: dots), Expanded(flex: 47, child: Padding(padding: EdgeInsets.only(left: 24 * k), child: beside))])
        : Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: 18, children: [dots, beside]);
    });
  }
}

/// An episode: its picture with how far it is, its name, and its date and length.
class EpisodeCard extends StatelessWidget {
  const EpisodeCard(this.e, {super.key, required this.width, required this.high, required this.onTap, required this.hold, required this.cell, this.next = false, this.best = false});
  final Episode e;
  final double width, high;
  final bool next, best;
  final VoidCallback onTap, hold;
  final Cell cell;
  @override
  Widget build(BuildContext context) {
    final going = e.part > 0 && e.part < 1, name = '${e.number}. ${e.name}';
    final note = [if (e.minutes != null) going ? '${spell(max(1, (e.minutes! * (1 - e.part)).round()))} left' : spell(e.minutes!), if (e.date != null) day(e.date!)].join(', ');
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Press(label: [name, if (note.isNotEmpty) note, if (best) 'the best of the season', if (e.part >= 1) 'watched'].join(', '), chosen: next ? true : null, onTap: onTap, hold: hold, lift: true, lit: cell.lit, node: cell.node, radius: 12, child: ClipRRect(borderRadius: BorderRadius.circular(12), child: SizedBox(width: width, height: high, child: Stack(fit: StackFit.expand, children: [
        Pic(e.picture, width: width, trim: true, wait: const Pulse(radius: 0), other: Container(color: Hue.field, alignment: Alignment.center, child: Text('${e.number}', style: type(high * .36, 700, const Color(0x40FFFFFF))))),
        if (going) Positioned(left: 12, right: 12, bottom: 11, child: Far(e.part)),
        if (e.part >= 1) Positioned(right: 8, top: 8, child: Container(width: 24, height: 24, alignment: Alignment.center, decoration: const BoxDecoration(color: Hue.shade, shape: BoxShape.circle), child: const Ic('check', size: 15))),
      ])))),
      const SizedBox(height: 10),
      SizedBox(width: width, child: ExcludeSemantics(child: Row(children: [if (next) const Padding(padding: EdgeInsets.only(right: 7), child: Ic('play', size: 13)), Flexible(child: Text(name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 600, _white, 22))), if (best) const Padding(padding: EdgeInsets.only(left: 7), child: Ic('star', size: 15, color: Hue.wait))]))),
      SizedBox(width: width, child: ExcludeSemantics(child: Text(note, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(14, 500, Hue.dim, 20)))),
    ]);
  }
}
