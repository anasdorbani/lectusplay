import 'dart:async' show unawaited;

import 'package:material_ui/material_ui.dart';

import '../data.dart' show LibraryOf;
import '../go.dart';
import '../kept_music.dart';
import '../look.dart';
import '../music.dart';
import '../parts.dart';
import '../sound.dart';
import '../strip.dart';
import 'depth_head.dart' show BigName, Frame;
import 'library.dart' show Choice, choose;
import 'music_artist.dart';
import 'music_kept.dart';
import 'music_parts.dart';
import 'services.dart' show sure, typed;

/// An album: its cover, and its songs in their order.
class AlbumScreen extends StatefulWidget {
  const AlbumScreen(this.album, {super.key});
  final Album album;
  @override
  State<AlbumScreen> createState() => _AlbumScreenState();
}

class _AlbumScreenState extends State<AlbumScreen> {
  late bool loved = widget.album.loved;
  Album get a => widget.album;

  Future<void> _love() async {
    setState(() => loved = !loved);
    if (!await tried(context, () => music.love(a.id, loved)) && mounted) setState(() => loved = !loved);
  }

  Future<void> _more(List<Song> l) async {
    final n = await choose(context, title: a.name, text: a.artist, choices: const [Choice('Play next', icon: 'next'), Choice('Add to the queue', icon: 'queue'), Choice('Add to a playlist', icon: 'plus'), Choice('Play music like this', icon: 'music')]);
    if (n == null || !mounted) return;
    switch (n) {
      case 0: await sound.add(l, next: true);
      case 1: await sound.add(l);
      case 2: await addToList(context, l);
      default: await tried(context, () async { final m = await music.mix(a.id); if (mounted) playSongs(context, m); });
    }
  }

  @override
  Widget build(BuildContext context) => Loaded<List<Song>>(() => music.songs(a.id), (context, l, again) {
    final by = a.by.where((b) => b.id.isNotEmpty).firstOrNull, songs = l ?? const <Song>[];
    // Songs with others on them say who plays.
    final others = songs.any((s) => s.artist != a.artist), discs = {for (final s in songs) s.disc ?? 1}.length > 1;
    return SongsPage(
      name: a.name, picture: (z) => Cover(a.cover, z, name: a.name), light: a.cover, sub: a.artist, onSub: by == null ? null : () => Go.to(context, ArtistScreen(Artist(id: by.id, name: by.name))),
      facts: [if (a.year != null) '${a.year}', if (l != null) lengthOf(songs)].join(', '), loaded: l != null, count: songs.length,
      play: () => playSongs(context, songs, album: true, id: a.id), mix: () => playSongs(context, songs, mix: true, id: a.id),
      keep: (z) => KeepButton(songs, album: a, size: z), signs: [('heart${loved ? '_full' : ''}', loved ? 'Not a favourite any more' : 'Favourite', _love)], more: () => _more(songs),
      row: (i) {
        final s = songs[i], first = discs && (i == 0 || songs[i - 1].disc != s.disc);
        final row = SongRow(s, number: s.number ?? i + 1, by: others, onTap: () => playSongs(context, songs, from: i, album: true, id: a.id), more: () => songMenu(context, s, album: false, changed: again));
        return first ? Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Padding(padding: EdgeInsets.only(top: i == 0 ? 0 : 18, bottom: 6), child: Text('Disc ${s.disc ?? 1}', style: type(15, 600, Hue.soft))), row]) : row;
      });
  });
}

/// A playlist, or when [id] is empty all favourites or what [load] gives.
class ListScreen extends StatelessWidget {
  const ListScreen(this.name, {super.key, this.id = '', this.load, this.icon = 'heart'});
  final String name, id, icon;
  final Future<List<Song>> Function()? load;
  /// What makes itself by what was heard is another one tomorrow: that is not kept.
  String get _kept => id.isNotEmpty ? id : load == null || icon == 'heart' ? KeptMusic.hearts : '';
  Future<(String, List<Song>)> _load() async {
    final l = id.isEmpty ? await (load ?? music.loved)() : await music.inList(id);
    if (_kept.isNotEmpty && !music.away) unawaited(music.kept.listed(_kept, name, l).catchError((_) {}));
    return (name, l);
  }
  @override
  Widget build(BuildContext context) => Loaded<(String, List<Song>)>(_load, (context, v, again) => _Listed(v?.$1 ?? name, id, v?.$2, again, icon, _kept));
}

