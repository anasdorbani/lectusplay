import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../listen.dart';
import '../look.dart';
import '../music.dart';
import '../parts.dart';
import '../sound.dart';
import 'library.dart' show Choice, choose;
import 'music_album.dart';
import 'music_artist.dart';
import 'services.dart' show typed;

/// A cover. Without a picture it has a colour of its own, always the same one.
class Cover extends StatelessWidget {
  const Cover(this.url, this.size, {super.key, this.name = '', this.round = false, this.radius, this.icon = 'music'});
  final String url, name, icon;
  final double size;
  final double? radius;

  /// An artist.
  final bool round;
  @override
  Widget build(BuildContext context) {
    final plain = ColoredBox(color: tone(name), child: Center(child: Ic(icon, size: size * .36, color: const Color(0xB3FFFFFF))));
    return ClipRRect(borderRadius: BorderRadius.circular(round ? size / 2 : radius ?? size * .05 + 4), child: SizedBox.square(dimension: size, child: url.isEmpty ? plain : Pic(url, width: size, other: plain)));
  }
}

/// The picture of a list: the covers of its first four albums.
class Four extends StatelessWidget {
  const Four(this.songs, this.size, {super.key, this.name = '', this.icon = 'music'});
  final List<Song> songs;
  final double size;
  final String name, icon;
  @override
  Widget build(BuildContext context) {
    final l = <String>{for (final s in songs) if (s.cover.isNotEmpty) s.cover}.take(4).toList();
    if (l.length < 4) return Cover(l.firstOrNull ?? '', size, name: name, icon: icon);
    Widget two(int i) => Row(children: [for (final u in l.sublist(i, i + 2)) Cover(u, size / 2, radius: 0)]);
    return ClipRRect(borderRadius: BorderRadius.circular(size * .05 + 4), child: SizedBox.square(dimension: size, child: Column(children: [two(0), two(2)])));
  }
}

/// A picture with its name under it, one of many.
class Named2 extends StatelessWidget {
  const Named2(this.name, this.sub, this.picture, {super.key, required this.width, required this.onTap, this.hold, this.node, this.lit, this.middle = false, this.text = 15});
  final String name, sub;
  final Widget picture;
  final double width, text;
  final VoidCallback onTap;
  final VoidCallback? hold;
  final FocusNode? node;
  final ValueChanged<bool>? lit;
  final bool middle;

  /// How high one is, for a row of them.
  static double high(double width, double text, {bool sub = true}) => width + 12 + (text * 1.35).roundToDouble() * (sub ? 2 : 1) + 2;
  @override
  Widget build(BuildContext context) => SizedBox(width: width, child: Column(crossAxisAlignment: middle ? CrossAxisAlignment.center : CrossAxisAlignment.start, children: [
    Press(label: [name, sub].where((s) => s.isNotEmpty).join(', '), onTap: onTap, hold: hold, node: node, lit: lit, lift: true, radius: middle ? width / 2 : width * .05 + 4, child: picture),
    const SizedBox(height: 12),
    ExcludeSemantics(child: Text(name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(text, 600))),
    if (sub.isNotEmpty) ExcludeSemantics(child: Text(sub, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(text, 500, Hue.soft))),
  ]));
}

/// One song in a list. The one that plays is lilac, with a sign in place of its number.
class SongRow extends StatelessWidget {
  const SongRow(this.song, {super.key, required this.onTap, this.number, this.cover = false, this.by = false, this.more, this.here, this.big = true});
  final Song song;
  final VoidCallback onTap;
  final VoidCallback? more;
  final int? number;

  /// With its cover in place of the number; [by]: with who plays it.
  final bool cover, by, big;

  /// Whether it plays; without it [sound] knows.
  final bool? here;
  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: Listenable.merge([sound, music.kept]), builder: (context, _) {
    final on = here ?? sound.song?.id == song.id, ink = on ? Hue.lilac : const Color(0xFFFFFFFF), size = big ? 17.0 : 16.0, kept = music.kept.at(song.id)?.here ?? false;
    return Row(children: [
      Expanded(child: Press(label: [song.name, song.artist, span(song.length), if (kept) 'on this ${thisDevice(context)}'].join(', '), onTap: onTap, hold: more, chosen: on ? true : null, radius: 12, space: 4, above: 0, child: SizedBox(height: by || cover ? 62 : 54, child: Row(children: [
        if (cover) Cover(song.cover, 44, name: song.album, radius: 8) else SizedBox(width: 26, child: Center(child: on ? const Ic('sound', size: 20, color: Hue.lilac) : Text('${number ?? ''}', style: type(16, 500, Hue.dim)))),
        const SizedBox(width: 16),
        Expanded(child: Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(song.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(size, 600, ink)),
          if (by && song.artist.isNotEmpty) Text(song.artist, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(size - 2, 500, Hue.soft)),
        ])),
        if (song.loved) const Padding(padding: EdgeInsets.only(left: 10), child: Ic('heart_full', size: 16, color: Hue.dim)),
        if (kept) const Padding(padding: const EdgeInsets.only(left: 10), child: Ic('check', size: 16, color: Hue.dim)),
        const SizedBox(width: 12), Text(span(song.length), style: type(size - 2, 500, Hue.soft)),
      ])))),
      if (more != null) Padding(padding: const EdgeInsets.only(left: 4), child: Round('more', 'More about ${song.name}', more, color: const Color(0x00000000), ink: Hue.dim)),
    ]);
  });
}

