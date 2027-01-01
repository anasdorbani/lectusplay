import 'dart:async';

import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show Scaffold;

import '../channels.dart';
import '../data.dart';
import '../engine.dart';
import '../look.dart';
import '../parts.dart';
import '../strip.dart';
import 'care_parts.dart' show careClear, careWhite;
import 'channel_own.dart';
import 'live_guide.dart' show Guides, MarkOf;
import 'live_stage.dart';
import 'own_groups.dart' show Find;
import 'sign_in.dart' show Turning;

/// What everybody here gets for one channel: its guide or its times on a phone, and on wide windows all of it with its name, beside what plays.
class ChannelPage extends StatefulWidget {
  const ChannelPage(this.channel, {super.key, this.times = false});
  final Channel channel;
  final bool times;
  static bool whole(BuildContext context) => MediaQuery.sizeOf(context).width >= 900;
  @override
  State<ChannelPage> createState() => _ChannelPageState();
}

class _ChannelPageState extends State<ChannelPage> {
  late final Library lib = LibraryOf.read(context);
  late final OwnChannels own = ownOf(lib)!;
  ChannelSaid? said;
  int turn = -1;
  Channel get channel => said?.channel ?? widget.channel;

  void _deck() { if (mounted) setState(() {}); }
  @override
  void initState() { super.initState(); deck.addListener(_deck); }
  @override
  void dispose() { deck.removeListener(_deck); super.dispose(); }
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    LibraryOf.of(context);
    if (own.channelTurn != turn) { turn = own.channelTurn; _load(); }
  }
  Future<void> _load() async { try { final s = await own.said(widget.channel.id); if (mounted && s != null) setState(() => said = s); } catch (_) {} }

  Future<void> _say({String? name, String? guide, int? shift}) async { await did(context, own.say(widget.channel.id, name: name, guide: guide, shift: shift, gain: said?.gain ?? 0, past: said?.past ?? 0)); }

  @override
  Widget build(BuildContext context) {
    final size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), side = Room.of(context).aside(size), s = said, plays = deck.playing?.channel?.id == widget.channel.id;
    final whole = ChannelPage.whole(context), aside = !whole && size.width > size.height, left = pad.left + (side ? 104.0 : 20);
    Widget back() => Round('left', 'Back', () => Navigator.of(context).maybePop(), size: 44, color: plays && !whole && !aside ? Hue.shade : Hue.glass);
    Widget title(String text, double size) => Row(children: [Flexible(child: Semantics(header: true, child: Text(text, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(size, 700, careWhite, size * 1.2, -.4)))), const SizedBox(width: 14), house]);
    Widget name(String text) => Semantics(header: true, child: Text(text, style: type(19, 700)));
    Widget picture(Melt melt) => StagePicture(channel: widget.channel, melt: melt, edges: 1);
    final guide = s == null ? const SizedBox.shrink() : GuideList(channel, s, (g) => _say(name: s.name, guide: g, shift: s.shift), head: whole ? name('Guide') : title('Guide for ${channel.name}', aside ? 20 : 26));
    final times = s == null ? const SizedBox.shrink() : TimesList(channel, s, (n) => _say(name: s.name, guide: s.guide, shift: n == 0 ? null : n), wide: whole, low: aside);
    final Widget page;
    if (aside) {
      // A phone on its side: the picture at the right.
      final half = size.width * .5;
      page = Stack(children: [
        if (plays) Positioned(left: half, right: 0, top: 0, height: (size.width - half) * 9 / 16, child: picture(const Melt(left: .3, bottom: .4))),
        Positioned(left: left - 14, top: pad.top + 10, bottom: 0, width: half - left + 34, child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Padding(padding: const EdgeInsets.only(left: 14), child: Row(children: [back(), if (widget.times) ...[const SizedBox(width: 16), Expanded(child: title('Times for ${channel.name}', 20))]])),
          Expanded(child: widget.times ? times : guide),
        ])),
      ]);
    } else if (!whole) {
      final high = plays ? size.width * 9 / 16 : 0.0;
      page = Stack(children: [
        if (plays) Positioned(left: 0, right: 0, top: pad.top, height: high, child: picture(const Melt(top: .08, bottom: .4))),
        if (plays) Positioned.fill(child: Glow(Hue.purple, Offset(size.width / 2, pad.top + high), Size(size.width * .9, high * 1.1))),
        Positioned.fill(top: pad.top + 12, child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Padding(padding: EdgeInsets.only(left: left), child: Align(alignment: Alignment.centerLeft, child: back())), SizedBox(height: plays ? high - 56 : 14),
          if (widget.times) Padding(padding: EdgeInsets.fromLTRB(left, 0, 20, 6), child: title('Times for ${channel.name}', 26)),
          Expanded(child: Padding(padding: EdgeInsets.only(left: left - 14, right: 6), child: widget.times ? times : guide)),
        ])),
      ]);
    } else {
      final half = size.width * .47, w = size.width - half, high = (w * 9 / 16).clamp(0, size.height * .5).toDouble();
      page = Stack(children: [
        if (plays) Positioned(left: half, top: 0, width: w, height: high, child: picture(const Melt(left: .3, bottom: .42))),
        Positioned.fill(child: Glow(Hue.purple, Offset(half + w * .3, high), Size(w, high * 1.3))),
        Positioned(left: left - 14, top: pad.top + 40, bottom: 0, width: half - left + 14, child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Padding(padding: const EdgeInsets.only(left: 14), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [Align(alignment: Alignment.centerLeft, child: back()), const SizedBox(height: 24), title(channel.name, 40), const SizedBox(height: 26),
          Text('Name', style: type(15, 600, Hue.soft)), const SizedBox(height: 8),
          Press(label: 'Name, ${channel.name}', onTap: () => anotherName(context, lib, channel), radius: 16, child: Container(height: 54, padding: const EdgeInsets.symmetric(horizontal: 18), decoration: BoxDecoration(color: const Color(0x14FFFFFF), borderRadius: BorderRadius.circular(16)),
            child: Row(children: [Expanded(child: Text(channel.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600))), const Ic('pencil', size: 20, color: Hue.soft)])))])),
          const SizedBox(height: 20), Expanded(child: guide),
        ])),
        Positioned(left: half + 46, right: 40 + pad.right, top: plays ? high + 6 : pad.top + 108, bottom: 0, child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [Padding(padding: const EdgeInsets.only(left: 14), child: name('Times')), const SizedBox(height: 10), Expanded(child: times)])),
      ]);
    }
    return Scaffold(body: side ? Beside(here: 'tv', child: page) : page);
  }
}

