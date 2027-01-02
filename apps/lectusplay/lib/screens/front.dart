import 'dart:async';
import 'dart:math';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../browse.dart';
import '../data.dart';
import '../from.dart';
import '../go.dart';
import '../home_data.dart';
import '../intro.dart' show NestLogo;
import '../live_data.dart';
import '../look.dart';
import '../outside.dart';
import '../parts.dart';
import '../shell.dart';
import '../station.dart';
import 'library.dart' show Heart;
import 'matches.dart';
import 'options.dart';
import 'rows.dart';
import 'services.dart' show thousands;

/// One thing in a row, and what the top of the page says of it.
class Slot {
  const Slot({this.item, this.resume, this.channel, this.app, this.soon, this.tonight, this.match, this.badge = '', this.trailer = '', this.note, this.said, this.done = false});
  final Item? item;
  final Resume? resume;
  final Channel? channel;
  final App? app;
  final Coming? soon;
  final Tonight? tonight;
  final Game? match;
  final String badge, trailer;

  /// On the poster, and read aloud.
  final String? note, said;
  final bool done;
  String get id => item?.id ?? channel?.id ?? app?.code ?? (soon == null ? null : 'soon ${soon!.id}') ?? (match == null ? '${tonight?.channel.id}${tonight?.programme.start}' : 'match ${match!.name}${match!.start}');
}

enum Cut { poster, top, station, app, soon, tonight, match }

/// A row of a page as its data. With a [feed] it goes on as it is scrolled.
class Lane {
  Lane(this.id, this.title, {this.note = '', this.cut = Cut.poster, this.slots = const [], this.feed, this.open, this.chips = const [], this.chip = 0, this.onChip});
  final String id, title, note;
  final Cut cut;
  final List<Slot> slots;
  final Feed? feed;
  final VoidCallback? open;
  final List<String> chips;
  final int chip;
  final ValueChanged<int>? onChip;
  int get count => feed?.items.length ?? slots.length;
  Slot at(int i) => feed == null ? slots[i] : Slot(item: feed!.items[i]);
  bool get empty => chips.isEmpty && (feed == null ? slots.isEmpty : feed!.end && feed!.items.isEmpty);
}

/// Rows without a preview, inside another page: its margins, its way up, and what lights it.
class Within {
  const Within({required this.rows, required this.left, required this.right, required this.up, required this.lit});
  final GlobalKey<StrandsState> rows;
  final double left, right;
  final bool Function() up;
  final ValueChanged<Slot> lit;
}

/// A page that opens with a big preview and rows under it: Home, Movies, Shows and My list. On a computer the preview stays and says what is under the pointer or the highlight;
/// with fingers all of it scrolls. Until somebody points or moves, it changes by itself.
class Front extends StatefulWidget {
  const Front({super.key, required this.lanes, this.lead = const [], this.name = '', this.wide = false, this.actions = const [], this.empty, this.loading = false, this.surprise, this.above, this.within});
  final List<Lane> lanes;

  /// What the preview shows by itself.
  final List<Slot> lead;

  /// The name of the page, said on phones; Home has the logo there.
  final String name;

  /// The preview is a wide picture that melts into the page (Home). Without it the poster stands at the right.
  final bool wide;
  final List<Widget> actions;

  /// In place of the rows while there is nothing.
  final Widget? empty;
  final bool loading;

  /// Picks something good.
  final VoidCallback? surprise;

  /// In place of the preview: scrolls away with the rows.
  final Widget? above;
  final Within? within;
  static const every = Duration(seconds: 8);
  @override
  State<Front> createState() => _FrontState();
}

class _FrontState extends State<Front> with SingleTickerProviderStateMixin {
  final strands = GlobalKey<StrandsState>(), root = FocusNode(skipTraversal: true), play = FocusNode();
  late final tick = AnimationController(vsync: this, duration: Front.every)..addStatusListener((s) { if (s == AnimationStatus.completed) _turn(1); });
  PageController pages = PageController(initialPage: _middle, viewportFraction: .5);
  static const _middle = 6000;
  int at = 0;
  Slot? words, lit; // what is written at the top at once, and what lights the page a moment later
  Timer? _rest, _more;
  final known = <String, Item>{}; // with their story, once asked
  final asked = <String>{};
  final onAir = <String, Programme?>{};
  bool away = false;

