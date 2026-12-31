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
    () async { final (a, b, c) = await (music.about(artist), music.albumsBy(artist.id), music.songsBy(artist.id)).wait; return (a, b, c); }, _page);

  Widget _page(BuildContext context, (Artist, List<Album>, List<Song>)? v, Future<void> Function() again) {
    final (a, albums, songs) = v ?? (artist, const <Album>[], const <Song>[]);
    final p = Frame(context), tall = p.size.height > p.size.width, foot = p.pad.bottom + 28;
    final face = a.picture.isNotEmpty ? a.picture : albums.firstOrNull?.cover ?? '', z = tall ? 150.0 : p.flat ? 96.0 : 170 * p.k, side = tall || p.flat, button = p.tall ? 50.0 : p.button;
    final facts = [if (albums.isNotEmpty) '${albums.length} album${albums.length == 1 ? '' : 's'}', if (songs.isNotEmpty) countOf(songs.length)].join(', ');
    final play = Row(mainAxisSize: MainAxisSize.min, spacing: 12, children: [
      MainButton('Play', songs.isEmpty ? null : () => playSongs(context, songs), height: button), Round('shuffle', 'Mixed', songs.isEmpty ? null : () => playSongs(context, songs, mix: true), size: button), _Heart(a, v != null, button)]);
    final head = Padding(padding: EdgeInsets.fromLTRB(p.left, p.pad.top + (side ? 10 : 100 * p.k), p.right, 0), child: Column(crossAxisAlignment: tall ? CrossAxisAlignment.center : CrossAxisAlignment.start, children: [
      if (!p.side) ...[Align(alignment: Alignment.centerLeft, child: Round('left', 'Back', () => Go.back(context), size: tall ? 44 : 46)), const SizedBox(height: 8)],
      if (tall) ...[
        Cover(face, z, name: a.name, round: true, icon: 'person'), const SizedBox(height: 16),
        Semantics(header: true, child: Text(a.name, textAlign: TextAlign.center, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(30, 700, const Color(0xFFFFFFFF), 36, -.45))), Text(facts, style: type(15, 500, Hue.soft)), const SizedBox(height: 18), play,
      ] else Row(children: [Cover(face, z, name: a.name, round: true, icon: 'person'), SizedBox(width: 36 * p.k), Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Semantics(header: true, child: BigName(a.name, size: p.flat ? 30 : p.z.name * .93, lines: 2)), const SizedBox(height: 6), Text(facts, style: type(p.words, 600)), const SizedBox(height: 16), play]))]),
      if (a.about.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 22), child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 760), child: Text(a.about, maxLines: 4, overflow: TextOverflow.ellipsis, style: type(tall ? 15 : p.words, 500, Hue.soft)))),
      SizedBox(height: side ? 28 : 48 * p.k),
    ]));
    final cover = side ? 132.0 : (p.size.width < 1200 ? 160.0 : 190 * p.k), text = side ? 15.0 : 16.0;
    Widget album(int i) => Named2(albums[i].name, '${albums[i].year ?? ''}', Cover(albums[i].cover, cover, name: albums[i].name), width: cover, text: text, onTap: () => Go.to(context, AlbumScreen(albums[i])));
    SongRow song(int i) => SongRow(songs[i], cover: true, onTap: () => playSongs(context, songs, from: i), more: () => songMenu(context, songs[i], changed: again));
    final body = side
      ? CustomScrollView(slivers: [
          SliverToBoxAdapter(child: Column(children: [head, if (albums.isNotEmpty) Rail('Albums', count: albums.length, height: Named2.high(cover, text), start: p.left, item: album), if (albums.isNotEmpty) const SizedBox(height: 26)])),
          if (songs.isNotEmpty) SliverPadding(padding: EdgeInsets.only(left: p.left, bottom: 8), sliver: const SliverToBoxAdapter(child: Heading('Songs'))),
          SliverPadding(padding: EdgeInsets.fromLTRB(p.left, 0, p.right - 10, foot), sliver: SliverList.builder(itemCount: songs.length, itemBuilder: (_, i) => song(i)))])
      // Wide: the albums at the left, the songs at the right.
      : CustomScrollView(slivers: [SliverToBoxAdapter(child: head), SliverPadding(padding: EdgeInsets.fromLTRB(p.left, 0, p.right, foot), sliver: SliverCrossAxisGroup(slivers: [
          SliverCrossAxisExpanded(flex: 7, sliver: SliverToBoxAdapter(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [if (albums.isNotEmpty) const Heading('Albums'), const SizedBox(height: 14), Wrap(spacing: 24, runSpacing: 26, children: [for (var i = 0; i < albums.length; i++) album(i)])]))),
          const SliverConstrainedCrossAxis(maxExtent: 40, sliver: SliverToBoxAdapter(child: SizedBox(width: 40))),
          SliverCrossAxisExpanded(flex: 5, sliver: SliverList.builder(itemCount: songs.isEmpty ? 0 : songs.length + 1, itemBuilder: (_, i) => i == 0 ? const Padding(padding: EdgeInsets.only(bottom: 6), child: Heading('Songs')) : song(i - 1))),
        ]))]);
    return MusicPageFrame(light: face, name: a.name, child: body);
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