/// The guides there are for a channel, the likeliest first, each with what it says is on now. That way one sees which one fits the picture.
class GuideList extends StatefulWidget {
  const GuideList(this.channel, this.said, this.onChoose, {super.key, required this.head});
  final Channel channel;
  final ChannelSaid said;

  /// '' is none, null as the service says.
  final ValueChanged<String?> onChoose;
  final Widget head;
  @override
  State<GuideList> createState() => _GuideListState();
}

class _GuideListState extends State<GuideList> {
  late final Library lib = LibraryOf.read(context);
  late final OwnChannels own = ownOf(lib)!;
  final field = TextEditingController(), typing = FocusNode();
  bool searching = false, looking = true;
  List<({String id, String name})> all = const [];
  final now = <String, String>{};
  Timer? wait;
  int turn = 0;

  @override
  void initState() { super.initState(); _find(); }
  @override
  void dispose() { wait?.cancel(); turn++; field.dispose(); typing.dispose(); super.dispose(); }

  /// What is here already at once, then all that the service has.
  Future<void> _find() async {
    final mine = ++turn, words = field.text.trim();
    setState(() => looking = true);
    for (final far in const [false, true]) {
      List<({String id, String name})>? l;
      try { l = await own.guidesFor(widget.channel.id, words, far: far); } catch (_) { /* what was here stays */ }
      if (!mounted || mine != turn) return;
      if (l != null) { setState(() => all = l!); await _say(mine); }
      if (!mounted || mine != turn) return;
    }
    final few = [for (final g in all.take(12)) g.id];
    try { await own.readGuides(widget.channel.id, few); } catch (_) {}
    if (!mounted || mine != turn) return;
    await _say(mine);
    if (mounted && mine == turn) setState(() => looking = false);
  }
  Future<void> _say(int mine) async {
    for (final g in all.take(40)) {
      try {
        final p = (await own.guideSays(widget.channel.id, g.id)).where((p) => p.on(lib.now)).firstOrNull;
        if (p != null) now[g.id] = p.name;
      } catch (_) {}
      if (mine != turn) return;
    }
    if (mounted) setState(() {});
  }

