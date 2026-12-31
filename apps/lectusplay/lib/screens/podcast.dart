import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../aloud.dart';
import '../casts.dart';
import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../shelf.dart';
import 'depth_head.dart' show BigName, Frame;
import 'devices.dart' show homeOf;
import 'library.dart' show Choice, choose;
import 'listen.dart';
import 'music_album.dart' show MusicPageFrame;
import 'music_parts.dart' show Cover, tried;
import 'podcast_follow.dart';
import 'podcasts.dart';
import 'whole.dart' show saveIt;

/// The head of a podcast and of an episode: the cover, the names and the buttons; under each other on an upright phone.
Widget _head(Frame p, String cover, String name, String by, String under, {required String tone, required List<Widget> buttons, required List<Widget> small, Widget? line}) {
  final tall = p.tall, size = tall ? (p.size.width * .5).clamp(150, 300).toDouble() : p.flat ? 150.0 : (260 * p.k).roundToDouble();
  final words = [
    Semantics(header: true, child: tall ? Text(name, textAlign: TextAlign.center, maxLines: 4, overflow: TextOverflow.ellipsis, style: type(name.length > 30 ? 23 : 28, 700, const Color(0xFFFFFFFF), name.length > 30 ? 29 : 34, -.4)) : BigName(name, size: p.flat ? 27 : p.z.name * .86, lines: 3)),
    const SizedBox(height: 8),
    if (by.isNotEmpty) Text(by, textAlign: tall ? TextAlign.center : null, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(tall ? 17 : p.words, 600)),
    if (under.isNotEmpty) Text(under, textAlign: tall ? TextAlign.center : null, style: type(tall ? 15 : p.words * .92, 500, Hue.soft)),
    if (line != null) Padding(padding: const EdgeInsets.only(top: 12), child: SizedBox(width: 220, child: line)),
  ];
  return Padding(padding: EdgeInsets.only(left: p.left, right: p.right), child: tall
    ? Column(children: [Cover(cover, size, name: tone, icon: 'mic', radius: 14), const SizedBox(height: 20), ...words, if (buttons.isNotEmpty) ...[const SizedBox(height: 18), Row(mainAxisAlignment: MainAxisAlignment.center, spacing: 12, children: [for (final b in buttons) Flexible(child: ConstrainedBox(constraints: const BoxConstraints(minWidth: 150), child: b))])]])
    : Row(crossAxisAlignment: CrossAxisAlignment.start, children: [Cover(cover, size, name: tone, icon: 'mic', radius: 14), SizedBox(width: p.flat ? 28 : 48 * p.k),
        Expanded(child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 720), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [...words, const SizedBox(height: 20), Wrap(spacing: 12, runSpacing: 12, children: [...buttons, ...small])])))]));
}
Widget _bar(Frame p, BuildContext context, List<Widget> small) => p.side ? const SizedBox.shrink() : Padding(padding: EdgeInsets.fromLTRB(p.left, 0, p.right, 12), child: Row(spacing: 10, children: [Round('left', 'Back', () => Go.back(context)), const Spacer(), if (p.tall) ...small]));

/// One podcast and its episodes, the newest first or the oldest.
class PodcastScreen extends StatefulWidget {
  const PodcastScreen(this.podcast, {super.key});
  final Podcast podcast;
  @override
  State<PodcastScreen> createState() => _PodcastScreenState();
}

class _PodcastScreenState extends State<PodcastScreen> {
  late final home = atHome(LibraryOf.read(context), homeOf(LibraryOf.read(context)));
  late Podcast podcast = widget.podcast;
  late bool oldest = LibraryOf.read(context).choice('casts', '').split(' ').contains(podcast.id);
  var all = <CastEpisode>[];
  var kept = <String>{};
  int count = -1, _turn = 0;
  bool busy = false, whole = false;
  Object? wrong;