  Slot? get lead => widget.lead.isEmpty ? null : widget.lead[at % widget.lead.length];
  Slot? get shown => words ?? lead ?? widget.lanes.where((l) => l.count > 0 && l.cut != Cut.app && (!_big || l.at(0).item != null)).map((l) => l.at(0)).firstOrNull;
  Slot? get light => lit ?? (words == null ? shown : null) ?? lead;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    away = !(ModalRoute.of(context)?.isCurrent ?? true);
    WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) { _run(); _tell(shown); } });
  }

  @override
  void didUpdateWidget(Front oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.lead.isNotEmpty) at %= widget.lead.length;
    WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) { _run(); _tell(shown); } });
  }

  @override
  void dispose() { _rest?.cancel(); _more?.cancel(); tick.dispose(); root.dispose(); play.dispose(); pages.dispose(); super.dispose(); }

  /// It moves on by itself only while nobody has pointed at something, no other page or panel is over it, and movement is welcome.
  void _run() {
    if (widget.within != null) return;
    final go = widget.lead.length > 1 && words == null && !away && !MediaQuery.disableAnimationsOf(context);
    if (go && !tick.isAnimating) tick.forward(from: tick.value == 1 ? 0 : null);
    if (!go && tick.isAnimating) tick.stop();
  }

  void _turn(int by) { if (_reel && pages.hasClients) { pages.animateToPage((pages.page ?? _middle).round() + by, duration: const Duration(milliseconds: 520), curve: Curves.easeInOutCubic); } else { _set(at + by); } }
  void _set(int to) {
    if (widget.lead.isEmpty || !mounted) return;
    setState(() { at = to % widget.lead.length; words = lit = null; });
    tick.value = 0;
    _run(); _tell(lead);
    if (widget.lead.length > 1) _tell(widget.lead[(at + 1) % widget.lead.length]); // the next one is ready before its turn
  }

  /// How a phone held upright shows it: posters to swipe through, or one that fills the top, which only a film or a show has.
  bool _reel = false, _big = false;

  /// A phone too short for the large pictures, such as one that opens like a book while it is closed: they are smaller there, so that the first row still shows.
  static bool _low(Size s) => s.height < 720;

  /// The posters to swipe through begin with the one that is being told about, also after the phone was opened, turned and closed again.
  void _reels(bool on, Size size) {
    final part = _low(size) ? min(.5, 132 / size.width) : .5;
    if (on && (!_reel && pages.initialPage != _middle + at || pages.viewportFraction != part)) {
      final old = pages;
      pages = PageController(initialPage: _middle + at, viewportFraction: part);
      WidgetsBinding.instance.addPostFrameCallback((_) => old.dispose());
    }
    _reel = on;
  }

  void _lit(Slot s) {
    if (s.id == words?.id) return;
    _rest?.cancel(); _more?.cancel();
    void say() { if (mounted) { setState(() => words = s); _run(); } }
    // Words follow the keyboard at once. A pointer on its way somewhere else changes nothing.
    if (Pointer.rests) { say(); } else { _rest = Timer(const Duration(milliseconds: 90), say); }
    _more = Timer(const Duration(milliseconds: 260), () { if (mounted && words?.id == s.id) { setState(() => lit = s); widget.within?.lit(s); _tell(s); } });
  }

  /// Asks for the story and the wide picture, once.
  Future<void> _tell(Slot? s) async {
    final lib = LibraryOf.read(context);
    if (s?.channel case final c? when !onAir.containsKey(c.id)) {
      onAir[c.id] = null;
      try { final p = (await lib.guide(c)).where((p) => p.on(lib.now)).firstOrNull; if (mounted) setState(() => onAir[c.id] = p); } catch (_) {}
    }
    final i = s?.item;
    if (i == null || i.plot.isNotEmpty && i.wide.isNotEmpty || !asked.add(i.id)) return;
    try { final full = await lib.item(i.id); if (mounted) setState(() => known[i.id] = full); } catch (_) { asked.remove(i.id); }
  }

  Item _full(Item i) => known[i.id] ?? i;

  // ---- keyboard

  KeyEventResult _key(FocusNode n, KeyEvent k) {
    if (k is KeyUpEvent) return KeyEventResult.ignored;
    final key = k.logicalKey, down = key == LogicalKeyboardKey.arrowDown, arrow = down || key == LogicalKeyboardKey.arrowUp || key == LogicalKeyboardKey.arrowRight;
    if (n.hasPrimaryFocus && arrow) { Pointer.rests = true; if (!(strands.currentState?.focus() ?? false)) play.requestFocus(); return KeyEventResult.handled; }
    if (down && !(strands.currentState?.hasFocus ?? false)) { return (strands.currentState?.focus() ?? false) ? KeyEventResult.handled : KeyEventResult.ignored; }
    return KeyEventResult.ignored;
  }

  bool _up() { if (play.context == null) return false; play.requestFocus(); return true; }

  // ---- rows

  Strand _strand(Lane l, double poster, double gap, double head, bool phone) {
    final station = phone ? 206.0 : (poster * 1.547).roundToDouble();
    final (w, h) = switch (l.cut) {
      Cut.poster => (poster, poster * 1.5), Cut.top => ((poster * (phone ? 1.63 : 1.58)).roundToDouble(), poster * 1.5 + poster * .08),
      Cut.match => (phone ? 250.0 : (poster * 1.9).roundToDouble(), MatchCard.high(context, phone ? 250.0 : (poster * 1.9).roundToDouble())),
      Cut.station => (station, (station * 9 / 16).roundToDouble()), Cut.app => ((station * .78).roundToDouble(), (station * .78 * 9 / 16).roundToDouble()),
      Cut.soon => (phone ? 250.0 : (poster * 2.013).roundToDouble(), (phone ? 141.0 : (poster * 1.133).roundToDouble()) + 10 + MediaQuery.textScalerOf(context).scale(46)), Cut.tonight => (phone ? 250.0 : (poster * 2.013).roundToDouble(), (phone ? 104.0 : (poster * .693).roundToDouble()) * max(1, MediaQuery.textScalerOf(context).scale(1))),
    };
    void press(int i) {
      final s = l.at(i);
      if (s.resume case final r?) { Go.play(context, item: r.item, episode: r.episode); return; }
      if (s.item case final i? when l.cut != Cut.tonight) return Go.title(context, i);
      if (s.channel case final c?) { Go.play(context, channel: c); return; }
      if (s.app case final a?) return Go.search(context, section: s.said ?? 'movies', ask: Ask(all: true, app: Group(a.code, a.name, a.count)));
      if (s.soon != null) { _soon(s.soon!); return; }
      if (s.tonight != null) { _tonight(s.tonight!); return; }
      if (s.match case final m?) { m.now(LibraryOf.read(context).now) ? playMatch(context, m) : matchSheet(context, m); return; }
    }
    void hold(int i) { final s = l.at(i); if (s.match case final m?) { matchSheet(context, m); return; } if (s.item case final i? when l.cut != Cut.tonight) options(context, i, all: l.open, allName: l.title); }
    return Strand(l.title, id: l.id, note: l.note, count: l.count, soon: l.feed != null && !l.feed!.end ? 9 : 0, width: w, height: h, open: l.open, chips: l.chips, chip: l.chip, onChip: l.onChip, under: phone,
      seen: l.feed == null || l.feed!.items.isNotEmpty ? null : l.feed!.more, hold: hold, lit: (i) => _lit(l.at(i)),
      play: (i) { final s = l.at(i); if (s.item != null && l.cut != Cut.tonight) { playItem(context, s.item!); } else { press(i); } },
      cell: (i, c) {
        if (l.feed != null && i > l.count - 14) scheduleMicrotask(l.feed!.more);
        final s = l.at(i);
        switch (l.cut) {
          case Cut.poster: return Poster(s.item!, key: ValueKey(s.id), width: w, part: s.resume?.part, note: s.note, said: s.said, done: s.done, onTap: () => press(i), hold: () => hold(i), lit: c.lit, node: c.node);
          case Cut.top: return _Ranked(i + 1, width: w, height: h, poster: poster, child: Poster(s.item!, width: poster, said: 'number ${i + 1}', onTap: () => press(i), hold: () => hold(i), lit: c.lit, node: c.node));
          case Cut.station: return _Station(s.channel!, width: w, known: onAir, onTap: () => press(i), cell: c);
          case Cut.match: return MatchCard(s.match!, width: w, mine: s.done, onTap: () => press(i), lit: c.lit, node: c.node);
          case Cut.app: return AppTile(s.app!, width: w, onTap: () => press(i), node: c.node, lit: c.lit);
          case Cut.soon: return SoonCard(s.soon!, width: w, high: h - 10 - MediaQuery.textScalerOf(context).scale(46), onTap: () => press(i), cell: c, onTell: () => _tellMe(s.soon!));
          case Cut.tonight: return TonightCard(s.tonight!, width: w, height: h, onTap: () => press(i), cell: c);
        }
      });
  }

  void _tellMe(Coming s) {
    LibraryOf.read(context).tellMe(s, !s.bell);
    say(context, s.bell ? 'You will not be told.' : 'You will hear when ${s.name} can be watched.');
  }

  Future<void> _soon(Coming s) async => Outside.trailer(context, url: s.trailer, name: s.name, year: s.date.year);
  Future<void> _tonight(Tonight t) async {
    final lib = LibraryOf.read(context);
    if (t.programme.on(lib.now)) return Go.play(context, channel: t.channel);
    if (mounted) await tonightMenu(context, t);
  }

  // ---- the page

  @override
  Widget build(BuildContext context) {
    LibraryOf.of(context);
    final room = Room.of(context), size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), bar = barSpace(context), z = Sizes.of(context);
    final tall = room == Room.phone && size.height > size.width, flat = room == Room.phone && !tall, fixed = !Room.touch && room.aside(size) && !flat;
    final left = widget.within?.left ?? (bar.left > 0 ? bar.left : room.side + pad.left), right = widget.within?.right ?? (tall ? room.side : bar.left > 0 && !flat ? z.right + pad.right : room.side + pad.right);
    final poster = tall ? 102.0 : flat ? 96.0 : z.poster, gap = room == Room.phone ? 10.0 : z.gap, head = room == Room.phone ? 20.0 : z.head;
    final lanes = [for (final l in widget.lanes) if (!l.empty) _strand(l, poster, gap, head, room == Room.phone)];
    _reels(tall && !widget.wide, size); _big = tall && widget.wide;
    final s = shown, l = light, i = l?.item == null ? null : _full(l!.item!);

    final Widget rows;
    if (lanes.isEmpty) {
      rows = widget.loading ? _bones(left, poster, gap, head) : Padding(padding: EdgeInsets.fromLTRB(left, 40, right, 0), child: widget.empty ?? const SizedBox.shrink());
    } else {
      rows = const SizedBox.shrink();
    }
    if (widget.within case final w?) {
      final keys = MediaQuery.viewInsetsOf(context).bottom;
      return lanes.isEmpty ? ListView(primary: false, padding: EdgeInsets.zero, children: [?widget.above, widget.loading ? _bones(left, poster, gap, head) : Padding(padding: EdgeInsets.fromLTRB(left, 40, right, 0), child: widget.empty ?? const SizedBox.shrink())])
        : Strands(lanes, key: w.rows, above: widget.above ?? SizedBox(height: room == Room.phone ? 8 : 20), left: left, right: right, gap: gap, between: tall ? 24 : flat ? 20 : z.between, head: head, bottom: keys + pad.bottom + 28, up: w.up);
    }
    Widget strands(Widget? above) => Strands(lanes, key: this.strands, above: above, left: left, right: right, gap: gap, between: tall ? 24 : flat ? 20 : z.between, head: head, bottom: max(bar.bottom, 40), up: _up);
    Widget page(Widget top) => fixed && widget.above == null
      ? Stack(fit: StackFit.expand, children: [top, Positioned(left: 0, right: 0, bottom: 0, top: _rows(z) - Strands.air, child: lanes.isEmpty ? Align(alignment: Alignment.topLeft, child: rows) : strands(null))])
      : lanes.isEmpty ? ListView(primary: false, children: [top, rows]) : strands(top);

    final Widget top = widget.above ?? (tall
      ? widget.wide ? _poster(size, pad, left) : _slide(pad, left, _low(size))
      : SizedBox(height: fixed ? null : flat ? 236 : _rows(z), child: _beside(s, z, left: left, right: right, flat: flat)));
    return Lit(i?.poster ?? l?.tonight?.film.poster ?? '', name: i?.name ?? l?.channel?.name ?? l?.app?.name ?? l?.soon?.name ?? '', strength: _big && i != null ? 0 : widget.wide && (i?.wide.isNotEmpty ?? false) ? .4 : .8, child: Focus(
      focusNode: root, autofocus: true, onKeyEvent: _key,
      child: NotificationListener<ScrollStartNotification>(
        onNotification: (n) { if (n.metrics.axis == Axis.vertical && tick.isAnimating && n.dragDetails != null) tick.stop(); return false; },
        child: page(top))));
  }

  double _rows(Sizes z) => widget.wide ? z.rows + (50 * z.k).roundToDouble() : z.rows;

  /// Grey shapes of what is about to come.
  Widget _bones(double left, double poster, double gap, double head) => IgnorePointer(child: SingleChildScrollView(physics: const NeverScrollableScrollPhysics(), child: Padding(padding: EdgeInsets.only(left: left, top: Strands.air), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
    for (var r = 0; r < 3; r++) ...[
      Pulse(width: 150.0 - r * 20, height: head), const SizedBox(height: 17),
      SizedBox(height: poster * 1.5, child: ListView.separated(shrinkWrap: true, scrollDirection: Axis.horizontal, physics: const NeverScrollableScrollPhysics(), itemCount: 12, separatorBuilder: (_, _) => SizedBox(width: gap), itemBuilder: (_, _) => Pulse(width: poster, height: poster * 1.5))),
      const SizedBox(height: 34),
    ],
  ]))));

  // Words at the left, the picture at the right: laptops, tablets, and a phone on its side.
  Widget _beside(Slot? s, Sizes z, {required double left, required double right, required bool flat}) {
    final size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), lib = LibraryOf.read(context);
    final item = s?.item == null ? null : _full(s!.item!), l = light, li = l?.item == null ? null : _full(l!.item!);
    final cinema = widget.wide && (li?.wide ?? l?.soon?.wide ?? l?.channel?.picture ?? '').isNotEmpty, wide = li?.wide ?? l?.soon?.wide ?? l?.channel?.picture ?? '';
    final edge = flat ? max(right - 16, 20.0) : right - 16, more = cinema ? 0 : widget.actions.length - 2; // the buttons at the right, and how many there are beyond the usual two
    var pw = flat ? 116.0 : z.tall, pr = widget.actions.isEmpty ? right : right + (flat ? 118 + more * 54 : (134 * z.k).roundToDouble() + more * 56), under = 0.0;
    final picture = li?.poster ?? l?.tonight?.film.poster ?? '';
    final name = flat ? 32.0 : widget.wide ? z.name * 1.16 : z.name, high = flat ? 236.0 : _rows(z);
    // Too narrow for words, poster and buttons side by side: the poster goes under the buttons.
    if (!cinema && widget.actions.isNotEmpty && size.width - left - pr - pw - 40 < 320) {
      under = pad.top + (flat ? 14 + 44 + 8 : 26 + 46 + 12);
      pw = min(pw, ((high - under - (flat ? 4 : 10)) / 1.5).floorToDouble()); pr = edge;
    }
    final room = min((widget.wide ? 600 : 640) * max(1.0, z.k), size.width - left - pr - (cinema ? 40 : pw + 40));
    final button = flat ? 42.0 : 50 * z.k.clamp(.92, 1.2).toDouble();
    return Stack(clipBehavior: Clip.none, children: [
      if (cinema) Positioned(right: 0, top: 0, width: size.width * .82, height: high + (flat ? 40 : 60), child: Cinema(wide, clock: tick))
      else if (picture.isNotEmpty) Positioned(right: pr, top: under > 0 ? under : pad.top + (flat ? 16.0 : z.picture * (Room.touch ? .8 : 1.0)), child: AnimatedSwitcher(
        duration: const Duration(milliseconds: 260), child: _large(li ?? l?.tonight?.film, picture, pw))),
      Positioned(
        left: left, top: flat ? 14 + pad.top : z.top - (widget.wide ? 4 : 12) * z.k + (Room.touch ? pad.top * .5 : 0.0), width: room.toDouble(),
        child: s == null ? (widget.loading ? const Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Pulse(width: 340, height: 56), SizedBox(height: 18), Pulse(width: 240, height: 20), SizedBox(height: 16), Pulse(width: 420, height: 20)]) : const SizedBox.shrink())
          : GestureDetector(
              onHorizontalDragEnd: widget.lead.length < 2 || !Room.touch ? null : (d) { final v = d.primaryVelocity ?? 0; if (v.abs() > 200) _set(at + (v < 0 ? 1 : -1)); },
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                AnimatedSwitcher(
                  duration: Duration(milliseconds: words == null ? 420 : 0), layoutBuilder: (now, before) => Stack(children: [...before, ?now]),
                  child: KeyedSubtree(key: ValueKey('${s.id} ${item?.plot.length}'), child: _Told(s, item, onAir[s.channel?.id], now: lib.now, name: name, words: flat ? 14 : z.words, flat: flat, badge: widget.wide && !flat))),
                SizedBox(height: flat ? 10 : 22 * z.k),
                _buttons(s, item, button),
                if (widget.lead.length > 1 && words == null && !flat) ...[SizedBox(height: 26 * z.k), _dots()],
              ]))),
      if (widget.actions.isNotEmpty) Positioned(right: edge, top: pad.top + (flat ? 14 : 26), child: Row(spacing: 10, children: widget.actions)),
    ]);
  }

  /// The large poster opens what it shows.
  Widget _large(Item? i, String picture, double w) {
    final p = ClipRRect(borderRadius: BorderRadius.circular(14), child: SizedBox(width: w, height: w * 1.5, child: Pic(picture, width: w, wait: const Pulse(radius: 0))));
    return i == null ? KeyedSubtree(key: ValueKey(picture), child: p) : Press(key: ValueKey(picture), label: i.name, radius: 14, lift: true, onTap: () => Go.title(context, i), hold: () => options(context, i), child: p);
  }

  Widget _buttons(Slot s, Item? item, double height) {
    final lib = LibraryOf.read(context), c = s.channel, soon = s.soon;
    if (item != null && s.tonight == null) {
      return Row(mainAxisSize: MainAxisSize.min, spacing: 12, children: [
        Flexible(child: _Main(playWords(lib, item), () => playItem(context, item), height, play)),
        if (widget.wide || s.trailer.isNotEmpty) Round('trailer', 'Trailer', () => Outside.trailer(context, item: item, url: s.trailer), size: height, inner: height * .44),
        Heart(item, size: height, inner: height * .44),
        if (widget.surprise != null) Round('dice', 'Surprise me', widget.surprise, size: height, inner: height * .44),
        Round('more', 'More', () => options(context, item), size: height, inner: height * .44),
      ]);
    }
    if (soon != null) {
      final told = soon.bell;
      return Row(mainAxisSize: MainAxisSize.min, spacing: 12, children: [_Main('Trailer', () => _soon(soon), height, play, icon: 'trailer'), Round('bell', told ? 'Don’t tell me' : 'Tell me when I can watch it', () => _tellMe(soon), size: height, inner: height * .44, color: told ? Hue.purple : Hue.glass)]);
    }
    if (s.tonight case final t?) return _Main(t.programme.on(lib.now) ? 'Watch' : 'At ${clock(t.programme.start)}', () => _tonight(t), height, play, icon: t.programme.on(lib.now) ? 'play' : 'clock');
    if (s.match case final m?) { final on = m.now(lib.now); return _Main(on ? 'Watch' : 'At ${clock(m.start!)}', () => on ? playMatch(context, m) : matchSheet(context, m), height, play, icon: on ? 'play' : 'clock'); }
    if (c != null) return _Main('Watch', () => Go.play(context, channel: c), height, play);
    return const SizedBox.shrink();
  }

  Widget _dots({bool middle = false}) => Semantics(label: '${at + 1} of ${widget.lead.length}', child: Row(mainAxisSize: MainAxisSize.min, children: [
    for (var i = 0; i < widget.lead.length; i++) GestureDetector(behavior: HitTestBehavior.opaque, onTap: () => _set(i), child: Padding(padding: EdgeInsets.fromLTRB(middle ? 3.5 : 0, 6, middle ? 3.5 : 7, 6), child: AnimatedContainer(
      duration: const Duration(milliseconds: 260), width: i == at ? 30 : 8, height: 5, clipBehavior: Clip.antiAlias, decoration: BoxDecoration(color: const Color(0x4DFFFFFF), borderRadius: BorderRadius.circular(3)), alignment: Alignment.centerLeft,
      child: i != at ? null : AnimatedBuilder(animation: tick, builder: (_, _) => FractionallySizedBox(widthFactor: MediaQuery.disableAnimationsOf(context) ? 1 : tick.value, child: const ColoredBox(color: Color(0xFFFFFFFF), child: SizedBox.expand())))))),
  ]));

  Widget _header(EdgeInsets pad, double left) => Padding(padding: EdgeInsets.fromLTRB(left, max(pad.top, 12), left, 0), child: SizedBox(height: 44, child: Row(spacing: 10, children: [
    Expanded(child: Align(alignment: Alignment.centerLeft, child: widget.name.isEmpty ? const NestLogo(height: 26) : FittedBox(fit: BoxFit.scaleDown, child: Semantics(header: true, child: Text(widget.name, style: type(34, 700, const Color(0xFFFFFFFF), 42, -.5)))))),
    if (widget.surprise != null) Round('dice', 'Surprise me', widget.surprise, inner: 22),
    ...widget.actions,
  ])));

  // A phone: one big poster under everything.
  Widget _poster(Size size, EdgeInsets pad, double left) {
    final s = shown, i = s?.item == null ? null : _full(s!.item!), high = _low(size) ? max(340.0, size.height - 318) : max(420.0, size.height * .66);
    final picture = i?.poster ?? '';
    // Channels alone: they begin right under the logo.
    if (i == null && !widget.loading) return Padding(padding: const EdgeInsets.only(bottom: 20), child: _header(pad, left));
    return SizedBox(height: high + 8, child: GestureDetector(
      onHorizontalDragEnd: widget.lead.length < 2 ? null : (d) { final v = d.primaryVelocity ?? 0; if (v.abs() > 200) _set(at + (v < 0 ? 1 : -1)); },
      onTap: i == null ? null : () => Go.title(context, i),
      child: Stack(fit: StackFit.expand, children: [
        if (picture.isNotEmpty) Positioned(left: 0, right: 0, top: 0, height: high, child: AnimatedSwitcher(
          duration: const Duration(milliseconds: 700), child: _Slow(key: ValueKey(picture), clock: tick, child: Pic(picture, align: const Alignment(0, -.5), other: const SizedBox.expand())))),
        Positioned(left: 0, right: 0, top: 0, height: high + 1, child: const Fade(LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter, colors: [Color(0x8C000000), Color(0x00000000), Color(0x33000000), Color(0xD9000000), Color(0xFF000000)], stops: [0, .22, .55, .84, 1]))),
        Positioned(left: 0, right: 0, top: 0, child: _header(pad, left)),
        if (i != null) Positioned(left: 20, right: 20, bottom: 18, child: _centred(s!, i)),
      ])));
  }

  Widget _centred(Slot s, Item i, {bool dots = false}) => Column(mainAxisSize: MainAxisSize.min, children: [
    AnimatedSwitcher(duration: const Duration(milliseconds: 300), child: Column(key: ValueKey(i.id), children: [
      FittedBox(fit: BoxFit.scaleDown, child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 420), child: Semantics(header: true, child: Text(i.name, maxLines: 2, textAlign: TextAlign.center, overflow: TextOverflow.ellipsis, style: type(i.name.length > 24 ? 28 : 36, 700, const Color(0xFFFFFFFF), i.name.length > 24 ? 33 : 42, -.6))))),
      const SizedBox(height: 4),
      Text([if (s.badge.isNotEmpty) s.badge, if (i.year != null && s.badge.isEmpty) '${i.year}', if (i.genre.isNotEmpty) i.genre, if (i.rating != null) 'rated ${i.rating}', if (i.minutes != null && s.badge.isEmpty) spell(i.minutes!)].join(', '), maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 600, Hue.soft)),
    ])),
    const SizedBox(height: 14),
    Row(mainAxisAlignment: MainAxisAlignment.center, spacing: 10, children: [
      Heart(i, size: 50, inner: 22), Flexible(child: _Main(playWords(LibraryOf.read(context), i), () => playItem(context, i), 50, play, width: resumeOf(LibraryOf.read(context), i.id)?.episode == null ? 160 : 200)), Round('more', 'More', () => options(context, i), size: 50, inner: 22),
    ]),
    if (dots && widget.lead.length > 1) Padding(padding: const EdgeInsets.only(top: 10), child: _dots(middle: true)),
  ]);

  // A phone: posters to swipe through; those beside are smaller and dimmed, and there is no end.
  Widget _slide(EdgeInsets pad, double left, bool low) {
    final l = widget.lead, s = lead;
    return Column(children: [
      _header(pad, left), SizedBox(height: low ? 10 : 16),
      if (s != null) ...[
        SizedBox(height: low ? 162 : 240, child: PageView.builder(
          key: ObjectKey(pages), controller: pages, clipBehavior: Clip.none, itemCount: l.length > 1 ? null : 1, onPageChanged: (i) => _set((i - _middle) % l.length),
          itemBuilder: (_, i) {
            final item = l[(i - _middle) % l.length].item!;
            return AnimatedBuilder(animation: pages, child: Poster(item, width: low ? 108 : 160, radius: low ? 14 : 16, onTap: () => i == pages.page?.round() ? Go.title(context, item) : pages.animateToPage(i, duration: const Duration(milliseconds: 320), curve: Curves.easeOutCubic)), builder: (_, child) {
              final off = i - (pages.position.hasContentDimensions ? pages.page! : _middle.toDouble()), far = off.abs().clamp(0.0, 1.0);
              // Of two titles the other one would stand on both sides.
              return Center(child: Opacity(opacity: l.length == 2 && off < 0 ? 1 - far : 1 - .5 * far, child: Transform.scale(scale: 1 - .17 * far, child: child)));
            });
          })),
        SizedBox(height: low ? 10 : 16),
        Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: _centred(Slot(item: s.item), _full(s.item!), dots: true)),
        const SizedBox(height: 14),
      ],
    ]);
  }
}