class _Listed extends StatefulWidget {
  const _Listed(this.name, this.id, this.songs, this.again, this.icon, this.kept);
  final String name, id, icon, kept;
  final List<Song>? songs;
  final Future<void> Function() again;
  @override
  State<_Listed> createState() => _ListedState();
}

class _ListedState extends State<_Listed> {
  late String name = widget.name;
  Future<void> _more() async {
    final songs = widget.songs ?? const <Song>[], own = widget.id.isNotEmpty;
    final n = await choose(context, title: name, choices: [const Choice('Play next', icon: 'next'), const Choice('Add to the queue', icon: 'queue'), if (own) const Choice('Another name', icon: 'pencil'), if (own) const Choice('Delete this playlist', icon: 'trash')]);
    if (n == null || !mounted) return;
    switch (n) {
      case 0: await sound.add(songs, next: true);
      case 1: await sound.add(songs);
      case 2: await typed(context, 'Another name', [('Name', name, false)], (f) async { if (f.first.isEmpty) return 'Give it a name.'; await music.nameList(widget.id, f.first); if (mounted) setState(() => name = f.first); return null; });
      default:
        if (!await sure(context, 'Delete $name?', 'The songs stay in your music.', 'Delete') || !mounted) return;
        if (await tried(context, () => music.dropList(widget.id)) && mounted) Go.back(context);
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.songs, songs = l ?? const <Song>[];
    return SongsPage(
      keep: widget.kept.isEmpty ? null : (z) => KeepButton(songs, list: (widget.kept, name), size: z),
      name: name, picture: (z) => Four(songs, z, name: name, icon: widget.id.isEmpty ? widget.icon : 'music'), light: songs.firstOrNull?.cover ?? '', facts: l == null ? '' : songs.isEmpty ? 'No songs yet' : lengthOf(songs), loaded: l != null, count: songs.length,
      play: () => playSongs(context, songs, id: widget.id), mix: () => playSongs(context, songs, mix: true, id: widget.id), more: _more,
      row: (i) => SongRow(songs[i], cover: true, by: true, onTap: () => playSongs(context, songs, from: i, id: widget.id), more: () => songMenu(context, songs[i], changed: widget.again,
        outName: 'Take out of $name', out: widget.id.isEmpty ? null : () async { if (await tried(context, () => music.takeFrom(widget.id, songs[i]))) await widget.again(); })));
  }
}

/// A picture with songs: beside each other on wide windows, under each other on phones and upright tablets.
class SongsPage extends StatelessWidget {
  const SongsPage({super.key, this.keep, required this.name, required this.picture, required this.light, this.sub = '', this.onSub, required this.facts, required this.loaded, required this.count, required this.row, required this.play, required this.mix, this.signs = const [], this.more});
  final String name, sub, facts, light;
  final Widget Function(double size) picture;
  final VoidCallback? onSub, more;
  final bool loaded;
  final int count;
  final Widget Function(int i) row;
  final VoidCallback play, mix;
  final List<(String, String, VoidCallback)> signs;

  /// The sign to take it along, where a device keeps songs.
  final Widget Function(double size)? keep;