/// Plays songs, and remembers the album or list they are from.
void playSongs(BuildContext context, List<Song> l, {int from = 0, bool mix = false, bool album = false, String id = ''}) {
  if (l.isEmpty) return;
  if (id.isNotEmpty) Lately.add(LibraryOf.read(context), id);
  unawaited(sound.play(l, from: from, mix: mix, album: album && !mix));
}

/// Does something with Home, and says in plain words when it could not be.
Future<bool> tried(BuildContext context, Future<void> Function() what) async {
  try { await what(); return true; } catch (e) { if (context.mounted) say(context, whyNot(e)); return false; }
}

/// What can be done with a song. [out] takes it out of the list it is shown in, [changed] hears that its heart is another.
Future<void> songMenu(BuildContext context, Song s, {VoidCallback? out, String outName = '', VoidCallback? changed, bool album = true, bool queued = false}) async {
  final by = s.by.where((b) => b.id.isNotEmpty).firstOrNull;
  final m = music.kept, k = m.at(s.id);
  final all = <(Choice, FutureOr<void> Function())>[
    if (!queued) (const Choice('Play next', icon: 'next'), () { sound.add([s], next: true); say(context, '${s.name} comes next.'); }),
    if (!queued) (const Choice('Add to the queue', icon: 'queue'), () { sound.add([s]); say(context, '${s.name} is in the queue.'); }),
    (Choice(s.loved ? 'Not a favourite any more' : 'Favourite', icon: s.loved ? 'heart_full' : 'heart'), () async { if (await tried(context, () => music.love(s.id, !s.loved))) changed?.call(); }),
    (const Choice('Add to a playlist', icon: 'plus'), () => addToList(context, [s])),
    if (m.there && !(k?.about.own ?? false)) (const Choice('Download', icon: 'download'), () => tried(context, () => m.take([s]))),
    if (k != null && k.about.own) (Choice(k.here ? 'Take away from this ${thisDevice(context)}' : 'Stop the download', icon: k.here ? 'trash' : 'cross'), () => m.drop([k])),
    if (out != null) (Choice(outName, icon: 'trash'), out),
    if (album && s.albumId.isNotEmpty) (Choice(s.album, icon: 'music'), () async {
      Album? a;
      if (await tried(context, () async => a = await music.albumOf(s.albumId)) && a != null && context.mounted) await Go.to(context, AlbumScreen(a!));
    }),
    if (by != null) (Choice(by.name, icon: 'person'), () => Go.to(context, ArtistScreen(Artist(id: by.id, name: by.name)))),
  ];
  final n = await choose(context, title: s.name, text: s.artist, choices: [for (final a in all) a.$1]);
  if (n != null && context.mounted) await all[n].$2();
}

/// Asks for one of the playlists, or the name of a new one.
Future<void> addToList(BuildContext context, List<Song> songs) async {
  var lists = const <SongList>[];
  if (!await tried(context, () async => lists = await music.lists()) || !context.mounted) return;
  final n = await choose(context, title: 'Add to a playlist', choices: [const Choice('New playlist', icon: 'plus'), for (final l in lists) Choice(l.name, note: countOf(l.songs.length))]);
  if (n == null || !context.mounted) return;
  if (n == 0) return newList(context, songs);
  final l = lists[n - 1];
  if (await tried(context, () => music.addTo(l.id, songs)) && context.mounted) say(context, songs.length == 1 ? '${songs.first.name} is in ${l.name}.' : '${countOf(songs.length)} are in ${l.name}.');
}

Future<void> newList(BuildContext context, List<Song> songs) => typed(context, 'New playlist', [('Name', '', false)], (f) async {
  if (f.first.isEmpty) return 'Give it a name.';
  final id = await music.makeList(f.first, songs.take(50).toList());
  if (songs.length > 50) await music.addTo(id, songs.sublist(50));
  return null;
}, button: 'Make it');

String countOf(int n) => '$n song${n == 1 ? '' : 's'}';

/// Loads something for a page, shows that it is on its way, and offers to try again when it does not come.
class Loaded<T> extends StatefulWidget {
  const Loaded(this.load, this.build, {super.key});
  final Future<T> Function() load;
  final Widget Function(BuildContext context, T? value, Future<void> Function() again) build;
  @override
  State<Loaded<T>> createState() => _LoadedState<T>();
}

class _LoadedState<T> extends State<Loaded<T>> {
  T? value;
  String? wrong;
  @override
  void initState() { super.initState(); _load(); }
  Future<void> _load() async {
    try { final v = await widget.load(); if (mounted) setState(() { value = v; wrong = null; }); } catch (e) { if (mounted) setState(() => wrong = whyNot(e)); }
  }

  @override
  Widget build(BuildContext context) => value == null && wrong != null
    ? Center(child: Padding(padding: const EdgeInsets.all(32), child: Column(mainAxisSize: MainAxisSize.min, spacing: 18, children: [
        Text(wrong!, textAlign: TextAlign.center, style: type(17, 500, Hue.soft, 24)), MainButton('Try again', () { setState(() => wrong = null); _load(); }, icon: 'sync')])))
    : widget.build(context, value, _load);
}
