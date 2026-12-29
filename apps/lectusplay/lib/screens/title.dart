import 'dart:math';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../browse.dart';
import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../outside.dart';
import '../parts.dart';
import '../strip.dart';
import '../version_pick.dart';
import 'front.dart' show Cinema;
import 'library.dart' show Choice, Heart, choose;
import 'marks.dart' show Marks;
import 'options.dart';
import 'rows.dart';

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
  String wide = '', trailer = '';
  bool failed = false;
  final strands = GlobalKey<StrandsState>(), play = FocusNode();

  Resume? get resume => resumeOf(LibraryOf.read(context), widget.item.id);
  Version? get chosen => version ?? item.versions.firstOrNull;
  bool get show => item.kind == Kind.show;
  String get picture => item.wide.isNotEmpty ? item.wide : wide;

  @override
  void initState() {
    super.initState();
    final lib = LibraryOf.read(context);
    lib.item(item.id).then((i) { if (mounted) setState(() => item = i); }, onError: (_) {});
    lib.similar(item).then((l) { if (mounted) setState(() => alike = l); }, onError: (_) {});
    lib.reviews(item).then((t) { if (mounted) setState(() { wide = t.wide; trailer = t.trailer; }); }, onError: (_) {});
    if (show) _load(season);
  }

  @override
  void dispose() { play.dispose(); super.dispose(); }

  Future<void> _load(int n) async {
    setState(() { if (n != season) episodes = null; season = n; failed = false; over = null; });
    List<Episode>? l;
    try { l = await LibraryOf.read(context).episodes(item, n); } catch (_) {}
    if (mounted && n == season) setState(() { failed = l == null; episodes = l ?? episodes; first ??= l?.firstOrNull; });
  }

  Future<void> _play([Episode? e]) async {
    // The player asks once whether to continue, and goes on by itself.
    await Go.play(context, item: item, episode: e, version: chosen);
    // The place, and what was watched, are others now.
    if (mounted && show) _load(season);
  }

  void _use(Version v) => setState(() => version = v);
  void _more() => options(context, item, page: false, version: chosen, onVersion: _use);

  Future<void> _episode(Episode e) async {
    final lib = LibraryOf.read(context), seen = e.part >= 1;
    final l = [
      (const Choice('Play from the start', icon: 'restart'), () async { await Go.play(context, item: item, episode: e, version: chosen, fromStart: true); }),
      (Choice(seen ? 'Mark as not watched' : 'Mark as watched', icon: seen ? 'eye_off' : 'eye'), () async => lib.pages.mark(item, !seen, episodes: [e])),
      (const Choice('Mark everything up to here', icon: 'check_list'), () async {
        final all = <Episode>[];
        for (var s = 1; s < season; s++) { try { all.addAll(await lib.episodes(item, s)); } catch (_) {} }
        lib.pages.mark(item, true, episodes: [...all, for (final x in episodes!) if (x.number <= e.number) x]);
      }),
    ];
    final i = await choose(context, title: '${e.number}. ${e.name}', text: e.plot, choices: [for (final (c, _) in l) c]);
    if (i == null || !mounted) return;
    await l[i].$2();
    if (mounted) _load(season);
  }

  // ---- keyboard

  KeyEventResult _key(FocusNode _, KeyEvent k) {
    if (k is KeyUpEvent || k.logicalKey != LogicalKeyboardKey.arrowDown || (strands.currentState?.hasFocus ?? true)) return KeyEventResult.ignored;
    return strands.currentState!.focus() ? KeyEventResult.handled : KeyEventResult.ignored;
  }

  // ---- the page

  @override
  Widget build(BuildContext context) {
    LibraryOf.of(context);
    final room = Room.of(context), size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), z = Sizes.of(context), phone = room == Room.phone, tall = size.width < 600 && size.height > size.width;
    final side = room.aside(size) && !phone, left = side ? z.left + pad.left : room.side + pad.left, right = side ? z.right + pad.right : room.side + pad.right;
    final page = Strands([if (show) _season(phone, z), if (alike.isNotEmpty) _alike(phone, z)], key: strands, left: left, right: right, gap: phone ? 10 : z.gap, between: phone ? 26 : z.between, head: phone ? 20 : z.head, bottom: pad.bottom + 28,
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
        Round('trailer', 'Trailer', _trailer, inner: 22, color: _dark), Heart(item, size: 44, inner: 22, color: _dark), Round('more', 'More', _more, inner: 22, color: _dark),
      ])),
      Padding(padding: EdgeInsets.fromLTRB(20, top, 20, 0), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        _name(34),
        const SizedBox(height: 10),
        Text(item.facts(), style: type(15, 500, Hue.soft)),
        const SizedBox(height: 14),
        Row(children: [
          Expanded(child: _button(52)),
          if (item.versions.length > 1) ...[const SizedBox(width: 10), ConstrainedBox(constraints: BoxConstraints(maxWidth: size.width * .46), child: VersionPick(versions: item.versions, chosen: chosen, onPick: _use, height: 52))],
        ]),
        if (item.plot.isNotEmpty) ...[const SizedBox(height: 14), Text(item.plot, maxLines: show ? 4 : null, overflow: show ? TextOverflow.ellipsis : null, style: type(16, 500, Hue.bright, 23))],
        if (item.cast.isNotEmpty) ...[const SizedBox(height: 10), _with(14)],
        _marks(14),
      ])),
    ]));
  }

  /// The marks of the critics, under the story on every screen; a press opens the reviews.
  Widget _marks(double gap) => Padding(padding: EdgeInsets.only(top: gap * .4), child: Marks(item));

  // Words at the left, the poster at the right, or a wide picture behind both.
  Widget _wide(Size size, EdgeInsets pad, Sizes z, double left, double right, bool side, bool flat) {
    final pw = flat ? 128.0 : z.tall, cinema = picture.isNotEmpty, words = flat ? 15.0 : z.words, button = flat ? 44.0 : 50 * z.k.clamp(.92, 1.2).toDouble(), e = over;
    final high = flat ? 0.0 : (show ? 372.0 : 400.0) * z.k, room = min(700 * max(1.0, z.k), size.width - left - right - (cinema ? 20 : pw + 40));
    return Stack(clipBehavior: Clip.none, children: [
      if (cinema) Positioned(right: 0, top: 0, width: size.width * .82, height: flat ? size.height : 520 * z.k, child: Cinema(picture))
      else Positioned(right: right, top: pad.top + (flat ? 16.0 : z.picture * (side ? 1.0 : 1.3)), child: ClipRRect(borderRadius: BorderRadius.circular(14), child: SizedBox(width: pw, height: pw * 1.5, child: Pic(item.poster, width: pw, label: item.name, other: ColoredBox(color: tone(item.name)))))),
      ConstrainedBox(constraints: BoxConstraints(minHeight: high, minWidth: size.width), child: Padding(
        padding: EdgeInsets.fromLTRB(left, pad.top + (side ? z.top - 12 * z.k - (show ? 26 * z.k : 0) : 14), 0, flat ? 22 : 30 * z.k),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          if (!side) Padding(padding: EdgeInsets.only(bottom: flat ? 8 : 26), child: Round('left', 'Back', () => Go.back(context), inner: 22, color: _dark)),
          SizedBox(width: room.toDouble(), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            _name(flat ? 32 : z.name),
            SizedBox(height: flat ? 6 : 8),
            Text(e == null ? item.facts() : ['Season ${e.season}, episode ${e.number}, ${e.name}', if (e.rating != null) 'rated ${e.rating}'].join(', '), maxLines: 2, overflow: TextOverflow.ellipsis, style: type(words, 600)),
            if ((e == null || e.plot.isEmpty ? item.plot : e.plot) case final plot when plot.isNotEmpty) ...[SizedBox(height: flat ? 6 : 10), Text(plot, maxLines: show ? 2 : 4, overflow: TextOverflow.ellipsis, style: type(words, 500, Hue.soft, (words * 1.45).roundToDouble()))],
            if (item.cast.isNotEmpty) ...[SizedBox(height: flat ? 6 : 8), _with(flat ? 13 : words * .86)],
            _marks(flat ? 8 : 12),
            SizedBox(height: flat ? 12 : 22 * z.k),
            Wrap(spacing: 12, runSpacing: 10, crossAxisAlignment: WrapCrossAlignment.center, children: [
              _button(button),
              if (item.versions.length > 1) VersionPick(versions: item.versions, chosen: chosen, onPick: _use, height: button),
              Round('trailer', 'Trailer', _trailer, size: button, inner: button * .44), Heart(item, size: button, inner: button * .44), Round('more', 'More', _more, size: button, inner: button * .44),
            ]),
          ])),
        ]))),
    ]);
  }

  void _trailer() => Outside.trailer(context, item: item, url: trailer);

  Widget _name(double size) => LayoutBuilder(builder: (context, b) {
    final big = type(size, 700, _white, (size * 1.1).roundToDouble(), -size * .02);
    final one = (TextPainter(text: TextSpan(text: item.name, style: big), textDirection: TextDirection.ltr, textScaler: MediaQuery.textScalerOf(context))..layout()).width <= b.maxWidth;
    return Semantics(header: true, child: Text(item.name, maxLines: 3, overflow: TextOverflow.ellipsis, style: one || size < 40 ? big : type(size * .72, 700, _white, (size * .8).roundToDouble(), -size * .012)));
  });

  Widget _with(double size) => Text('With ${item.cast.length == 1 ? item.cast.first : '${item.cast.take(item.cast.length - 1).join(', ')} and ${item.cast.last}'}', maxLines: 2, overflow: TextOverflow.ellipsis, style: type(size, 500, Hue.dim));

  Widget _button(double height) {
    final r = resume, e = r?.episode ?? first;
    final text = r == null ? !show || e == null ? 'Play' : 'Play S${e.season} E${e.number}' : e == null ? 'Continue' : 'Continue S${e.season} E${e.number}';
    return MainButton(text, show && e == null ? null : () => _play(e), height: height, node: play);
  }

  Strand _alike(bool phone, Sizes z) {
    final w = phone ? 102.0 : z.poster;
    return Strand('More like this', count: alike.length, width: w, height: w * 1.5, lit: (_) { if (over != null) setState(() => over = null); }, hold: (i) => options(context, alike[i]), play: (i) => playItem(context, alike[i]),
      cell: (i, c) => Poster(alike[i], width: w, onTap: () => Go.title(context, alike[i]), hold: () => options(context, alike[i]), lit: c.lit, node: c.node));
  }

  Strand _season(bool phone, Sizes z) {
    final l = episodes, w = phone ? 220.0 : (268 * z.k).roundToDouble(), picture = (w * 9 / 16).roundToDouble(), many = item.seasons > 1, going = resume?.episode, scale = MediaQuery.textScalerOf(context);
    final start = l == null ? 0 : max(0, l.indexWhere((e) => e.id == going?.id));
    return Strand(many ? 'Episodes' : failed ? 'The episodes could not be loaded' : l != null && l.isEmpty ? 'No episodes yet' : 'Season 1', id: 'season $season ${l == null ? 'soon' : ''}', count: l?.length ?? 0, soon: l == null && !failed ? 5 : 0, start: start,
      open: failed ? () => _load(season) : null, chips: many ? [for (var n = 1; n <= item.seasons; n++) 'Season $n'] : const [], chip: season - 1, onChip: (i) => _load(i + 1), under: phone,
      width: w, height: picture + 10 + scale.scale(44), hold: (i) => _episode(l![i]), play: (i) => Go.play(context, item: item, episode: l![i], version: chosen), lit: (i) { if (over != l![i]) setState(() => over = l[i]); },
      cell: (i, c) => EpisodeCard(l![i], width: w, high: picture, next: l[i].id == going?.id, onTap: () => _play(l[i]), hold: () => _episode(l[i]), cell: c));
  }
}

