import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../data.dart';
import '../look.dart';
import '../parts.dart';
import 'player_panel.dart';
import 'live_groups.dart' show channelsIn, groupsInOrder;

/// Rises from the bottom while watching: the episodes of a season, titles like this one, or the channels of a group.
class PlayerStrip extends StatefulWidget {
  const PlayerStrip({super.key, required this.playing, required this.side, required this.onPick, this.similar = false, this.down = false, this.group, this.onGroup});
  final Playing playing;
  final double side;
  final bool similar;

  /// Part of a page that scrolls: one below the other, the picture at the left.
  final bool down;

  /// The channels chosen here last; null for all of them.
  final String? group;
  final ValueChanged<String?>? onGroup;
  final Future<void> Function({Item? item, Episode? episode, Channel? channel}) onPick;
  @override
  State<PlayerStrip> createState() => _PlayerStripState();
}

typedef _Card = ({String id, String name, String note, String story, double part, bool on, Widget Function(double) picture, VoidCallback tap});

class _PlayerStripState extends State<PlayerStrip> with SingleTickerProviderStateMixin {
  late final _rise = AnimationController(vsync: this, duration: const Duration(milliseconds: 260))..forward();
  late final Library lib = LibraryOf.read(context);
  late int season = widget.playing.episode?.season ?? 1;
  late String? group = widget.group;
  List<_Card>? cards;
  bool failed = false;
  int turn = 0;
  ScrollController? _scroll;

  Playing get p => widget.playing;
  bool get posters => widget.similar || !p.live && p.episode == null;
  bool get small => MediaQuery.sizeOf(context).shortestSide < 600;
  double get wide => posters ? (small ? 96 : 136) : small ? 190 : 264;
  double get high => posters ? wide * 1.5 : wide * 9 / 16;

  @override
  void didChangeDependencies() { super.didChangeDependencies(); if (_scroll == null) _load(); }
  @override
  void dispose() { _rise.dispose(); _scroll?.dispose(); super.dispose(); }

  @override
  void didUpdateWidget(PlayerStrip old) {
    super.didUpdateWidget(old);
    if (identical(old.playing, p)) return;
    if (p.episode case final e? when e.season != season) { season = e.season; cards = null; }
    _load();
  }

  Future<void> _load() async {
    final mine = ++turn;
    _scroll ??= ScrollController();
    var found = <_Card>[], bad = false;
    try {
      if (posters) {
        found = [for (final i in await lib.similar(p.item!)) (id: i.id, name: i.name, note: [if (i.year != null) '${i.year}', if (i.rating != null) '${i.rating}'].join(', '), story: i.plot, part: 0, on: false, picture: (w) => Pic(i.poster, width: w), tap: () => widget.onPick(item: i))];
      } else if (p.live) {
        found = [for (final c in await channelsIn(lib, group)) (id: c.id, name: c.name, note: '', story: '', part: 0, on: c.id == p.channel?.id, picture: (w) => ColoredBox(color: Color(c.color), child: Center(child: ChannelMark(c, size: w * .3))), tap: () => widget.onPick(channel: c))];
      } else {
        found = [for (final e in await lib.episodes(p.item!, season)) (id: e.id, name: '${e.number}. ${e.name}', note: [if (e.date != null) day(e.date!), if (e.minutes != null) spell(e.minutes!)].join(', '), story: clear(e), part: e.part, on: e.season == p.episode!.season && e.number == p.episode!.number, picture: (w) => Pic(e.picture, width: w, trim: true), tap: () => widget.onPick(item: p.item, episode: e))];
      }
    } catch (_) { bad = true; }
    if (!mounted || mine != turn) return;
    final i = found.indexWhere((c) => c.on), step = wide + 16, room = MediaQuery.sizeOf(context).width - widget.side * 2, old = _scroll;
    setState(() { cards = found; failed = bad; _scroll = ScrollController(initialScrollOffset: i < 0 || (i + 1) * step < room ? 0 : math.min((i - .5) * step, math.max(0, found.length * step - room))); });
    WidgetsBinding.instance.addPostFrameCallback((_) => old?.dispose());
  }

  Future<void> _seasons() async {
    final s = await panel<int>(context, label: 'Seasons', build: (c) => PanelList(p.item!.name, [for (var i = 1; i <= p.item!.seasons; i++) Choice('Season $i', i == season, () => Navigator.pop(c, i))]));
    if (s != null && s != season && mounted) { setState(() { season = s; cards = null; }); _load(); }
  }

  Future<void> _groups() async {
    final g = await panel<String>(context, label: 'Groups', build: (c) => PanelList('Channels', [
      Choice('All channels', group == null, () => Navigator.pop(c, '')),
      for (final g in groupsInOrder(lib)) Choice(g, g == group, () => Navigator.pop(c, g)),
    ]));
    if (g == null || !mounted) return;
    setState(() { group = g.isEmpty ? null : g; cards = null; });
    widget.onGroup?.call(group);
    _load();
  }

