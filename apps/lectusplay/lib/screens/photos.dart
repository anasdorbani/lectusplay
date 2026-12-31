import 'dart:math';

import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../shelf.dart';
import 'depth_head.dart' show Frame;
import 'devices.dart' show homeOf;
import 'library.dart' show Choice, choose;
import 'music_album.dart' show MusicPageFrame;
import 'music_home.dart' show barSpace2;
import 'music_parts.dart' show tried;
import 'photo.dart';
import 'whole.dart';
import 'yours.dart' show Above;

/// Photos of one kind, the newest first, more of them as somebody goes on. The page and the large view share one.
class PhotoFeed extends ChangeNotifier {
  PhotoFeed(this.home, {this.album = '', this.year = 0, this.loved = false}) { more(); }
  final AtHome home;
  final String album;
  final int year;
  final bool loved;
  final List<Photo> all = [];
  int count = 0;
  bool started = false, _busy = false, _gone = false;
  Object? wrong;
  bool get end => started && all.length >= count;

  Future<void> more() async {
    if (_busy || end || _gone) return;
    _busy = true; wrong = null;
    try {
      final (l, n) = await home.photos(from: all.length, album: album, year: year, loved: loved);
      if (_gone) return;
      all.addAll(l); started = true; count = l.isEmpty ? all.length : n;
    } catch (e) { wrong = e; }
    _busy = false;
    if (!_gone) notifyListeners();
  }

  Future<void> love(int i) async {
    final p = all[i], on = !p.loved;
    void put(bool v) { final n = all.indexWhere((x) => x.id == p.id); if (n >= 0 && !_gone) { all[n] = all[n].but(loved: v); notifyListeners(); } }
    put(on);
    try { await home.love(p.id, on); } catch (_) { put(!on); rethrow; }
  }

  @override
  void dispose() { _gone = true; super.dispose(); }
}

/// One line of the page: the name of a day, or photos beside each other.
class PhotoLine {
  const PhotoLine.day(this.day, this.album, this.first) : high = 0, cells = const [];
  const PhotoLine(this.high, this.cells) : day = null, album = '', first = false;
  final DateTime? day;
  final String album;
  final bool first;
  final double high;

  /// The place in the feed, and how wide.
  final List<(int, double)> cells;
}

/// Puts photos into full lines, none of them cut; each day begins a new one. Between them is [gap].
List<PhotoLine> photoLines(List<Photo> all, double width, double high, double gap) {
  final out = <PhotoLine>[];
  var i = 0;
  while (i < all.length) {
    final d = all[i].taken;
    var end = i;
    while (end < all.length && _same(all[end].taken, d)) { end++; }
    final names = {for (final p in all.sublist(i, end)) p.album};
    out.add(PhotoLine.day(d, names.length == 1 ? names.first : '', i == 0));
    while (i < end) {
      // As many as bring the line to its height; one more when that comes nearer.
      var n = i, sum = 0.0;
      double at(int k, double s) => (width - gap * (k - 1)) / s;
      while (n < end) {
        final next = sum + all[n].shape;
        if (n > i && at(n + 1 - i, next) < high && (at(n - i, sum) - high).abs() < (high - at(n + 1 - i, next)).abs()) break;
        sum = next; n++;
        if (at(n - i, sum) <= high) break;
      }
      final full = at(n - i, sum), h = min(full, n == end ? high : high * 1.6);
      out.add(PhotoLine(h.floorToDouble(), [for (var k = i; k < n; k++) (k, h * all[k].shape)]));
      i = n;
    }
  }
  return out;
}
bool _same(DateTime? a, DateTime? b) => a == null || b == null ? a == b : a.year == b.year && a.month == b.month && a.day == b.day;

/// All photos by day, with the albums above them.
class PhotosPage extends StatefulWidget {
  const PhotosPage({super.key, required this.above});
  final Above above;
  @override
  State<PhotosPage> createState() => _PhotosPageState();
}

class _PhotosPageState extends State<PhotosPage> {
  late final home = atHome(LibraryOf.read(context), homeOf(LibraryOf.read(context)));
  late var feed = PhotoFeed(home);
  List<PhotoAlbum> albums = const [];

  @override
  void initState() { super.initState(); home.albums(count: 30).then((l) { if (mounted) setState(() => albums = l); }, onError: (_) {}); }
  @override
  void dispose() { feed.dispose(); super.dispose(); }

