import 'dart:async';
import 'dart:math';

import 'package:flutter/foundation.dart' show listEquals;
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../browse.dart';
import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../station.dart';
import '../strip.dart';
import 'filter.dart';
import 'front.dart' show Slot, Within, clockSpan;
import 'home.dart' show SearchStart;
import 'options.dart';
import 'rows.dart';
import 'services.dart' show thousands;

/// One field for everything at once, and the place of the full lists: with a section, or with a filter, all titles that fit are here.
class SearchScreen extends StatefulWidget {
  const SearchScreen({super.key, this.section = '', this.ask, this.filter = false});

  /// 'live', 'movies' or 'shows' to look only there; empty for everything.
  final String section;
  final Ask? ask;

  /// Begins with the panel of the filter open.
  final bool filter;
  @override
  State<SearchScreen> createState() => _SearchScreenState();
}

class _SearchScreenState extends State<SearchScreen> {
  static const sections = [('', 'grid', 'Everything'), ('movies', 'film', 'Movies'), ('shows', 'shows', 'Shows'), ('live', 'tv', 'Channels')];
  late final node = FocusNode(onKeyEvent: _inField);
  final field = TextEditingController();
  final strands = GlobalKey<StrandsState>(), begin = GlobalKey<StrandsState>(), wall = GlobalKey<WallState>();
  late String section = widget.section;
  late Ask? ask = widget.ask;
  Timer? wait;
  Found? found;
  List<Airing> airings = const [];
  String asked = ''; // what [found] answers
  int turn = 0;
  Item? lit;
  Slot? glow; // what is under the pointer before anybody typed

  // The full list, a page at a time wherever it is looked at.
  final pages = <int, List<Item>>{}, asking = <int>{};
  int? count;
  bool failed = false;
  int listing = 0;
  static const _page = 60;

  Kind get kind => section == 'shows' ? Kind.show : Kind.movie;
  bool get lists => section == 'movies' || section == 'shows';