  @override
  void initState() { super.initState(); _about(); _more(); }
  Future<void> _about() async {
    try { final p = await home.podcast(podcast.id); if (mounted) setState(() => podcast = p); } catch (_) { /* what the page before knew stays */ }
    try { final k = await home.keptEpisodes(); if (mounted) setState(() => kept = {for (final e in k) e.id}); } catch (_) { /* then no sign is shown */ }
  }
  Future<void> _more({bool anew = false}) async {
    if (!anew && (busy || count >= 0 && all.length >= count)) return;
    final mine = anew ? ++_turn : _turn;
    busy = true;
    try {
      final (l, n) = await home.episodes(of: podcast.id, from: anew ? 0 : all.length, count: anew ? all.length.clamp(100, 500) : 100, oldest: oldest);
      if (mounted && mine == _turn) setState(() { all = anew ? l : [...all, ...l]; count = l.isEmpty ? all.length : n; wrong = null; });
    } catch (e) { if (mounted && mine == _turn) setState(() => wrong = e); }
    if (mine == _turn) busy = false;
  }
  Future<void> _open(CastEpisode e) async { await Go.to(context, EpisodeScreen(e)); if (mounted) { await _more(anew: true); await _about(); } }

  void _turnRound() {
    final lib = LibraryOf.read(context), l = {for (final s in lib.choice('casts', '').split(' ')) if (s.isNotEmpty) s};
    setState(() { oldest = !oldest; all = []; count = -1; });
    oldest ? l.add(podcast.id) : l.remove(podcast.id);
    lib.choose('casts', l.join(' ')); _more(anew: true);
  }

  Future<void> _menu() async {
    final what = <(Choice, Future<void> Function())>[
      (Choice(oldest ? 'Newest first' : 'Oldest first', icon: 'clock'), () async => _turnRound()),
      if (LibraryOf.read(context).me.admin) ...[
        (const Choice('Its address', icon: 'link'), () => changeAddress(context, home, podcast)),
        (const Choice('Do not follow it any more', icon: 'trash'), () async { if (await leavePodcast(context, home, podcast) && mounted) Go.back(context); }),
      ],
    ];
    final n = await choose(context, title: podcast.name, text: podcast.by, choices: [for (final w in what) w.$1]);
    if (n != null && mounted) await what[n].$2();
  }

  /// Where this person goes on: the episode they are in, or the next one they did not hear.
  CastEpisode? get _next => all.where((e) => e.begun).firstOrNull ?? all.where((e) => !e.done).firstOrNull;

  @override
  Widget build(BuildContext context) {
    LibraryOf.of(context);
    final c = podcast, n = _next;
    return MusicPageFrame(light: c.cover, name: c.name, child: Builder(builder: (context) {
      final p = Frame(context), small = [Round('more', 'More', _menu, size: p.tall ? 44 : p.button)];
      return CustomScrollView(slivers: [
        SliverToBoxAdapter(child: Padding(padding: EdgeInsets.only(top: p.pad.top + (p.side ? 72 * p.k : 10)), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          _bar(p, context, small),
          _head(p, c.cover, c.name, c.by, count > 0 ? '$count episode${count == 1 ? '' : 's'}' : '', tone: c.name, small: small, buttons: [if (n != null) MainButton(n.begun ? 'Go on' : 'Play', () => unawaited(hear(context, home, Tale.cast(n)).then((_) { if (mounted) _more(anew: true); })), height: p.tall ? 52 : p.button)]),
          if (c.about.isNotEmpty) Padding(padding: EdgeInsets.fromLTRB(p.left, 22, p.right, 0), child: Align(alignment: Alignment.centerLeft, child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 820), child: Press(label: whole ? 'Less' : 'More of what it is about', radius: 10, space: 6, onTap: () => setState(() => whole = !whole),
            child: Text(c.about, maxLines: whole ? 60 : 3, overflow: TextOverflow.ellipsis, style: type(p.words, 500, Hue.bright, (p.words * 1.5).roundToDouble())))))),
          SizedBox(height: p.phone ? 16 : 28),
        ]))),
        if (wrong != null && all.isEmpty) SliverToBoxAdapter(child: Center(child: Column(spacing: 18, children: [Text(whyNot(wrong!), textAlign: TextAlign.center, style: type(17, 500, Hue.soft)), MainButton('Try again', () => _more(anew: true), icon: 'sync')])))
        else if (count == 0) SliverToBoxAdapter(child: Padding(padding: EdgeInsets.only(left: p.left), child: Text('There are no episodes yet.', style: type(17, 500, Hue.soft))))
        else SliverPadding(padding: EdgeInsets.fromLTRB(p.left, 0, p.right, p.pad.bottom + 28), sliver: SliverList.builder(itemCount: count < 0 ? 5 : all.length, itemBuilder: (context, i) {
          if (count < 0) return const Padding(padding: EdgeInsets.symmetric(vertical: 12), child: Pulse(width: double.infinity, height: 48));
          if (i > all.length - 20) WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) _more(); });
          return Align(alignment: Alignment.centerLeft, child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 960), child: EpisodeRow(all[i], home, kept: kept.contains(all[i].id), onTap: () => _open(all[i]))));
        })),
      ]);
    }));
  }
}