/// An episode: its picture with how far it is, its name, and its date and length.
class EpisodeCard extends StatelessWidget {
  const EpisodeCard(this.e, {super.key, required this.width, required this.high, required this.onTap, required this.hold, required this.cell, this.next = false});
  final Episode e;
  final double width, high;
  final bool next;
  final VoidCallback onTap, hold;
  final Cell cell;
  @override
  Widget build(BuildContext context) {
    final going = e.part > 0 && e.part < 1, name = '${e.number}. ${e.name}';
    final note = [if (e.minutes != null) going ? '${spell(max(1, (e.minutes! * (1 - e.part)).round()))} left' : spell(e.minutes!), if (e.date != null) day(e.date!)].join(', ');
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Press(label: [name, if (note.isNotEmpty) note, if (e.part >= 1) 'watched'].join(', '), chosen: next ? true : null, onTap: onTap, hold: hold, lift: true, lit: cell.lit, node: cell.node, radius: 12, child: ClipRRect(borderRadius: BorderRadius.circular(12), child: SizedBox(width: width, height: high, child: Stack(fit: StackFit.expand, children: [
        Pic(e.picture, width: width, wait: const Pulse(radius: 0), other: Container(color: Hue.field, alignment: Alignment.center, child: Text('${e.number}', style: type(high * .36, 700, const Color(0x40FFFFFF))))),
        if (going) Positioned(left: 12, right: 12, bottom: 11, child: Far(e.part)),
        if (e.part >= 1) Positioned(right: 8, top: 8, child: Container(width: 24, height: 24, alignment: Alignment.center, decoration: const BoxDecoration(color: Hue.shade, shape: BoxShape.circle), child: const Ic('check', size: 15))),
      ])))),
      const SizedBox(height: 10),
      ExcludeSemantics(child: Row(children: [if (next) const Padding(padding: EdgeInsets.only(right: 7), child: Ic('play', size: 13)), Expanded(child: Text(name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 600, _white, 22)))])),
      ExcludeSemantics(child: Text(note, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(14, 500, Hue.dim, 20))),
    ]);
  }
}