  @override
  void initState() {
    super.initState();
    if (lists) { ask ??= const Ask(all: true); _list(); }
    if (widget.filter) WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) _filter(); });
    lib.addListener(_changed);
  }

  late final lib = LibraryOf.read(context);
  Timer? news;

  /// Films came or went while the page is open: the same is asked again, without a word. The library tells much, so not each time.
  void _changed() => news ??= Timer(const Duration(seconds: 1), () async {
    news = null;
    if (!mounted) return;
    final text = field.text.trim(), mine = turn, list = listing;
    if (text.isNotEmpty) {
      try {
        final f = _here(await lib.find(text)), was = found;
        List<String> ids(Found f) => [for (final i in [...f.movies, ...f.shows]) i.id, for (final c in f.channels) c.id];
        if (mounted && mine == turn && was != null && !listEquals(ids(f), ids(was))) setState(() { found = f; lit = null; });
      } catch (_) {}
    }
    if (!lists || !mounted) return;
    try {
      final p = await lib.pages.page(kind, ask!, from: 0, count: _page);
      if (mounted && list == listing && (failed || p.count != count)) { listing++; asking.clear(); setState(() { pages..clear()..[0] = p.items; count = p.count; failed = false; }); }
    } catch (_) {}
  });

  Found _here(Found f) {
    bool here(String s) => section.isEmpty || section == s;
    return Found(here('movies') ? f.movies : const [], here('shows') ? f.shows : const [], here('live') ? f.channels : const []);
  }

  @override
  void dispose() { lib.removeListener(_changed); news?.cancel(); wait?.cancel(); field.dispose(); node.dispose(); super.dispose(); }

  void _list() { listing++; pages.clear(); asking.clear(); count = null; failed = false; _fetch(0); }

  Future<void> _fetch(int n) async {
    if (pages.containsKey(n) || !asking.add(n)) return;
    final mine = listing;
    try {
      final p = await LibraryOf.read(context).pages.page(kind, ask!, from: n * _page, count: _page);
      if (mounted && mine == listing) setState(() { pages[n] = p.items; count = p.count; });
    } catch (_) { if (mounted && mine == listing) setState(() => failed = true); }
    if (mine == listing) asking.remove(n);
  }

  Item? _at(int i) { final p = pages[i ~/ _page]; if (p == null) { scheduleMicrotask(() { if (mounted) _fetch(i ~/ _page); }); return null; } return i % _page < p.length ? p[i % _page] : null; }

  void _section(String s) {
    setState(() { section = s; ask = lists ? const Ask(all: true) : null; lit = null; });
    if (lists) _list();
    if (field.text.trim().isNotEmpty) _find(field.text.trim(), 0);
    if (!Room.touch) node.requestFocus();
  }

  void _filter() => openFilter(context, kind: kind, ask: ask ?? const Ask(all: true), onChange: (a) { setState(() => ask = a); if (field.text.isNotEmpty) { field.clear(); _typed(''); } _list(); });
  void _without(Ask a) { setState(() => ask = a); _list(); }

  void _typed(String s) {
    final text = s.trim();
    wait?.cancel();
    if (text.isEmpty) { turn++; LibraryOf.read(context).programmes('').ignore(); setState(() { found = null; airings = const []; lit = null; }); return; }
    _find(text, 150);
  }

  void _find(String text, int ms) {
    final mine = ++turn;
    wait?.cancel();
    wait = Timer(Duration(milliseconds: ms), () async {
      if (section.isEmpty || section == 'live') {
        if (text.length > 2) lib.programmes(text).then((l) { if (mounted && mine == turn) setState(() => airings = l.take(40).toList()); }, onError: (_) {});
      }
      Found f;
      try { f = await lib.find(text); } catch (_) { f = const Found([], [], []); }
      if (!mounted || mine != turn) return;
      setState(() { asked = text; lit = null; if (text.length < 3 || section != '' && section != 'live') airings = const []; found = _here(f); });
    });
  }

  /// Something was chosen, so these words were worth keeping.
  void _keep() { final t = field.text.trim(); if (t.length > 1) LibraryOf.read(context).searched(t); }

  // ---- keyboard

  bool _into() => strands.currentState?.focus() ?? begin.currentState?.focus() ?? wall.currentState?.focus() ?? false;

  KeyEventResult _inField(FocusNode n, KeyEvent k) {
    if (k is KeyUpEvent) return KeyEventResult.ignored;
    if (k.logicalKey == LogicalKeyboardKey.arrowDown) { Pointer.rests = true; if (!_into()) n.focusInDirection(TraversalDirection.down); return KeyEventResult.handled; }
    if (k.logicalKey == LogicalKeyboardKey.escape && field.text.isNotEmpty) { field.clear(); _typed(''); return KeyEventResult.handled; }
    return KeyEventResult.ignored;
  }

  // Letters typed anywhere on the page go into the field.
  KeyEventResult _key(FocusNode _, KeyEvent k) {
    final c = k.character;
    if (k is! KeyDownEvent || node.hasFocus || c == null || c.length != 1 || c.codeUnitAt(0) <= 32 || c.codeUnitAt(0) == 127 || HardwareKeyboard.instance.isControlPressed || HardwareKeyboard.instance.isMetaPressed) return KeyEventResult.ignored;
    node.requestFocus();
    field.value = TextEditingValue(text: '${field.text}$c', selection: TextSelection.collapsed(offset: field.text.length + 1));
    _typed(field.text);
    return KeyEventResult.handled;
  }

  // ---- the page

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), room = Room.of(context), size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), z = Sizes.of(context), f = found;
    final side = room.aside(size) && room != Room.phone, left = side ? z.left + pad.left : room.side + pad.left, right = room.side + pad.right;
    final poster = room == Room.phone ? 102.0 : z.poster, text = field.text.trim();
    final Widget body;
    // Until the first answer comes, what was there stays.
    final results = text.isNotEmpty && f != null;
    if (results) {
      body = _results(f, lib, poster, z, left, right, room == Room.phone);
    } else if (lists) {
      body = failed && count == null
        ? Align(alignment: const Alignment(0, -.5), child: Row(mainAxisSize: MainAxisSize.min, children: [Text('This could not be loaded.', style: type(17, 500, Hue.soft)), const SizedBox(width: 14), Round('reload', 'Try again', _list, named: false)]))
        : count == 0 ? Align(alignment: const Alignment(0, -.5), child: Padding(padding: const EdgeInsets.all(28), child: Text('Nothing fits this filter.', style: type(17, 500, Hue.soft))))
        : Wall(
            key: wall, count: count ?? 30, width: poster, gap: room == Room.phone ? 10 : z.gap, left: left, right: right, bottom: pad.bottom + 28, up: node.requestFocus,
            hold: (i) { if (_at(i) case final x?) options(context, x); },
            lit: (i) { final x = _at(i); if (x != null && x != lit) setState(() => lit = x); },
            cell: (i, w, c) {
              final x = count == null ? null : _at(i);
              return Press(label: x?.name ?? '', onTap: () { if (x != null) Go.title(context, x); }, hold: x == null ? null : () => options(context, x), lift: true, lit: c.lit, node: c.node, radius: 10, child: ClipRRect(borderRadius: BorderRadius.circular(10), child: x == null ? const Pulse()
                : SizedBox.expand(child: Pic(x.poster, width: w, wait: const Pulse(radius: 0), other: _named(x, w)))));
            });
    } else {
      body = _before(lib, left, right, room == Room.phone);
    }
    final shine = lit ?? (f == null ? null : [...f.movies, ...f.shows].firstOrNull) ?? pages[0]?.firstOrNull;
    return Scaffold(resizeToAvoidBottomInset: false, body: Beside(here: 'search', child: Focus(canRequestFocus: false, skipTraversal: true, onKeyEvent: _key, child: Lit(!results && !lists ? (glow?.item ?? glow?.tonight?.film ?? lib.top.firstOrNull)?.poster ?? '' : shine?.poster ?? '', strength: .55, child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Padding(padding: EdgeInsets.fromLTRB(left, side ? pad.top + 30 : max(pad.top + 6, 12), right, 0), child: size.width < 700
        ? Column(children: [_line(room, side), const SizedBox(height: 10), Row(children: [..._icons(), const Spacer(), if (lists) _button()])])
        : Row(children: [SizedBox(width: min(620, (size.width - left - right) * .56), child: _line(room, side)), const SizedBox(width: 18), ..._icons(), const Spacer(), if (lists) _button()])),
      if (lists && !results) _chosen(left, right),
      // Fingers that look through the page don't need the keys on the screen any more.
      Expanded(child: NotificationListener<ScrollStartNotification>(onNotification: (n) { if (Room.touch && n.dragDetails != null && node.hasFocus) node.unfocus(); return false; }, child: body)),
    ])))));
  }

  Widget _named(Item x, double w) => Container(color: tone(x.name), alignment: Alignment.topLeft, padding: EdgeInsets.all(w * .08), child: Text(x.name, maxLines: 5, overflow: TextOverflow.ellipsis, style: type((w * .125).clamp(13, 26).toDouble(), 700)));

  Widget _line(Room room, bool side) => Row(children: [
    if (!side) ...[Round('left', 'Back', () => Go.back(context), size: 50, inner: 22), const SizedBox(width: 10)],
    Expanded(child: Container(
      height: 50, padding: const EdgeInsets.only(left: 18, right: 5), decoration: BoxDecoration(color: const Color(0x24FFFFFF), borderRadius: BorderRadius.circular(25)),
      child: Row(children: [
        const Ic('search', size: 22), const SizedBox(width: 12),
        Expanded(child: TextField(
          controller: field, focusNode: node, autofocus: !widget.filter && !(lists && Room.touch), autocorrect: false, textInputAction: TextInputAction.search, onChanged: _typed, onSubmitted: (_) { _keep(); if (!Room.touch) _into(); }, cursorColor: Hue.lilac, style: type(18, 600),
          decoration: InputDecoration.collapsed(hintStyle: type(18, 500, Hue.soft), hintMaxLines: 1, hintText: switch (section) { 'live' => 'Channel or programme', 'movies' => 'Film, actor or director', 'shows' => 'Show or actor', _ => 'Film, show, actor or channel' }))),
        if (field.text.isNotEmpty) Round('remove', 'Clear', () { field.clear(); _typed(''); node.requestFocus(); }, size: 40, inner: 18, color: const Color(0x00000000)),
      ]))),
  ]);

  List<Widget> _icons() => [
    for (final (s, icon, name) in sections) Padding(padding: const EdgeInsets.only(right: 8), child: Named(name, child: Press(label: name, chosen: s == section, radius: 23, onTap: () => _section(s), child: AnimatedContainer(
      duration: const Duration(milliseconds: 140), width: 46, height: 46, alignment: Alignment.center, decoration: BoxDecoration(color: s == section ? Hue.here : const Color(0x00FFFFFF), shape: BoxShape.circle), child: Ic(icon, size: 22, color: s == section ? const Color(0xFFFFFFFF) : Hue.soft))))),
  ];
  Widget _button() => Round('filter', 'Filter', _filter, size: 46, inner: 22, color: (ask?.words ?? '').isEmpty ? Hue.glass : Hue.here);

  /// What the filter is set to, each with a cross, and how many titles are left.
  Widget _chosen(double left, double right) {
    final a = ask!;
    final l = <(String, Ask)>[
      if (a.kind case final g?) (g.name, a.but(kind: () => null)), if (a.app case final g?) (g.name, a.but(app: () => null)), if (a.category case final g?) (g.name, a.but(category: () => null)), if (a.language case final g?) (g.name, a.but(language: () => null)),
      if (a.quality > 0) (Ask.qualities[a.quality], a.but(quality: 0)), if (a.year > 0) (Ask.years[a.year], a.but(year: 0)), if (a.rating > 0) ('Rated ${Ask.ratings[a.rating]}', a.but(rating: 0)), if (a.sort > 0) (Ask.sorts[a.sort], a.but(sort: 0)),
    ];
    return SizedBox(height: 54, child: ListView(scrollDirection: Axis.horizontal, padding: EdgeInsets.fromLTRB(left, 14, right, 0), children: [
      Center(child: Padding(padding: const EdgeInsets.only(right: 16), child: Text(count == null ? '' : '${thousands(count!)} ${kind == Kind.movie ? 'movie' : 'show'}${count == 1 ? '' : 's'}', style: type(16, 600, Hue.soft)))),
      for (final (name, to) in l) Padding(padding: const EdgeInsets.only(right: 8), child: Press(label: 'Remove $name', radius: 20, onTap: () => _without(to), child: Container(
        padding: const EdgeInsets.only(left: 16, right: 12), decoration: BoxDecoration(color: Hue.here, borderRadius: BorderRadius.circular(20)), child: Row(children: [Text(name, style: type(15, 600)), const SizedBox(width: 8), const Ic('remove', size: 13)])))),
    ]));
  }

  /// Nothing typed yet: what was searched before, and the rows of Home under it.
  Widget _before(Library lib, double left, double right, bool phone) {
    final l = lib.searches.take(12).toList(), live = section == 'live';
    if (live && !lib.services.any((s) => s.on && s.channels > 0)) return Align(alignment: const Alignment(0, -.6), child: Padding(padding: const EdgeInsets.all(28), child: Text('No channels yet.', style: type(17, 500, Hue.soft))));
    void again(String s) { field.value = TextEditingValue(text: s, selection: TextSelection.collapsed(offset: s.length)); _typed(s); setState(() {}); }
    return SearchStart(
      key: ValueKey(live), live: live, within: Within(rows: begin, left: left, right: right, up: () { node.requestFocus(); return true; }, lit: (s) => setState(() => glow = s)),
      above: l.isEmpty ? null : Padding(padding: EdgeInsets.only(top: phone ? 14 : 20, bottom: phone ? 14 : 22), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Padding(padding: EdgeInsets.only(left: left, right: right), child: Row(children: [
          Flexible(child: Text('Searched before', maxLines: 1, overflow: TextOverflow.ellipsis, style: type(phone ? 20 : 22, 600))), const SizedBox(width: 6),
          Round('trash', 'Clear searches', () { lib.forgetSearches(); setState(() {}); }, size: 44, inner: 18, color: const Color(0x00000000)),
        ])),
        const SizedBox(height: 6),
        SingleChildScrollView(scrollDirection: Axis.horizontal, padding: EdgeInsets.only(left: left, right: right), child: Row(spacing: 8, children: [
          for (final s in l) Press(label: s, radius: 22, onTap: () => again(s), child: Container(
            constraints: const BoxConstraints(minHeight: 44, maxWidth: 260), padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8), decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(22)),
            child: Row(mainAxisSize: MainAxisSize.min, spacing: 9, children: [const Ic('clock', size: 17, color: Hue.dim), Flexible(child: Text(s, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 600)))]))),
        ])),
      ])));
  }

  Widget _results(Found f, Library lib, double poster, Sizes z, double left, double right, bool phone) {
    if (f.nothing && airings.isEmpty) return Align(alignment: const Alignment(0, -.6), child: SingleChildScrollView(padding: const EdgeInsets.all(28), child: Text('Nothing is called “$asked”.', textAlign: TextAlign.center, style: type(17, 500, Hue.soft, 24))));
    // Found by name, or by who is in it.
    final words = asked.toLowerCase().split(RegExp(r'\s+'));
    bool named(Item i) { final n = i.name.toLowerCase(); return words.any(n.contains); }
    final scale = MediaQuery.textScalerOf(context), gap = phone ? 10.0 : z.gap, station = phone ? 206.0 : (poster * 1.547).roundToDouble(), under = scale.scale(48);
    Strand titles(String name, List<Item> l) => Strand(name, count: l.length, width: poster, height: poster * 1.5 + under, lit: (i) => setState(() => lit = l[i]), hold: (i) => options(context, l[i]), play: (i) => playItem(context, l[i]), cell: (i, c) {
      final x = l[i], n = x.kind == Kind.show ? x.seasons : x.versions.length;
      return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Poster(x, width: poster, said: [if (x.year != null) '${x.year}'].join(), onTap: () { _keep(); Go.title(context, x); }, hold: () => options(context, x), lit: c.lit, node: c.node), const SizedBox(height: 8),
        ExcludeSemantics(child: Text(x.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(phone ? 13 : 15, 600, const Color(0xFFFFFFFF), phone ? 18 : 20))),
        ExcludeSemantics(child: Text([if (x.year != null) '${x.year}', if (n > 1) x.kind == Kind.show ? '$n seasons' : '$n versions'].join(', '), maxLines: 1, overflow: TextOverflow.ellipsis, style: type(phone ? 12 : 13, 500, Hue.dim, 18))),
      ]);
    });
    final all = [...f.movies, ...f.shows], people = all.where((i) => !named(i)).toList(), movies = f.movies.where(named).toList(), shows = f.shows.where(named).toList();
    final channels = f.channels.isEmpty ? null : Strand('Channels', count: f.channels.length, width: station, height: (station * 9 / 16).roundToDouble(), cell: (i, c) => StationCard(f.channels[i], width: station, onTap: () { _keep(); Go.play(context, channel: f.channels[i]); }, lit: c.lit, node: c.node));
    // The row with the best name comes first.
    final exact = channels != null && f.channels.first.name.toLowerCase() == asked.toLowerCase(), showFirst = shows.isNotEmpty && (movies.isEmpty || shows.first.name.toLowerCase() == asked.toLowerCase() && movies.first.name.toLowerCase() != asked.toLowerCase());
    final now = lib.now;
    return Strands([
      if (exact) channels, if (showFirst) titles('Shows', shows), if (movies.isNotEmpty) titles('Movies', movies), if (shows.isNotEmpty && !showFirst) titles('Shows', shows), if (channels != null && !exact) channels,
      if (people.isNotEmpty) titles('By actor, director or kind', people),
      if (airings.isNotEmpty) Strand('On now and soon', count: airings.length, width: phone ? 250 : (poster * 2.013).roundToDouble(), height: scale.scale(92), cell: (i, c) {
        final a = airings[i], p = a.programme, on = p.on(now);
        return Press(label: '${p.name}, ${a.channel.name}, ${clockSpan(p, now)}', lift: true, lit: c.lit, node: c.node, radius: 14, onTap: () { _keep(); on ? Go.play(context, channel: a.channel) : airingMenu(context, a.channel, p); }, child: Grounded(a.channel, builder: (_, g) => Container(
          width: phone ? 250 : (poster * 2.013).roundToDouble(), padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10), decoration: BoxDecoration(gradient: g.gradient, borderRadius: BorderRadius.circular(14)),
          child: Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text(p.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 700, g.ink, 22)), Text(a.channel.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(14, 500, g.ink, 20)), Text(clockSpan(p, now), maxLines: 1, style: type(14, 600, g.ink, 20)),
          ]))));
      }),
    ], key: strands, left: left, right: right, gap: gap, between: phone ? 22 : z.between, head: phone ? 20 : z.head, bottom: MediaQuery.viewInsetsOf(context).bottom + MediaQuery.paddingOf(context).bottom + 28, up: () { node.requestFocus(); return true; });
  }
}
