import 'dart:async' show AsyncError, ParallelWaitError;

import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../listen.dart';
import '../look.dart';
import '../music.dart';
import '../parts.dart';
import 'depth_head.dart' show Frame;
import 'music_album.dart';
import 'music_artist.dart';
import 'music_parts.dart';
import 'rows.dart';

/// What somebody has of music: what they played last, their playlists, who plays, and what is new. [above] scrolls away with it.
class MusicPage extends StatefulWidget {
  const MusicPage({super.key, this.above, this.up});
  final Widget? above;

  /// Up from the first row.
  final bool Function()? up;
  @override
  State<MusicPage> createState() => _MusicPageState();
}

class _MusicPageState extends State<MusicPage> {
  List<Object> lately = const [];
  List<SongList>? lists;
  List<Artist>? artists;
  List<Album>? fresh;
  List<Song> loved = const [], heard = const [];
  List<By> genres = const [];
  String? wrong;
  String _seen = '';

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final lib = LibraryOf.of(context), now = '${lib.me.id} ${music.away} ${Lately.of(lib).join(' ')}';
    if (now != _seen) { _seen = now; _load(); }
  }

  Future<void> _load() async {
    final mine = _seen, last = Lately.of(LibraryOf.read(context));
    void put(VoidCallback f) { if (mounted && mine == _seen) setState(f); }
    try {
      final (a, l, n, h, m, g) = await (music.artists(), music.lists(), music.newest(), music.loved(), music.heard(), music.genres()).wait;
      put(() { artists = a; lists = l; fresh = n; loved = h; heard = mostOf(m, count: 50); genres = g; wrong = null; });
      final known = <String, Object>{for (final x in l) x.id: x, for (final x in n) x.id: x}, missing = [for (final id in last) if (!known.containsKey(id)) id];
      for (final x in await music.these(missing)) { known[x.id] = x; }
      put(() => lately = [for (final id in last) ?known[id]]);
    } on ParallelWaitError catch (e) { put(() => wrong = whyNot(_first(e.errors))); } catch (e) { put(() => wrong = whyNot(e)); }
  }

  static Object _first(Object errors) => switch (errors) { (final AsyncError? a, final AsyncError? b, final AsyncError? c, final AsyncError? d, final AsyncError? e, final AsyncError? f) => (a ?? b ?? c ?? d ?? e ?? f)?.error ?? '', _ => '' };

  @override
  Widget build(BuildContext context) {
    final p = Frame(context), z = p.phone ? 140.0 : (160 * p.k).roundToDouble(), face = p.phone ? 104.0 : (140 * p.k).roundToDouble(), text = p.phone ? 15.0 : 16.0, gap = p.phone ? 12.0 : 20.0;
    Widget album(Album a, Cell c) => Named2(a.name, a.artist, Cover(a.cover, z, name: a.name), width: z, text: text, node: c.node, lit: c.lit, onTap: () => Go.to(context, AlbumScreen(a)));
    Widget list(SongList l, Cell c) => Named2(l.name, countOf(l.songs.length), Four(l.songs, z, name: l.name), width: z, text: text, node: c.node, lit: c.lit, onTap: () async { await Go.to(context, ListScreen(l.name, id: l.id)); await _load(); });
    // Those that make themselves stand first.
    final own = [if (loved.isNotEmpty) ('Favourites', 'heart', loved, null), if (heard.isNotEmpty) ('Heard most', 'sound', heard, () async => mostOf(await music.heard(), count: 50))], hearts = own.length, ls = lists ?? const <SongList>[], high = Named2.high(z, text);
    if (wrong case final w? when fresh == null) {
      return Column(children: [?widget.above, Expanded(child: Center(child: Padding(padding: const EdgeInsets.all(32), child: Column(mainAxisSize: MainAxisSize.min, spacing: 18, children: [Text(w, textAlign: TextAlign.center, style: type(17, 500, Hue.soft, 24)), MainButton('Try again', _load, icon: 'sync')]))))]);
    }
    final waits = fresh == null;
    return Strands([
      if (lately.isNotEmpty) Strand('Continue', count: lately.length, width: z, height: high, cell: (i, c) => switch (lately[i]) { final Album a => album(a, c), final SongList l => list(l, c), _ => const SizedBox.shrink() }),
      Strand('Playlists', count: waits ? 0 : hearts + ls.length + 1, soon: waits ? 3 : 0, width: z, height: high, cell: (i, c) => i < hearts
        ? Named2(own[i].$1, countOf(own[i].$3.length), Four(own[i].$3, z, name: own[i].$1, icon: own[i].$2), width: z, text: text, node: c.node, lit: c.lit, onTap: () async { await Go.to(context, ListScreen(own[i].$1, icon: own[i].$2, load: own[i].$4)); await _load(); })
        : i - hearts < ls.length ? list(ls[i - hearts], c)
        : Named2('New playlist', '', Container(width: z, height: z, alignment: Alignment.center, decoration: BoxDecoration(color: Hue.field, borderRadius: BorderRadius.circular(z * .05 + 4)), child: Ic('plus', size: z * .24, color: Hue.soft)), width: z, text: text, node: c.node, lit: c.lit,
            onTap: () async { await newList(context, const []); await _load(); })),
      Strand('Artists', count: artists?.length ?? 0, soon: waits ? 5 : 0, width: face, height: Named2.high(face, text, sub: false), open: () => Go.to(context, const AllMusic(true)), cell: (i, c) {
        final a = artists![i];
        return Named2(a.name, '', Cover(a.picture, face, name: a.name, round: true, icon: 'person'), width: face, text: text, middle: true, node: c.node, lit: c.lit, onTap: () => Go.to(context, ArtistScreen(a)));
      }),
      Strand(music.away ? 'Albums' : 'New albums', count: fresh?.length ?? 0, soon: waits ? 5 : 0, width: z, height: high, open: () => Go.to(context, const AllMusic(false)), cell: (i, c) => album(fresh![i], c)),
      if (genres.isNotEmpty) Strand('Genres', count: genres.length, width: face, height: Named2.high(face, text, sub: false), cell: (i, c) => Named2(genres[i].name, '', Cover('', face, name: genres[i].name), width: face, text: text, node: c.node, lit: c.lit, onTap: () => Go.to(context, GenreScreen(genres[i])))),
    ], left: p.left, right: p.right, gap: gap, between: p.phone ? 26 : 36 * p.k, head: p.head, bottom: barSpace2(context), above: widget.above, up: widget.up);
  }
}

