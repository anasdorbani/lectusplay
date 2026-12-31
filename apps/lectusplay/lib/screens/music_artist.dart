import 'package:material_ui/material_ui.dart';

import '../go.dart';
import '../look.dart';
import '../music.dart';
import '../parts.dart';
import 'depth_head.dart' show BigName, Frame;
import 'music_album.dart';
import 'music_parts.dart';

/// Who plays: their albums, and all their songs.
class ArtistScreen extends StatelessWidget {
  const ArtistScreen(this.artist, {super.key});
  final Artist artist;
  @override
  Widget build(BuildContext context) => Loaded<(Artist, List<Album>, List<Song>)>(
    () async { final (a, b, c) = await (music.about(artist), music.albumsBy(artist.id), music.songsBy(artist.id)).wait; return (a, b, c); },
    (context, v, again) {
      final (a, albums, songs) = v ?? (artist, const <Album>[], const <Song>[]);
      return _Page(a.name, loaded: v != null, face: a.picture, about: a.about, albums: albums, songs: songs, again: again, mix: () => playSongs(context, songs, mix: true), heart: (size) => _Heart(a, v != null, size));
    });
}

/// All of one genre.
class GenreScreen extends StatelessWidget {
  const GenreScreen(this.genre, {super.key});
  final By genre;
  @override
  Widget build(BuildContext context) => Loaded<(List<Album>, List<Song>)>(
    () async { final (a, b) = await (music.albumsOf(genre.id), music.songsOf(genre.id)).wait; return (a, b); },
    // Home mixes: it knows more songs than a page shows.
    (context, v, again) => _Page(genre.name, loaded: v != null, artist: false, albums: v?.$1 ?? const [], songs: v?.$2 ?? const [], again: again,
      mix: () => tried(context, () async { final l = await music.mix(genre.id); if (context.mounted) playSongs(context, l); })));
}

/// Albums and songs that belong together by who plays them, or by their genre.
class _Page extends StatelessWidget {
  const _Page(this.name, {required this.loaded, this.face = '', this.about = '', this.artist = true, required this.albums, required this.songs, required this.again, required this.mix, this.heart});
  final String name, face, about;
  final bool artist, loaded;
  final List<Album> albums;
  final List<Song> songs;
  final VoidCallback mix;
  final Future<void> Function() again;
  final Widget Function(double size)? heart;