/// "On now", "At 21:15", "Tomorrow 14:00"
String clockSpan(Programme p, DateTime now) {
  if (p.on(now)) return 'On now, until ${clock(p.end)}';
  final d = DateTime(p.start.year, p.start.month, p.start.day).difference(DateTime(now.year, now.month, now.day)).inHours;
  return '${d < 12 ? 'Today' : d < 36 ? 'Tomorrow' : day(p.start)} ${clock(p.start)}';
}

class _Main extends StatelessWidget {
  const _Main(this.text, this.onTap, this.height, this.node, {this.icon = 'play', this.width});
  final String text, icon;
  final VoidCallback onTap;
  final double height;
  final double? width;
  final FocusNode node;
  @override
  Widget build(BuildContext context) => MainButton(text, onTap, icon: icon, height: height, width: width, node: node);
}

/// Name, facts and story of what is shown.
class _Told extends StatelessWidget {
  const _Told(this.slot, this.item, this.onAir, {required this.now, required this.name, required this.words, required this.flat, required this.badge});
  final Slot slot;
  final Item? item;
  final Programme? onAir;
  final DateTime now;
  final double name, words;
  final bool flat, badge;
  @override
  Widget build(BuildContext context) {
    final i = item, s = slot, r = s.resume, c = s.channel, t = s.tonight, soon = s.soon, a = s.app, p = onAir;
    final m = s.match, title = m != null ? m.name : t != null ? t.programme.name : i?.name ?? soon?.name ?? a?.name ?? p?.name ?? c?.name ?? '';
    final left = r == null ? '' : r.left > 0 ? '${spell(r.left)} left' : r.episode == null ? r.note : '';
    final facts = m != null ? [if (m.start != null) m.now(now) ? 'Since ${clock(m.start!)}' : '${clock(m.start!)} to ${clock(m.stop!)}', matchPlace(m), if (m.league.isNotEmpty) m.league].join(', ') : t != null ? '${clock(t.programme.start)} to ${clock(t.programme.end)}, ${t.channel.name}'
      : i != null ? [if (r?.episode case final e?) 'Season ${e.season}, episode ${e.number}, ${e.name}' else if (r != null) i.facts().replaceFirst(RegExp(r', [^,]*min$|, \d+ h$'), '') else i.facts(), if (left.isNotEmpty) left].join(', ')
      : soon != null ? ['In cinemas ${dayOf(soon.date, now)}', if (soon.genre.isNotEmpty) soon.genre].join(', ')
      : a != null ? '${thousands(a.count)} ${s.said == 'shows' ? 'shows' : 'movies'}'
      : c != null ? [if (p != null) c.name, if (p != null) '${clock(p.start)} to ${clock(p.end)}' else c.group].join(', ') : '';
    final plot = t?.programme.plot ?? i?.plot ?? soon?.about ?? p?.plot ?? '';
    return LayoutBuilder(builder: (context, b) {
      final scale = MediaQuery.textScalerOf(context), big = type(name, 700, const Color(0xFFFFFFFF), (name * 1.1).roundToDouble(), -name * .02);
      // A long name is written smaller, in two lines, so that all below stays in its place.
      final one = (TextPainter(text: TextSpan(text: title, style: big), textDirection: TextDirection.ltr, textScaler: scale)..layout()).width <= b.maxWidth;
      return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        if (badge) SizedBox(height: words * 1.5, child: s.badge.isEmpty ? null : Text(s.badge, maxLines: 1, style: type(words * .94, 700, Hue.lilac))),
        Semantics(header: true, child: Text(title, maxLines: one ? 1 : 2, overflow: TextOverflow.ellipsis, style: one ? big : type(name * .62, 700, const Color(0xFFFFFFFF), (name * .7).roundToDouble(), -name * .01))),
        SizedBox(height: flat ? 4 : 8),
        Text(facts, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(words, 600)),
        if (plot.isNotEmpty) ...[SizedBox(height: flat ? 4 : 10), Text(plot, maxLines: one && !flat ? 2 : flat && one ? 2 : 1, overflow: TextOverflow.ellipsis, style: type(words, 500, Hue.soft, (words * 1.45).roundToDouble()))],
      ]);
    });
  }
}

