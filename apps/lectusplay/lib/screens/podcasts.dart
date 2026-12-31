import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../aloud.dart';
import '../casts.dart';
import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../shelf.dart';
import '../sound.dart';
import 'depth_head.dart' show Frame;
import 'devices.dart' show homeOf;
import 'library.dart' show Choice, choose;
import 'listen.dart';
import 'music_home.dart' show barSpace2;
import 'music_parts.dart' show Cover, Named2;
import 'podcast.dart';
import 'podcast_follow.dart';
import 'rows.dart';
import 'yours.dart' show Above;

/// "28 Dec, 42 min", or how much is left.
String underOf(CastEpisode e, DateTime now) => [dateOf(e.date, now), e.begun ? leftOf(e.length - e.at) : e.length > Duration.zero ? spell((e.length.inSeconds / 60).ceil()) : ''].where((s) => s.isNotEmpty).join(', ');

/// One episode in a list: a press opens what it is about, the sign at the end plays it.
class EpisodeRow extends StatelessWidget {
  const EpisodeRow(this.episode, this.home, {super.key, required this.onTap, this.cover = false, this.kept = false});
  final CastEpisode episode;
  final AtHome home;
  final VoidCallback onTap;

  /// With the cover and the name of its podcast.
  final bool cover, kept;
  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: Listenable.merge([aloud, sound]), builder: (context, _) {
    final e = episode, on = aloud.tale?.id == e.id && (aloud.on || aloud.fetching), now = LibraryOf.read(context).now, under = [if (cover) e.podcast, underOf(e, now)].where((s) => s.isNotEmpty).join(', ');
    return Row(children: [
      Expanded(child: Press(label: [e.name, under, if (e.done) 'heard', if (kept) 'kept'].join(', '), onTap: onTap, radius: 14, space: 4, child: Padding(padding: const EdgeInsets.symmetric(vertical: 11), child: Row(children: [
        if (cover) ...[Cover(e.cover, 54, name: e.podcast, radius: 9, icon: 'mic'), const SizedBox(width: 16)],
        Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(e.name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(17, 600, on ? Hue.lilac : e.done ? Hue.soft : const Color(0xFFFFFFFF), 23)), const SizedBox(height: 3),
          Row(children: [if (e.done) const Padding(padding: EdgeInsets.only(right: 7), child: Ic('check', size: 15, color: Hue.dim)), if (kept) const Padding(padding: EdgeInsets.only(right: 7), child: Ic('heart_full', size: 14, color: Hue.dim)), Flexible(child: Text(under, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 500, Hue.soft)))]),
          if (e.begun) Padding(padding: const EdgeInsets.only(top: 9), child: SizedBox(width: 150, child: Far(e.part))),
        ])),
      ])))),
      const SizedBox(width: 10),
      Round(on && aloud.playing ? 'pause' : 'play', '${on && aloud.playing ? 'Pause' : 'Play'} ${e.name}', () { if (on) { aloud.toggle(); } else { unawaited(hear(context, home, Tale.cast(e))); } }, size: 46, inner: 18, named: false),
    ]);
  });
}

/// Podcasts: what somebody is in, the new episodes, those they keep, and all podcasts.
class PodcastsPage extends StatefulWidget {
  const PodcastsPage({super.key, required this.above, this.up});
  final Above above;
  final bool Function()? up;
  @override
  State<PodcastsPage> createState() => _PodcastsPageState();
}

class _PodcastsPageState extends State<PodcastsPage> {
  late final home = atHome(LibraryOf.read(context), homeOf(LibraryOf.read(context)));
  List<CastEpisode> going = const [], fresh = const [], kept = const [];
  List<Podcast>? all;
  Object? wrong;