  Future<void> _filter() async {
    var years = const <int>[];
    if (!await tried(context, () async => years = await home.years()) || !mounted) return;
    final n = await choose(context, title: 'Photos', on: feed.loved ? 1 : feed.year == 0 ? 0 : years.indexOf(feed.year) + 2, choices: [const Choice('All'), const Choice('Favourites'), for (final y in years) Choice('$y')]);
    if (n == null || !mounted) return;
    final old = feed;
    setState(() => feed = PhotoFeed(home, year: n > 1 ? years[n - 2] : 0, loved: n == 1));
    WidgetsBinding.instance.addPostFrameCallback((_) => old.dispose());
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: feed, builder: (context, _) {
    final p = Frame(context), z = p.phone ? 44.0 : 46.0, plain = feed.year == 0 && !feed.loved;
    return PhotoLines(feed, key: ObjectKey(feed), top: [
      SliverToBoxAdapter(child: widget.above([Round('filter', 'Year', _filter, size: z, inner: z * .48, color: plain ? Hue.glass : Hue.purple), Round('play', 'Slide show', feed.all.isEmpty ? null : () => whole(context, PhotoScreen(feed, 0, play: true)), size: z, inner: z * .44)])),
      if (!plain) SliverToBoxAdapter(child: Padding(padding: EdgeInsets.only(left: p.left, bottom: 20), child: Text(feed.loved ? 'Favourites' : '${feed.year}', style: type(p.head * 1.3, 700)))),
      if (plain && albums.isNotEmpty) SliverToBoxAdapter(child: AlbumRow(albums, all: () => Go.to(context, AlbumsScreen(home)))),
    ]);
  });
}

/// The days and their photos under what stands on top.
class PhotoLines extends StatelessWidget {
  const PhotoLines(this.feed, {super.key, required this.top, this.named = true});
  final PhotoFeed feed;
  final List<Widget> top;

  /// The album is said beside the day.
  final bool named;

  @override
  Widget build(BuildContext context) {
    final p = Frame(context), gap = p.phone ? 4.0 : 8.0, high = p.phone ? 128.0 : (200 * p.k).roundToDouble(), now = LibraryOf.of(context).now, head = MediaQuery.textScalerOf(context).scale(p.head * 1.35) + (p.phone ? 34 : 50);
    final lines = photoLines(feed.all, p.inner, high, gap);
    return CustomScrollView(primary: false, slivers: [
      ...top,
      if (feed.all.isEmpty) SliverToBoxAdapter(child: Padding(padding: EdgeInsets.fromLTRB(p.left, 30, p.right, 0), child: feed.wrong != null
        ? Column(spacing: 18, children: [Text(whyNot(feed.wrong!), textAlign: TextAlign.center, style: type(17, 500, Hue.soft, 24)), MainButton('Try again', feed.more, icon: 'sync')])
        : feed.started ? Text('No photos here.', style: type(17, 500, Hue.soft)) : Wrap(spacing: gap, runSpacing: gap, children: [for (final r in const [1.5, .75, 1.4, 1.0, 1.6, .7]) Pulse(width: high * r, height: high, radius: 8)])))
      else SliverPadding(padding: EdgeInsets.fromLTRB(p.left, 0, p.right, 0), sliver: SliverVariedExtentList.builder(
        itemCount: lines.length, itemExtentBuilder: (i, _) => i >= lines.length ? null : lines[i].cells.isEmpty ? head - (lines[i].first ? 14 : 0) : lines[i].high + gap,
        itemBuilder: (context, i) {
          if (i > lines.length - 8 && !feed.end && feed.wrong == null) WidgetsBinding.instance.addPostFrameCallback((_) => feed.more());
          final l = lines[i];
          if (l.cells.isEmpty) {
            return Align(alignment: Alignment.bottomLeft, child: Padding(padding: const EdgeInsets.only(bottom: 12), child: Row(crossAxisAlignment: CrossAxisAlignment.baseline, textBaseline: TextBaseline.alphabetic, children: [
              Flexible(child: Semantics(header: true, child: Text(dayOf(l.day, now), maxLines: 1, overflow: TextOverflow.ellipsis, style: type(p.head, 600)))),
              if (named && !p.tall && l.album.isNotEmpty) Flexible(child: Padding(padding: const EdgeInsets.only(left: 12), child: Text(l.album, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(p.head * .8, 500, Hue.soft)))),
            ])));
          }
          return Align(alignment: Alignment.topLeft, child: Row(spacing: gap, children: [for (final (k, w) in l.cells) SizedBox(width: w.floorToDouble(), height: l.high, child: PhotoCell(feed.all[k], w, l.high, now: now, onTap: () => whole(context, PhotoScreen(feed, k)), hold: () => photoMenu(context, feed, k)))]));
        })),
      if (feed.all.isNotEmpty && feed.wrong != null) SliverToBoxAdapter(child: Padding(padding: const EdgeInsets.all(20), child: Center(child: Pill('Try again', feed.more)))),
      SliverToBoxAdapter(child: SizedBox(height: barSpace2(context))),
    ]);
  }
}