/// A wide picture that melts into the page at the left and below, and comes slowly nearer.
class Cinema extends StatelessWidget {
  const Cinema(this.url, {super.key, this.clock = const AlwaysStoppedAnimation(0)});
  final String url;
  final Animation<double> clock;
  @override
  Widget build(BuildContext context) => IgnorePointer(child: ShaderMask(
    blendMode: BlendMode.dstIn, shaderCallback: (r) => const LinearGradient(colors: [Color(0x00000000), Color(0x66000000), Color(0xFF000000)], stops: [0, .26, .55]).createShader(r),
    child: ShaderMask(
      blendMode: BlendMode.dstIn, shaderCallback: (r) => const LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter, colors: [Color(0xCC000000), Color(0xB3000000), Color(0x00000000)], stops: [0, .5, 1]).createShader(r),
      child: AnimatedSwitcher(duration: const Duration(milliseconds: 700), layoutBuilder: (now, before) => Stack(fit: StackFit.expand, children: [...before, ?now]), child: Padding(
        // The picture ends a little inside of what melts it: between two dots its edge would be a bright line.
        key: ValueKey(url), padding: const EdgeInsets.fromLTRB(2, 0, 0, 2), child: _Slow(clock: clock, child: Pic(url, trim: true, align: const Alignment(0, -.4), other: const SizedBox.expand())))))));
}

