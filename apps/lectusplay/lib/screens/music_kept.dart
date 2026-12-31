import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../kept_music.dart';
import '../look.dart';
import '../music.dart';
import '../parts.dart';
import 'depth_head.dart' show Frame;
import 'down.dart' show DownRing;
import 'library.dart' show Choice, choose;
import 'music_album.dart';
import 'music_parts.dart';

/// How far several songs are together.
class KeptState {
  const KeptState(this.icon, this.words, {this.part, this.color = const Color(0xFFFFFFFF)});
  final String icon, words;

  /// While they come.
  final double? part;
  final Color color;

  /// [of] is how many there are, when that is known.
  static KeptState? over(List<KeptSong> l, String device, {int of = 0}) {
    if (l.isEmpty) return null;
    if (l.any((k) => k.moves)) { final p = l.fold(0.0, (a, k) => a + (k.here ? 1 : k.moves ? k.part : 0)) / l.length; return KeptState('', percent(p), part: p); }
    if (l.where((k) => k.state == DownState.failed).firstOrNull case final f?) return KeptState('alert', f.words.isEmpty ? 'It did not work' : f.words, color: Hue.wait);
    if (l.where((k) => !k.here).firstOrNull case final w?) return KeptState('clock', waitsFor(w.waits, w.words, device));
    return l.length < of ? KeptState('download', '${l.length} of $of are here') : KeptState('check', 'On this $device', color: Hue.good);
  }
}

/// Takes an album or a playlist along: an arrow, a ring while it comes, a tick when all of it is here.
class KeepButton extends StatelessWidget {
  const KeepButton(this.songs, {super.key, this.album, this.list, this.size = 44});
  final List<Song> songs;
  final Album? album;

  /// Its number and name.
  final (String, String)? list;
  final double size;

  List<KeptSong> _these(KeptMusic m) {
    if (list case (final id, _)) return m.ofList(id);
    final ids = {for (final s in songs) s.id};
    return [for (final k in m.all) if (k.about.own && ids.contains(k.song.id)) k];
  }

  @override
  Widget build(BuildContext context) {
    final m = music.kept;
    return ListenableBuilder(listenable: m, builder: (context, _) {
      final l = _these(m), n = KeptState.over(l, thisDevice(context), of: songs.length) ?? const KeptState('download', 'Download');
      void press() => _press(context, m, l);
      return n.part == null ? Round(n.icon, n.words, songs.isEmpty && l.isEmpty ? null : press, size: size, ink: n.color)
        : Named(n.words, child: Press(label: '${n.words}, stop', onTap: press, radius: size / 2, child: Container(width: size, height: size, alignment: Alignment.center, decoration: const BoxDecoration(color: Hue.glass, shape: BoxShape.circle), child: DownRing(n.part!, size: size * .5))));
    });
  }

  Future<void> _press(BuildContext context, KeptMusic m, List<KeptSong> l) async {
    final failed = l.any((k) => k.state == DownState.failed), here = l.every((k) => k.here);
    if (l.isEmpty || failed || here && l.length < songs.length) { await tried(context, () => m.take(songs, album: album, list: list)); return; }
    await dropKept(context, album?.name ?? list?.$2 ?? '', l, list: list?.$1);
  }
}

/// Stops what is on its way, and asks before something goes that is here.
Future<void> dropKept(BuildContext context, String name, List<KeptSong> l, {String? list}) async {
  final open = [for (final k in l) if (!k.here) k], device = thisDevice(context);
  final n = await choose(context, title: name, text: _facts(l), choices: [if (open.isNotEmpty) const Choice('Stop', icon: 'cross'), Choice('Take away from this $device', icon: 'trash')]);
  if (n == null) return;
  await music.kept.drop(n == 0 && open.isNotEmpty ? open : l, list: list);
}

String _facts(List<KeptSong> l) { final b = l.fold(0, (a, k) => a + (k.here ? k.bytes : 0)); return [countOf(l.length), if (b > 0) gigs(b)].join(', '); }