/// The room at the foot: the bar of the five places counts here.
double barSpace2(BuildContext context) => MediaQuery.paddingOf(context).bottom + (Room.of(context).aside(MediaQuery.sizeOf(context)) ? 28 : 104);

/// All artists, or all albums, by name.
class AllMusic extends StatelessWidget {
  const AllMusic(this.artists, {super.key});
  final bool artists;
  @override
  Widget build(BuildContext context) => Loaded<List<Object>>(() async => artists ? await music.artists() : await music.albums(), (context, l, again) {
    final p = Frame(context), least = artists ? (p.phone ? 100.0 : 140.0) : (p.phone ? 150.0 : 170.0), gap = p.phone ? 14.0 : 22.0;
    final n = ((p.inner + gap) / (least + gap)).floor().clamp(2, 20), z = ((p.inner - gap * (n - 1)) / n).floorToDouble(), text = p.phone ? 15.0 : 16.0, name = artists ? 'Artists' : 'Albums';
    return MusicPageFrame(light: '', name: '', child: CustomScrollView(slivers: [
      SliverPadding(padding: EdgeInsets.fromLTRB(p.left, p.pad.top + (p.side ? 40 : 10), p.right, 22), sliver: SliverToBoxAdapter(child: Row(children: [
        if (!p.side) ...[Round('left', 'Back', () => Go.back(context)), const SizedBox(width: 18)], Expanded(child: Semantics(header: true, child: Text(name, style: type(p.side ? 34 : 28, 700, const Color(0xFFFFFFFF), 40, -.5))))]))),
      if (l == null) const SliverToBoxAdapter(child: Center(child: Pulse(radius: 12, width: 120, height: 120)))
      else SliverPadding(padding: EdgeInsets.fromLTRB(p.left, 0, p.right, p.pad.bottom + 28), sliver: SliverGrid.builder(
        gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(crossAxisCount: n, crossAxisSpacing: gap, mainAxisSpacing: gap, mainAxisExtent: Named2.high(z, text, sub: !artists) + 4), itemCount: l.length,
        itemBuilder: (_, i) => switch (l[i]) {
          final Artist a => Named2(a.name, '', Cover(a.picture, z, name: a.name, round: true, icon: 'person'), width: z, text: text, middle: true, onTap: () => Go.to(context, ArtistScreen(a))),
          final Album a => Named2(a.name, a.artist, Cover(a.cover, z, name: a.name), width: z, text: text, onTap: () => Go.to(context, AlbumScreen(a))),
          _ => const SizedBox.shrink(),
        })),
    ]));
  });
}