class _Slow extends StatelessWidget {
  const _Slow({super.key, required this.clock, required this.child});
  final Animation<double> clock;
  final Widget child;
  @override
  Widget build(BuildContext context) => ClipRect(child: ScaleTransition(scale: clock.drive(Tween(begin: 1.0, end: 1.06)), filterQuality: FilterQuality.low, child: SizedBox.expand(child: child)));
}

/// A place in the top 10: a big outlined number, and the poster over its right side.
class _Ranked extends StatelessWidget {
  const _Ranked(this.number, {required this.width, required this.height, required this.poster, required this.child});
  final int number;
  final double width, height, poster;
  final Widget child;
  @override
  Widget build(BuildContext context) => SizedBox(width: width, height: height, child: Stack(clipBehavior: Clip.none, children: [
    Positioned(left: 0, bottom: 0, height: poster * 1.02, width: width - poster * (number > 9 ? .78 : .7), child: ExcludeSemantics(child: CustomPaint(painter: _Number('$number', poster)))),
    Positioned(right: 0, top: 0, child: child),
  ]));
}

class _Number extends CustomPainter {
  const _Number(this.text, this.poster);
  final String text;
  final double poster;
  @override
  void paint(Canvas canvas, Size size) {
    final p = TextPainter(textDirection: TextDirection.ltr, text: TextSpan(text: text, style: TextStyle(
      fontFamily: 'Schibsted', fontSize: poster * 1.3, height: 1, letterSpacing: text.length > 1 ? -poster * .12 : 0, fontWeight: FontWeight.w700, foreground: Paint()..style = PaintingStyle.stroke..strokeWidth = max(2, poster * .02)..strokeJoin = StrokeJoin.round..color = Hue.lilac)))..layout();
    // The number stands on the lower edge.
    final base = p.computeDistanceToActualBaseline(TextBaseline.alphabetic);
    p.paint(canvas, Offset(-poster * .03, size.height - base - 2));
  }