class PhotoCell extends StatelessWidget {
  const PhotoCell(this.photo, this.width, this.high, {super.key, required this.now, required this.onTap, this.hold});
  final Photo photo;
  final double width, high;
  final DateTime now;
  final VoidCallback onTap;
  final VoidCallback? hold;
  static const _sizes = [200, 300, 400, 600, 800];
  @override
  Widget build(BuildContext context) {
    final p = photo, need = high * MediaQuery.devicePixelRatioOf(context), url = p.picture(_sizes.firstWhere((s) => s >= need * .9, orElse: () => 800));
    return Press(label: '${p.video ? 'Video' : 'Photo'}, ${dayOf(p.taken, now)}${p.loved ? ', a favourite' : ''}', onTap: onTap, hold: hold, radius: 8, child: ClipRRect(borderRadius: BorderRadius.circular(8), child: Stack(fit: StackFit.expand, children: [
      Pic(url, width: width, wait: const Pulse(radius: 0), other: const ColoredBox(color: Hue.field, child: Center(child: Ic('image', color: Hue.dim)))),
      if (p.video) Positioned(right: 6, bottom: 6, child: Container(padding: const EdgeInsets.fromLTRB(6, 3, 8, 3), decoration: BoxDecoration(color: Hue.shade, borderRadius: BorderRadius.circular(10)), child: Row(mainAxisSize: MainAxisSize.min, spacing: 4, children: [const Ic('play', size: 12), if (p.length > Duration.zero) Text(timeOf(p.length), style: type(12, 600))]))),
      if (p.loved) const Positioned(left: 8, bottom: 8, child: Ic('heart_full', size: 16)),
    ])));
  }
}

/// Albums side by side.
class AlbumRow extends StatelessWidget {
  const AlbumRow(this.albums, {super.key, this.all, this.name = 'Albums'});
  final List<PhotoAlbum> albums;
  final String name;
  final VoidCallback? all;
  @override
  Widget build(BuildContext context) {
    final p = Frame(context), w = p.phone ? 170.0 : (236 * p.k).roundToDouble(), text = p.phone ? 15.0 : 16.0;
    return Padding(padding: EdgeInsets.only(bottom: p.phone ? 0 : 6), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Padding(padding: EdgeInsets.only(left: p.left), child: all == null ? Text(name, style: type(p.head, 600)) : Press(label: 'All albums', onTap: all, radius: 8, space: 6, child: Row(mainAxisSize: MainAxisSize.min, spacing: 8, children: [Text(name, style: type(p.head, 600)), Ic('right', size: p.head * .9, color: Hue.dim)]))),
      const SizedBox(height: 14),
      SizedBox(height: AlbumCard.height(context, w, text), child: ListView.separated(scrollDirection: Axis.horizontal, clipBehavior: Clip.none, padding: EdgeInsets.only(left: p.left, right: p.right), itemCount: albums.length, separatorBuilder: (_, _) => SizedBox(width: p.phone ? 12 : 20), itemBuilder: (_, i) => AlbumCard(albums[i], w, text))),
    ]));
  }
}

class AlbumCard extends StatelessWidget {
  const AlbumCard(this.album, this.width, this.text, {super.key});
  final PhotoAlbum album;
  final double width, text;
  static double height(BuildContext context, double w, double text) => (w * .5625).roundToDouble() + 10 + MediaQuery.textScalerOf(context).scale((text * 1.35).roundToDouble()) * 2 + 4;
  @override
  Widget build(BuildContext context) => SizedBox(width: width, child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
    Press(label: '${album.name}, ${photosOf(album.count)}', onTap: () => Go.to(context, AlbumPhotos(album)), radius: 12, lift: true, child: ClipRRect(borderRadius: BorderRadius.circular(12), child: SizedBox(width: width, height: (width * .5625).roundToDouble(), child: Pic(album.cover, width: width, wait: const Pulse(radius: 0), other: ColoredBox(color: tone(album.name), child: const Center(child: Ic('folder', color: Color(0xB3FFFFFF)))))))),
    const SizedBox(height: 10),
    ExcludeSemantics(child: Text(album.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(text, 600))),
    ExcludeSemantics(child: Text(photosOf(album.count), maxLines: 1, overflow: TextOverflow.ellipsis, style: type(text, 500, Hue.soft))),
  ]));
}