  @override
  void initState() { super.initState(); _load(); }
  Future<void> _load() async {
    try {
      final l = await home.podcasts(), g = await home.hearing(), f = (await home.episodes(count: 60)).$1, k = await home.keptEpisodes();
      if (mounted) setState(() { all = l; going = g; fresh = f.where((e) => !e.done && !e.begun).take(30).toList(); kept = k; wrong = null; });
    } catch (e) { if (mounted && all == null) setState(() => wrong = e); }
  }
  Future<void> _to(Widget page) async { await Go.to(context, page); if (mounted) await _load(); }
  Future<void> _follow() async { if (await followOne(context, home) && mounted) await _load(); }

  @override
  Widget build(BuildContext context) {
    final p = Frame(context), l = all, w = p.phone ? 142.0 : (180 * p.k).roundToDouble(), text = p.phone ? 15.0 : 16.0, side = p.phone ? 44.0 : 46.0, lib = LibraryOf.of(context);
    final above = widget.above([if (lib.me.admin) Round('plus', 'Follow a podcast', _follow, size: side, inner: side * .5)]);
    if (wrong != null && l == null) return Column(children: [above, const SizedBox(height: 60), Text(whyNot(wrong!), textAlign: TextAlign.center, style: type(17, 500, Hue.soft, 24)), const SizedBox(height: 18), MainButton('Try again', _load, icon: 'sync')]);
    if (l != null && l.isEmpty) {
      return Column(children: [above, Expanded(child: Center(child: SingleChildScrollView(padding: EdgeInsets.symmetric(horizontal: p.left), child: Column(spacing: 18, children: [const Ic('mic', size: 44, color: Hue.dim), Text('No podcast is followed yet.', textAlign: TextAlign.center, style: type(17, 500, Hue.soft, 24)), if (lib.me.admin) MainButton('Follow a podcast', _follow, icon: 'plus')]))))]);
    }
    final high = Named2.high(w, text) * MediaQuery.textScalerOf(context).scale(1).clamp(1, 1.35);
    Strand row(String name, List<CastEpisode> l, {bool on = false}) => Strand(name, count: l.length, width: w, height: high + (on ? 15 : 0), cell: (i, c) {
      final e = l[i];
      return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Named2(e.name, on ? leftOf(e.length - e.at) : '${dateOf(e.date, lib.now)}, ${e.podcast}', Cover(e.cover, w, name: e.podcast, icon: 'mic'), width: w, text: text, node: c.node, lit: c.lit, hold: () => _hold(e), onTap: () => on ? unawaited(hear(context, home, Tale.cast(e)).then((_) { if (mounted) _load(); })) : _to(EpisodeScreen(e))),
        if (on) Padding(padding: const EdgeInsets.only(top: 8), child: SizedBox(width: w, child: Far(e.part))),
      ]);
    });
    return Strands([
      if (going.isNotEmpty) row('Continue', going, on: true),
      if (fresh.isNotEmpty) row('New episodes', fresh),
      if (kept.isNotEmpty) row('Kept', kept),
      Strand('Podcasts', count: l?.length ?? 0, soon: l == null ? 5 : 0, width: w, height: high, cell: (i, c) => Named2(l![i].name, l[i].by, Cover(l[i].cover, w, name: l[i].name, icon: 'mic'), width: w, text: text, node: c.node, lit: c.lit, onTap: () => _to(PodcastScreen(l[i])))),
    ], left: p.left, right: p.right, gap: p.phone ? 14 : 20, between: p.phone ? 26 : 36 * p.k, head: p.head, bottom: barSpace2(context), above: above, up: widget.up);
  }

  Future<void> _hold(CastEpisode e) async {
    final n = await choose(context, title: e.name, text: e.podcast, choices: const [Choice('Play', icon: 'play'), Choice('What it is about', icon: 'info'), Choice('Heard', icon: 'check')]);
    if (n == null || !mounted) return;
    switch (n) { case 0: unawaited(hear(context, home, Tale.cast(e))); case 1: await _to(EpisodeScreen(e)); default: try { await home.heard(e.id, true); } catch (x) { if (mounted) say(context, whyNot(x)); } if (mounted) await _load(); }
  }
}