/// One episode: what it is about, Play, and whether Home keeps it.
class EpisodeScreen extends StatefulWidget {
  const EpisodeScreen(this.episode, {super.key});
  final CastEpisode episode;
  @override
  State<EpisodeScreen> createState() => _EpisodeScreenState();
}

class _EpisodeScreenState extends State<EpisodeScreen> {
  late final home = atHome(LibraryOf.read(context), homeOf(LibraryOf.read(context)));
  late CastEpisode episode = widget.episode;
  bool kept = false;

  @override
  void initState() { super.initState(); _load(); }
  Future<void> _load() async {
    try { final e = await home.theEpisode(episode.id); if (mounted) setState(() => episode = e); } catch (_) { /* what the page before knew stays */ }
    try { final k = await home.keptEpisodes(); if (mounted) setState(() => kept = k.any((x) => x.id == episode.id)); } catch (_) { /* not known then */ }
  }
  Future<void> _keep() async { setState(() => kept = !kept); if (!await tried(context, () => home.keepEpisode(episode.id, kept)) && mounted) setState(() => kept = !kept); }

  Future<void> _menu() async {
    final e = episode, what = <(Choice, Future<void> Function())>[
      if (e.here) (const Choice('Save on this device', icon: 'download'), () => saveIt(context, home, e.id)),
      (Choice(e.done ? 'Not heard yet' : 'Heard', icon: e.done ? 'restart' : 'check'), () async { if (await tried(context, () => home.heard(e.id, !e.done))) await _load(); }),
      if (e.podcastId.isNotEmpty) (Choice(e.podcast, icon: 'mic'), () async => unawaited(Go.to(context, PodcastScreen(Podcast(id: e.podcastId, name: e.podcast, cover: e.cover))))),
    ];
    final n = await choose(context, title: e.name, text: e.podcast, choices: [for (final w in what) w.$1]);
    if (n != null && mounted) await what[n].$2();
  }

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), e = episode;
    return MusicPageFrame(light: e.cover, name: e.podcast, child: Builder(builder: (context) {
      final p = Frame(context), high = p.tall ? 52.0 : p.button, z = p.tall ? 44.0 : high;
      final small = [Round(kept ? 'heart_full' : 'heart', kept ? 'Home need not keep it' : 'Keep it at home', _keep, size: z), Round('more', 'More', _menu, size: z)];
      return ListView(padding: EdgeInsets.only(top: p.pad.top + (p.side ? 72 * p.k : 10), bottom: p.pad.bottom + 28), children: [
        _bar(p, context, small),
        _head(p, e.cover, e.name, e.podcast, e.done ? 'Heard, ${underOf(e, lib.now)}' : underOf(e, lib.now), tone: e.podcast, small: small, line: e.begun ? Far(e.part) : null,
          buttons: [MainButton(e.begun ? 'Go on' : e.done ? 'Play again' : 'Play', () => unawaited(hear(context, home, Tale.cast(e)).then((_) { if (mounted) _load(); })), height: high)]),
        if (e.about.isNotEmpty) Padding(padding: EdgeInsets.fromLTRB(p.left, 26, p.right, 0), child: Align(alignment: Alignment.centerLeft, child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 820), child: Text(e.about, style: type(p.words, 500, Hue.bright, (p.words * 1.55).roundToDouble()))))),
      ]);
    }));
  }
}