/// The name of a page that was opened, with a way back where no menu stands beside it.
Widget pageHead(BuildContext context, String name, {String under = '', List<Widget> end = const []}) {
  final p = Frame(context);
  return Padding(padding: EdgeInsets.fromLTRB(p.left, p.pad.top + (p.side ? 40 : 10), p.right, 24), child: Row(children: [
    if (!p.side) ...[Round('left', 'Back', () => Go.back(context)), const SizedBox(width: 16)],
    Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Semantics(header: true, child: Text(name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(p.side ? 34 : 26, 700, const Color(0xFFFFFFFF), p.side ? 40 : 31, -.4))), if (under.isNotEmpty) Text(under, style: type(15, 500, Hue.soft))])),
    for (final e in end) Padding(padding: const EdgeInsets.only(left: 10), child: e),
  ]));
}

/// What is in one album: the albums inside it, and its photos.
class AlbumPhotos extends StatefulWidget {
  const AlbumPhotos(this.album, {super.key});
  final PhotoAlbum album;
  @override
  State<AlbumPhotos> createState() => _AlbumPhotosState();
}

class _AlbumPhotosState extends State<AlbumPhotos> {
  late final home = atHome(LibraryOf.read(context), homeOf(LibraryOf.read(context)));
  late final feed = PhotoFeed(home, album: widget.album.id);
  List<PhotoAlbum> inside = const [];
  @override
  void initState() { super.initState(); home.albums(inside: widget.album.id).then((l) { if (mounted) setState(() => inside = l); }, onError: (_) {}); }
  @override
  void dispose() { feed.dispose(); super.dispose(); }

  @override
  Widget build(BuildContext context) => MusicPageFrame(light: '', name: '', child: ListenableBuilder(listenable: feed, builder: (context, _) => PhotoLines(feed, named: false, top: [
    SliverToBoxAdapter(child: pageHead(context, widget.album.name, under: photosOf(widget.album.count), end: [Round('play', 'Slide show', feed.all.isEmpty ? null : () => whole(context, PhotoScreen(feed, 0, play: true)))])),
    if (inside.isNotEmpty) SliverToBoxAdapter(child: AlbumRow(inside)),
  ])));
}

/// All albums, by name.
class AlbumsScreen extends StatefulWidget {
  const AlbumsScreen(this.home, {super.key});
  final AtHome home;
  @override
  State<AlbumsScreen> createState() => _AlbumsScreenState();
}

class _AlbumsScreenState extends State<AlbumsScreen> {
  List<PhotoAlbum>? all;
  Object? wrong;
  @override
  void initState() { super.initState(); _load(); }
  Future<void> _load() async { try { final l = await widget.home.albums(byName: true); if (mounted) setState(() { all = l; wrong = null; }); } catch (e) { if (mounted) setState(() => wrong = e); } }

  @override
  Widget build(BuildContext context) => MusicPageFrame(light: '', name: '', child: Builder(builder: (context) {
    final p = Frame(context), l = all, gap = p.phone ? 12.0 : 20.0, n = ((p.inner + gap) / ((p.phone ? 150 : 230) + gap)).floor().clamp(1, 12), w = ((p.inner - gap * (n - 1)) / n).floorToDouble(), text = p.phone ? 15.0 : 16.0;
    return CustomScrollView(slivers: [
      SliverToBoxAdapter(child: pageHead(context, 'Albums')),
      if (l == null) SliverToBoxAdapter(child: Center(child: wrong == null ? const Pulse(width: 120, height: 70) : Column(spacing: 18, children: [Text(whyNot(wrong!), style: type(17, 500, Hue.soft)), MainButton('Try again', _load, icon: 'sync')])))
      else SliverPadding(padding: EdgeInsets.fromLTRB(p.left, 0, p.right, p.pad.bottom + 28), sliver: SliverGrid.builder(itemCount: l.length, itemBuilder: (_, i) => AlbumCard(l[i], w, text),
        gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(crossAxisCount: n, crossAxisSpacing: gap, mainAxisSpacing: gap, mainAxisExtent: AlbumCard.height(context, w, text)))),
    ]);
  }));
}