  @override
  bool shouldRepaint(_Number old) => old.text != text || old.poster != poster;
}

class _Station extends StatefulWidget {
  const _Station(this.channel, {required this.width, required this.known, required this.onTap, required this.cell});
  final Channel channel;
  final double width;
  final Map<String, Programme?> known;
  final VoidCallback onTap;
  final Cell cell;
  @override
  State<_Station> createState() => _StationState();
}

class _StationState extends State<_Station> {
  Programme? now;
  @override
  void initState() { super.initState(); now = widget.known[widget.channel.id]; if (now == null) _ask(); }
  @override
  void didUpdateWidget(_Station oldWidget) { super.didUpdateWidget(oldWidget); if (oldWidget.channel.id != widget.channel.id || !(now?.on(LibraryOf.read(context).now) ?? true)) { now = null; _ask(); } }
  Future<void> _ask() async {
    final lib = LibraryOf.read(context), c = widget.channel;
    try { final p = (await lib.guide(c)).where((p) => p.on(lib.now)).firstOrNull; if (mounted && c.id == widget.channel.id) { widget.known[c.id] = p; setState(() => now = p); } } catch (_) {}
  }

  @override
  Widget build(BuildContext context) => StationCard(widget.channel, width: widget.width, now: now, at: LibraryOf.read(context).now, onTap: widget.onTap, lit: widget.cell.lit, node: widget.cell.node);
}