  void _typed() { wait?.cancel(); wait = Timer(const Duration(milliseconds: 250), _find); setState(() {}); }

  Widget _row(String label, bool on, VoidCallback tap, Widget lead, String name, String under) => Press(label: label, chosen: on, onTap: tap, radius: 18, child: Container(
    height: 68, padding: const EdgeInsets.symmetric(horizontal: 14), decoration: BoxDecoration(color: on ? Hue.here : null, borderRadius: BorderRadius.circular(18)),
    child: Row(children: [SizedBox(width: 44, child: Center(child: lead)), const SizedBox(width: 16), Expanded(child: Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600, careWhite, 22)), if (under.isNotEmpty) Text(under, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 500, on ? const Color(0xE6FFFFFF) : Hue.soft, 20))])),
      if (on) const Padding(padding: EdgeInsets.only(left: 12), child: Ic('check', size: 20))])));

  @override
  Widget build(BuildContext context) {
    final s = widget.said, rows = [
      for (final g in all) _row([g.name, ?now[g.id]].join(', '), g.id == s.guide, () => widget.onChoose(g.id), MarkOf(Channel(id: 'guide ${g.id}', name: g.name, color: widget.channel.color), size: 44), g.name, now[g.id] ?? ''),
      if (looking) const SizedBox(height: 60, child: Center(child: Turning()))
      else if (all.isEmpty) Padding(padding: const EdgeInsets.all(14), child: Text(field.text.trim().isEmpty ? 'The service has no guide.' : 'No guide is called that.', style: type(16, 500, Hue.soft))),
      if (field.text.trim().isEmpty) ...[
        _row('No guide', s.guide == '', () => widget.onChoose(''), const Ic('unplug', size: 24, color: Hue.soft), 'No guide', ''),
        if (s.guide != null) _row('As the service says', false, () => widget.onChoose(null), const Ic('restart', size: 22, color: Hue.soft), 'As the service says', ''),
      ],
    ];
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Padding(padding: const EdgeInsets.symmetric(horizontal: 14), child: Row(children: [
        Expanded(child: widget.head), Round('search', searching ? 'Close the search' : 'Search a guide', () { setState(() => searching = !searching); if (searching) { typing.requestFocus(); } else if (field.text.isNotEmpty) { field.clear(); _find(); } }, color: searching ? Hue.purple : Hue.glass, inner: 20)])),
      if (searching) Padding(padding: const EdgeInsets.fromLTRB(4, 12, 4, 0), child: Find(field, 'Search a guide', _typed, focus: typing)),
      const SizedBox(height: 10),
      Expanded(child: ListView(padding: EdgeInsets.only(bottom: 24 + MediaQuery.paddingOf(context).bottom), children: rows)),
    ]);
  }
}

/// The programmes of a channel, which are moved by half an hour until what is on fits the picture.
class TimesList extends StatefulWidget {
  const TimesList(this.channel, this.said, this.onMove, {super.key, required this.wide, this.low = false});
  final Channel channel;
  final ChannelSaid said;
  final ValueChanged<int> onMove;

  /// Room for more beside each other, and little height.
  final bool wide, low;
  @override
  State<TimesList> createState() => _TimesListState();
}

class _TimesListState extends State<TimesList> {
  late final guides = Guides(LibraryOf.read(context));
  late int shift = widget.said.shift ?? 0;

  /// The programmes as they came, and how far they were moved then.
  List<Programme>? l;
  int by = 0;
  Timer? wait;
  static const most = 12 * 60;