  @override
  Widget build(BuildContext context) {
    final p = Frame(context), tall = p.size.height > p.size.width, foot = p.pad.bottom + 28;
    final round = p.tall ? 50.0 : p.button;
    final wide = p.flat ? 210.0 : (300 * p.k.clamp(.8, 1.3)).clamp(210, 400).toDouble();
    final buttons = Begin(loaded: loaded, count: count, play: play, mix: mix, size: round, wide: tall ? null : wide);
    final beside = [
      for (final (i, n, f) in signs) Round(i, n, f), if (keep != null && music.kept.there) keep!(44), if (more != null) Round('more', 'More', loaded ? more : null),
    ];
    final who = sub.isEmpty ? null : onSub == null ? Text(sub, style: type(tall ? 16 : p.words, 600)) : Press(label: sub, onTap: onSub, radius: 8, space: 6, child: Text(sub, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(tall ? 16 : p.words, 600)));
    final about = Text(facts, maxLines: 2, textAlign: tall ? TextAlign.center : null, style: type(tall ? 15 : p.words, 500, Hue.soft));
    Widget rows(EdgeInsets pad) => !loaded ? const SliverToBoxAdapter(child: Padding(padding: EdgeInsets.all(40), child: Center(child: Pulse(radius: 12)))) : SliverPadding(padding: pad, sliver: SliverList.builder(itemCount: count, itemBuilder: (_, i) => row(i)));
    final Widget page;
    if (tall) {
      final z = (p.size.width * .49).clamp(150, 340).toDouble();
      page = CustomScrollView(slivers: [
        SliverToBoxAdapter(child: Padding(padding: EdgeInsets.fromLTRB(p.left, p.pad.top + 10, p.right, 0), child: Column(children: [
          Row(spacing: 10, children: [Round('left', 'Back', () => Go.back(context)), const Spacer(), ...beside]),
          const SizedBox(height: 6), picture(z), const SizedBox(height: 16),
          Semantics(header: true, child: Text(name, textAlign: TextAlign.center, maxLines: 3, overflow: TextOverflow.ellipsis, style: type(28, 700, const Color(0xFFFFFFFF), 34, -.42))), ?who, about,
          const SizedBox(height: 18), buttons, const SizedBox(height: 22),
        ]))),
        rows(EdgeInsets.fromLTRB(p.left, 0, p.right - 10, foot)),
      ]);
    } else {
      final z = p.flat ? (p.size.height - p.pad.vertical - 240).clamp(90, 200).toDouble() : 300 * p.k.clamp(.8, 1.3).toDouble(), gap = p.flat ? 28.0 : 56 * p.k, top = p.pad.top + (p.flat ? 14 : 112 * p.k);
      page = Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
        SizedBox(width: p.left + (z < 210 ? 210 : z), child: SingleChildScrollView(padding: EdgeInsets.fromLTRB(p.left, top, 0, foot), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          // The menu at the left has the arrow otherwise.
          if (!p.side) ...[Round('left', 'Back', () => Go.back(context), size: 46), const SizedBox(height: 12)], picture(z), const SizedBox(height: 22), buttons]))),
        SizedBox(width: gap),
        Expanded(child: CustomScrollView(slivers: [
          SliverToBoxAdapter(child: Padding(padding: EdgeInsets.fromLTRB(0, top, p.right, p.flat ? 14 : 26 * p.k), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Row(crossAxisAlignment: CrossAxisAlignment.start, spacing: 10, children: [Expanded(child: Semantics(header: true, child: BigName(name, size: p.flat ? 30 : p.z.name, lines: 2))), ...beside]),
            const SizedBox(height: 8), ?who, about]))),
          rows(EdgeInsets.fromLTRB(0, 0, p.right - 10, foot)),
        ])),
      ]);
    }
    return MusicPageFrame(light: light, name: name, child: page);
  }
}

/// Play and Mixed. A press while the songs are still on their way is not lost: they begin when they are there.
class Begin extends StatefulWidget {
  const Begin({super.key, required this.loaded, required this.count, required this.play, required this.mix, required this.size, this.wide});
  final bool loaded;
  final int count;
  final VoidCallback play, mix;
  final double size;

  /// As wide as this, or as they need on a phone.
  final double? wide;
  @override
  State<Begin> createState() => _BeginState();
}

class _BeginState extends State<Begin> {
  /// What was pressed: true for Mixed.
  bool? _wish;
  void _press(bool mix) { if (!widget.loaded) { setState(() => _wish = mix); } else { (mix ? widget.mix : widget.play)(); } }
  @override
  void didUpdateWidget(Begin old) {
    super.didUpdateWidget(old);
    final wish = _wish;
    if (wish == null || !widget.loaded) return;
    _wish = null;
    WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted && widget.count > 0) _press(wish); });
  }

  @override
  Widget build(BuildContext context) {
    final off = widget.loaded && widget.count == 0, mix = Round('shuffle', 'Mixed', off ? null : () => _press(true), size: widget.size);
    Widget play([double? w]) => MainButton('Play', off ? null : () => _press(false), height: widget.size, width: w, busy: _wish != null);
    return widget.wide == null ? Row(mainAxisSize: MainAxisSize.min, spacing: 12, children: [mix, play(150)]) : SizedBox(width: widget.wide, child: Row(spacing: 10, children: [Expanded(child: play()), mix]));
  }
}

/// The light of a cover behind a page, and the menu beside it.
class MusicPageFrame extends StatelessWidget {
  const MusicPageFrame({super.key, required this.light, required this.name, required this.child});
  final String light, name;
  final Widget child;
  @override
  Widget build(BuildContext context) { LibraryOf.of(context); return Scaffold(backgroundColor: const Color(0xFF000000), body: Beside(here: 'heart', child: Lit(light, name: name, strength: .5, child: child))); }
}