/// A film that comes to the cinemas: wide picture with its trailer, the day, and a bell. There is no way to play it, as nobody has it yet.
class SoonCard extends StatelessWidget {
  const SoonCard(this.film, {super.key, required this.width, required this.high, required this.onTap, required this.cell, required this.onTell});
  final Coming film;
  final double width, high;
  final VoidCallback onTap, onTell;
  final Cell cell;
  @override
  Widget build(BuildContext context) {
    final f = film, day = [dayOf(f.date, LibraryOf.read(context).now), if (f.genre.isNotEmpty) f.genre].join(', '), picture = f.wide.isEmpty ? f.poster : f.wide;
    return SizedBox(width: width, child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Press(label: '${f.name}, in cinemas $day, trailer', onTap: onTap, hold: onTell, lift: true, lit: cell.lit, node: cell.node, radius: 14, child: ClipRRect(borderRadius: BorderRadius.circular(14), child: SizedBox(width: width, height: high, child: Stack(fit: StackFit.expand, children: [
        picture.isEmpty ? ColoredBox(color: tone(f.name)) : Pic(picture, width: width, wait: const Pulse(radius: 0)), const ColoredBox(color: Color(0x33000000)),
        Center(child: Container(width: 48, height: 48, alignment: Alignment.center, decoration: const BoxDecoration(color: Hue.shade, shape: BoxShape.circle), child: const Ic('play', size: 20))),
      ])))),
      const SizedBox(height: 10),
      Expanded(child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Expanded(child: ExcludeSemantics(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(f.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 600, const Color(0xFFFFFFFF), 22)), Text(day, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(14, 500, Hue.soft, 20)),
        ]))),
        Round('bell', f.bell ? 'Don’t tell me' : 'Tell me when I can watch it', onTell, size: 44, inner: 20, color: f.bell ? Hue.purple : Hue.glass),
      ])),
    ]));
  }
}