  @override
  void initState() { super.initState(); _load(); }
  @override
  void didUpdateWidget(TimesList old) {
    super.didUpdateWidget(old);
    if (old.said == widget.said) return;
    if (wait == null) shift = widget.said.shift ?? 0;
    _load();
  }
  @override
  void dispose() { if (wait != null) { wait!.cancel(); widget.onMove(shift); } super.dispose(); }

  Future<void> _load() async {
    final now = widget.said.shift ?? 0;
    try { final g = [...await guides.lib.guide(widget.channel)]..sort((a, b) => a.start.compareTo(b.start)); if (mounted) setState(() { l = g; by = now; }); } catch (_) { if (mounted) setState(() => l = const []); }
  }

  void _to(int n) {
    setState(() => shift = n.clamp(-most, most));
    wait?.cancel();
    wait = Timer(const Duration(milliseconds: 600), () { wait = null; widget.onMove(shift); });
  }

  @override
  Widget build(BuildContext context) {
    final now = guides.lib.now, all = [for (final p in l ?? const <Programme>[]) Programme(p.name, p.start.add(Duration(minutes: shift - by)), p.end.add(Duration(minutes: shift - by)))], i = all.indexWhere((p) => p.on(now)), from = i < 1 ? 0 : i - 1;
    final reset = Press(label: 'As the guide says', onTap: shift == 0 ? null : () => _to(0), radius: 26, child: AnimatedOpacity(opacity: shift == 0 ? .4 : 1, duration: const Duration(milliseconds: 150), child: Container(
      height: 52, padding: const EdgeInsets.symmetric(horizontal: 22), alignment: widget.wide ? null : Alignment.center, decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(26)),
      child: widget.wide ? Center(widthFactor: 1, child: Text('As the guide says', style: type(16, 600))) : Text('As the guide says', style: type(17, 600)))));
    final arrows = Row(mainAxisSize: widget.wide ? MainAxisSize.min : MainAxisSize.max, children: [
      Round('left', 'Half an hour earlier', shift <= -most ? null : () => _to(shift - 30), size: widget.low ? 44 : 54, inner: 22),
      _middle(Semantics(liveRegion: true, child: Text(shift == 0 ? 'On time' : shiftWords(shift), textAlign: TextAlign.center, style: type(20, 700)))),
      Round('right', 'Half an hour later', shift >= most ? null : () => _to(shift + 30), size: widget.low ? 44 : 54, inner: 22),
      if (widget.wide) ...[const SizedBox(width: 22), reset],
    ]);
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Padding(padding: EdgeInsets.fromLTRB(14, 8, 14, widget.low ? 6 : 16), child: widget.wide ? FittedBox(fit: BoxFit.scaleDown, alignment: Alignment.centerLeft, child: arrows) : arrows),
      Expanded(child: l == null ? const SizedBox.shrink() : all.isEmpty ? Padding(padding: const EdgeInsets.all(14), child: Text('This channel has no programme times.', style: type(16, 500, Hue.soft))) : ListView(padding: const EdgeInsets.only(bottom: 20), children: [
        for (final p in all.skip(from).take(24)) MergeSemantics(child: Container(
          constraints: const BoxConstraints(minHeight: 54), padding: const EdgeInsets.symmetric(horizontal: 14), decoration: BoxDecoration(color: p.on(now) ? const Color(0x21FFFFFF) : careClear, borderRadius: BorderRadius.circular(16)),
          child: Row(children: [
            SizedBox(width: 74, child: Text(clock(p.start), style: type(16, 600, p.end.isAfter(now) ? careWhite : Hue.soft).copyWith(fontFeatures: const [FontFeature.tabularFigures()]))),
            Expanded(child: Text(p.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600, p.end.isAfter(now) ? careWhite : Hue.dim))),
            if (p.on(now)) Padding(padding: const EdgeInsets.only(left: 12), child: Text('Now', style: type(15, 600, Hue.lilac))),
          ]))),
      ])),
      if (!widget.wide && (!widget.low || shift != 0)) Padding(padding: EdgeInsets.fromLTRB(14, 6, 14, (widget.low ? 6 : 16) + MediaQuery.paddingOf(context).bottom), child: reset),
    ]);
  }
  Widget _middle(Widget w) => widget.wide ? SizedBox(width: 200, child: w) : Expanded(child: w);
}