  @override
  Widget build(BuildContext context) {
    final p = Frame(context), tall = p.size.height > p.size.width, foot = p.pad.bottom + 28;
    final face = this.face.isNotEmpty ? this.face : albums.where((a) => a.cover.isNotEmpty).firstOrNull?.cover ?? '', z = tall ? 150.0 : p.flat ? 96.0 : 170 * p.k, side = tall || p.flat, button = p.tall ? 50.0 : p.button;
    // Of very many only the first come, and then their number would be wrong.
    final facts = [if (albums.isNotEmpty && albums.length < Music.most) '${albums.length} album${albums.length == 1 ? '' : 's'}', if (songs.isNotEmpty && songs.length < Music.most) countOf(songs.length)].join(', ');
    final heard = mostOf(songs), picture = Cover(face, z, name: name, round: artist, icon: artist ? 'person' : 'music');
    final play = Row(mainAxisSize: MainAxisSize.min, spacing: 12, children: [
      Begin(loaded: loaded, count: songs.length, play: () => playSongs(context, songs), mix: mix, size: button, wide: tall ? null : 210), ?heart?.call(button)]);
    final head = Padding(padding: EdgeInsets.fromLTRB(p.left, p.pad.top + (side ? 10 : 100 * p.k), p.right, 0), child: Column(crossAxisAlignment: tall ? CrossAxisAlignment.center : CrossAxisAlignment.start, children: [
      if (!p.side) ...[Align(alignment: Alignment.centerLeft, child: Round('left', 'Back', () => Go.back(context), size: tall ? 44 : 46)), const SizedBox(height: 8)],
      if (tall) ...[
        picture, const SizedBox(height: 16),
        Semantics(header: true, child: Text(name, textAlign: TextAlign.center, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(30, 700, const Color(0xFFFFFFFF), 36, -.45))), Text(facts, style: type(15, 500, Hue.soft)), const SizedBox(height: 18), play,
      ] else Row(children: [picture, SizedBox(width: 36 * p.k), Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Semantics(header: true, child: BigName(name, size: p.flat ? 30 : p.z.name * .93, lines: 2)), const SizedBox(height: 6), Text(facts, style: type(p.words, 600)), const SizedBox(height: 16), play]))]),
      if (about.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 22), child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 760), child: Text(about, maxLines: 4, overflow: TextOverflow.ellipsis, style: type(tall ? 15 : p.words, 500, Hue.soft)))),
      SizedBox(height: side ? 28 : 48 * p.k),
    ]));
    final cover = side ? 132.0 : (p.size.width < 1200 ? 160.0 : 190 * p.k), text = side ? 15.0 : 16.0;
    Widget album(int i, [double? size]) => Named2(albums[i].name, artist ? '${albums[i].year ?? ''}' : albums[i].artist, Cover(albums[i].cover, size ?? cover, name: albums[i].name), width: size ?? cover, text: text, onTap: () => Go.to(context, AlbumScreen(albums[i])));
    Widget row(List<Song> l, int i) => SongRow(l[i], cover: true, by: !artist, onTap: () => playSongs(context, l, from: i), more: () => songMenu(context, l[i], changed: again));
    // What was heard most stands above all songs.
    final lines = <Widget Function()>[
      if (heard.isNotEmpty) ...[() => const Padding(padding: EdgeInsets.only(bottom: 6), child: Heading('Heard most')), for (var i = 0; i < heard.length; i++) () => row(heard, i), () => const SizedBox(height: 26)],
      if (songs.isNotEmpty) ...[() => const Padding(padding: EdgeInsets.only(bottom: 6), child: Heading('Songs')), for (var i = 0; i < songs.length; i++) () => row(songs, i)],
    ];
    final body = side
      ? CustomScrollView(slivers: [
          SliverToBoxAdapter(child: Column(children: [head, if (albums.isNotEmpty) Rail('Albums', count: albums.length, height: Named2.high(cover, text), start: p.left, item: album), if (albums.isNotEmpty) const SizedBox(height: 26)])),
          SliverPadding(padding: EdgeInsets.fromLTRB(p.left, 0, p.right - 10, foot), sliver: SliverList.builder(itemCount: lines.length, itemBuilder: (_, i) => lines[i]()))])
      // Wide: the albums at the left, the songs at the right.
      : CustomScrollView(slivers: [SliverToBoxAdapter(child: head), SliverPadding(padding: EdgeInsets.fromLTRB(p.left, 0, p.right, foot), sliver: SliverCrossAxisGroup(slivers: [
          SliverCrossAxisExpanded(flex: 7, sliver: SliverMainAxisGroup(slivers: [
            SliverToBoxAdapter(child: Padding(padding: const EdgeInsets.only(bottom: 14), child: albums.isEmpty ? null : const Heading('Albums'))),
            SliverLayoutBuilder(builder: (_, c) {
              final w = c.crossAxisExtent, n = ((w + 24) / (cover + 24)).floor().clamp(1, 12), size = ((w - 24 * (n - 1)) / n).floorToDouble();
              return SliverGrid.builder(gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(crossAxisCount: n, crossAxisSpacing: 24, mainAxisSpacing: 26, mainAxisExtent: Named2.high(size, text) + 4), itemCount: albums.length, itemBuilder: (_, i) => album(i, size));
            }),
          ])),
          const SliverConstrainedCrossAxis(maxExtent: 40, sliver: SliverToBoxAdapter(child: SizedBox(width: 40))),
          SliverCrossAxisExpanded(flex: 5, sliver: SliverList.builder(itemCount: lines.length, itemBuilder: (_, i) => lines[i]())),
        ]))]);
    return MusicPageFrame(light: face, name: name, child: body);
  }
}

class _Heart extends StatefulWidget {
  const _Heart(this.artist, this.ready, this.size);
  final Artist artist;
  final bool ready;
  final double size;
  @override
  State<_Heart> createState() => _HeartState();
}

class _HeartState extends State<_Heart> {
  bool? own;
  bool get on => own ?? widget.artist.loved;
  @override
  Widget build(BuildContext context) => Round(on ? 'heart_full' : 'heart', on ? 'Not a favourite any more' : 'Favourite', !widget.ready ? null : () async {
    final v = !on;
    setState(() => own = v);
    if (!await tried(context, () => music.love(widget.artist.id, v)) && mounted) setState(() => own = !v);
  }, size: widget.size);
}