/// The line in Downloads for all songs, or nothing while there are none.
class KeptLine extends StatelessWidget {
  const KeptLine({super.key});
  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: music.kept, builder: (context, _) {
    final l = music.kept.all, n = KeptState.over(l, thisDevice(context));
    return l.isEmpty ? const SizedBox.shrink() : _Row('Music', [_facts(l), if (n != null && n.icon != 'check') n.words].join(', '), Four([for (final k in l) k.song], 46, icon: 'music'), onTap: () => Go.to(context, const KeptScreen()),
      end: const SizedBox(width: 44, child: Center(child: Ic('right', size: 20, color: Hue.soft))));
  });
}

/// The albums and playlists on this device.
class KeptScreen extends StatelessWidget {
  const KeptScreen({super.key});
  @override
  Widget build(BuildContext context) => MusicPageFrame(light: '', name: '', child: ListenableBuilder(listenable: music.kept, builder: (context, _) {
    final p = Frame(context), m = music.kept, device = thisDevice(context), albums = <String>{for (final k in m.all) if (k.about.own) k.song.albumId};
    Widget row(String name, String by, List<KeptSong> l, VoidCallback open, {String? list, String icon = 'music'}) {
      final n = KeptState.over(l, device)!, songs = [for (final k in l) k.song];
      return _Row(name, [if (by.isNotEmpty) by, _facts(l), if (n.icon != 'check') n.words].join(', '), list == null ? Cover(songs.first.cover, 56, name: name) : Four(songs, 56, name: name, icon: icon), onTap: open,
        end: Press(label: '$name, ${n.part != null ? 'stop' : 'more'}', radius: 22, onTap: () => dropKept(context, name, l, list: list), child: SizedBox.square(dimension: 44, child: Center(child: n.part != null ? DownRing(n.part!, size: 26) : Ic(n.icon, size: 22, color: n.color)))));
    }
    return ListView(padding: EdgeInsets.fromLTRB(p.left, p.pad.top + (p.side ? 40 : 10), p.right, p.pad.bottom + 28), children: [
      Row(children: [if (!p.side) ...[Round('left', 'Back', () => Go.back(context)), const SizedBox(width: 18)], Expanded(child: Semantics(header: true, child: Text('Music on this $device', style: type(p.side ? 34 : 28, 700, const Color(0xFFFFFFFF), 40, -.5))))]),
      const SizedBox(height: 24),
      if (m.all.isEmpty) Text('No songs are on this $device. The arrow on the page of an album or a playlist takes it along.', style: type(17, 500, Hue.soft, 24)),
      if (m.ofList(KeptMusic.hearts) case final l when l.isNotEmpty) row('Favourites', '', l, () => Go.to(context, const ListScreen('Favourites')), list: KeptMusic.hearts, icon: 'heart'),
      for (final MapEntry(:key, :value) in m.lists.entries) row(value, '', m.ofList(key), () => Go.to(context, ListScreen(value, id: key)), list: key),
      for (final id in albums) if (m.ofAlbum(id) case final l) () {
        final k = l.first, by = k.about.by.isEmpty ? k.song.by : k.about.by, a = Album(id: id, name: k.song.album, by: by, cover: k.song.cover, year: k.about.year);
        return row(a.name.isEmpty ? k.song.name : a.name, a.artist, l, () => Go.to(context, AlbumScreen(a)));
      }(),
    ]);
  }));
}

class _Row extends StatelessWidget {
  const _Row(this.name, this.words, this.picture, {required this.onTap, required this.end});
  final String name, words;
  final Widget picture, end;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) => Padding(padding: const EdgeInsets.only(bottom: 18), child: Row(children: [
    Expanded(child: Press(label: '$name, $words', radius: 10, onTap: onTap, child: Row(children: [
      picture, const SizedBox(width: 16),
      Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Text(name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(17, 600)), Text(words, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(15, 500, Hue.soft))])),
    ]))),
    const SizedBox(width: 8), end,
  ]));
}