/// A film on a channel this evening: its poster, when, what and where, on the ground of the channel.
class TonightCard extends StatelessWidget {
  const TonightCard(this.show, {super.key, required this.width, required this.height, required this.onTap, required this.cell});
  final Tonight show;
  final double width, height;
  final VoidCallback onTap;
  final Cell cell;
  @override
  Widget build(BuildContext context) {
    final t = show, poster = t.film.poster;
    return Press(label: '${clock(t.programme.start)}, ${t.programme.name}, ${t.channel.name}', onTap: onTap, lift: true, lit: cell.lit, node: cell.node, radius: 14, child: Grounded(t.channel, builder: (_, g) => Container(
      width: width, height: height, clipBehavior: Clip.antiAlias, decoration: BoxDecoration(gradient: g.gradient, borderRadius: BorderRadius.circular(14)),
      child: Row(children: [
        if (poster.isNotEmpty) SizedBox(width: height * .67, height: height, child: Pic(poster, width: height * .67, wait: const Pulse(radius: 0))),
        const SizedBox(width: 16),
        Expanded(child: Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(clock(t.programme.start), style: type(19, 700, g.ink, 25)), Text(t.programme.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 600, g.ink, 21)), Text(t.channel.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(14, 500, g.ink.withValues(alpha: .82), 20)),
        ])),
        const SizedBox(width: 10),
      ]))));
  }
}