  @override
  Widget build(BuildContext context) {
    final many = !posters && (p.live ? lib.groups('live').isNotEmpty : (p.item?.seasons ?? 0) > 1), words = posters ? 'More like this' : p.live ? group ?? 'All channels' : 'Season $season';
    final title = SizedBox(height: 44, child: Row(mainAxisSize: MainAxisSize.min, children: [Text(words, style: type(small ? 18 : 22, 700)), if (many) const Padding(padding: EdgeInsets.only(left: 8), child: Ic('down', size: 20))]));
    final scale = MediaQuery.textScalerOf(context).scale(15) / 15, l = cards;
    if (widget.down) {
      return SliverPadding(padding: EdgeInsets.symmetric(horizontal: widget.side), sliver: SliverMainAxisGroup(slivers: [
        SliverToBoxAdapter(child: Align(alignment: Alignment.centerLeft, child: many ? Press(label: '$words, choose another', onTap: p.live ? _groups : _seasons, child: title) : Semantics(header: true, child: title))),
        if (l != null && l.isEmpty) SliverToBoxAdapter(child: Text(failed ? 'Your TV service did not answer. Try again.' : 'Nothing here.', style: type(16, 500, Hue.soft)))
        else SliverList.builder(itemCount: l?.length ?? 0, itemBuilder: (_, i) => _row(l![i])),
      ]));
    }
    return SlideTransition(position: Tween(begin: const Offset(0, .35), end: Offset.zero).animate(CurvedAnimation(parent: _rise, curve: Curves.easeOutCubic)), child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
      Padding(padding: EdgeInsets.only(left: widget.side), child: many ? Press(label: '$words, choose another', onTap: p.live ? _groups : _seasons, child: title) : Semantics(header: true, child: title)),
      const SizedBox(height: 8),
      SizedBox(height: high + 8 + 42 * scale, child: l == null ? null : l.isEmpty
        ? Padding(padding: EdgeInsets.symmetric(horizontal: widget.side), child: Text(failed ? 'Your TV service did not answer. Try again.' : 'Nothing here.', style: type(16, 500, Hue.soft)))
        : ListView.builder(
            key: ObjectKey(_scroll), controller: _scroll, scrollDirection: Axis.horizontal, clipBehavior: Clip.none, padding: EdgeInsets.symmetric(horizontal: widget.side), itemExtent: wide + 16, itemCount: l.length,
            itemBuilder: (_, i) => Align(alignment: Alignment.topLeft, child: _card(l[i], l.indexWhere((c) => c.on) < 0 ? i == 0 : l[i].on)))),
    ]));
  }

  Widget _row(_Card c) => Press(
    label: [c.name, if (c.note.isNotEmpty) c.note, if (c.part >= 1) 'watched'].join(', '), chosen: c.on, onTap: c.tap, radius: 12,
    child: Padding(padding: const EdgeInsets.symmetric(vertical: 6), child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Container(width: posters ? 76 : 148, height: posters ? 114 : 83, clipBehavior: Clip.antiAlias, decoration: BoxDecoration(borderRadius: BorderRadius.circular(10)), child: Stack(fit: StackFit.expand, children: [
        c.picture(posters ? 76 : 148),
        if (c.on) const ColoredBox(color: Color(0x80000000), child: Center(child: Ic('play', size: 24))),
        if (c.part > 0) Align(alignment: Alignment.bottomCenter, child: Padding(padding: const EdgeInsets.fromLTRB(7, 0, 7, 7), child: Far(c.part))),
      ])),
      const SizedBox(width: 12),
      Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(c.name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(15, 600, c.on ? Hue.lilac : const Color(0xFFFFFFFF), 20)),
        if (c.on || c.note.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 2), child: Text(c.on ? 'Playing now' : c.note, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(13, 500, Hue.soft, 18))),
        if (c.story.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 2), child: Text(c.story, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(13, 500, Hue.dim, 18))),
      ])),
    ])));

  Widget _card(_Card c, bool first) => Focus(
    canRequestFocus: false, skipTraversal: true,
    onKeyEvent: (_, k) {
      final way = k.logicalKey == LogicalKeyboardKey.arrowRight ? TraversalDirection.right : k.logicalKey == LogicalKeyboardKey.arrowLeft ? TraversalDirection.left : null;
      if (way == null || k is KeyUpEvent) return KeyEventResult.ignored;
      FocusManager.instance.primaryFocus?.focusInDirection(way);
      return KeyEventResult.handled;
    },
    child: Press(
      label: [c.name, if (c.note.isNotEmpty) c.note, if (c.part >= 1) 'watched'].join(', '), chosen: c.on, onTap: c.tap, radius: 12, autofocus: first,
      child: SizedBox(width: wide, child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Container(
          width: wide, height: high, clipBehavior: Clip.antiAlias, decoration: BoxDecoration(borderRadius: BorderRadius.circular(posters ? 10 : 12)),
          foregroundDecoration: c.on ? BoxDecoration(borderRadius: BorderRadius.circular(posters ? 10 : 12), border: Border.all(color: const Color(0xFFFFFFFF), width: 3)) : null,
          child: Stack(fit: StackFit.expand, children: [
            c.picture(wide),
            if (c.on && !p.live) const ColoredBox(color: Color(0x66000000), child: Center(child: Ic('play', size: 30)))
            else if (c.part >= 1) const Align(alignment: Alignment.topRight, child: Padding(padding: EdgeInsets.all(8), child: DecoratedBox(decoration: BoxDecoration(color: Color(0xB3000000), shape: BoxShape.circle), child: Padding(padding: EdgeInsets.all(5), child: Ic('check', size: 14))))),
            if (c.part > 0 && c.part < 1) Align(alignment: Alignment.bottomCenter, child: Padding(padding: const EdgeInsets.fromLTRB(10, 0, 10, 10), child: Far(c.part))),
          ])),
        const SizedBox(height: 6),
        Text(c.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 600, const Color(0xFFFFFFFF), 19)),
        if (c.note.isNotEmpty) Text(c.note, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(13, 500, Hue.soft, 17)),
      ]))));
}
