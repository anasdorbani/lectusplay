import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../music.dart' show music;
import '../parts.dart';
import '../pick.dart' show Folders;
import '../strip.dart';
import 'down.dart';
import 'music_kept.dart' show KeptLine;
import 'options.dart' show playItem;
import 'services.dart';

void showDowns(BuildContext context, [Item? show]) => Go.to(context, show == null ? const DownsScreen() : DownShowScreen(show));

/// Everything that is here or on its way, with the room it takes.
class DownsScreen extends StatelessWidget {
  const DownsScreen({super.key});
  @override
  Widget build(BuildContext context) {
    final d = LibraryOf.of(context).downs;
    return ListenableBuilder(listenable: d, builder: (context, _) {
      final device = thisDevice(context), rows = <Widget>[], shows = <String>{};
      for (final x in d.list) {
        if (x.episode == null) { rows.add(_Row(x.item, howFar(x, device), picture: x.picture, down: x)); } else if (shows.add(x.item.id)) { rows.add(_show(d, x.item, device)); }
      }
      for (final n in d.nexts) { if (shows.add(n.item.id)) rows.add(_show(d, n.item, device)); }
      return _Page('Downloads', gear: () => showRules(context), children: [
        RoomLine(d.room, device), const SizedBox(height: 22),
        const KeptLine(),
        if (rows.isEmpty && music.kept.all.isEmpty) Text('Nothing is on this $device yet. The arrow on the page of a film, an episode or an album takes it along.', style: type(17, 500, Hue.soft, 24)),
        ...rows,
        if (defaultTargetPlatform == TargetPlatform.iOS && d.list.any((x) => !x.here)) const Padding(padding: EdgeInsets.only(top: 18), child: IPhoneWords()),
      ]);
    });
  }

  Widget _show(Downs d, Item show, String device) {
    final l = d.ofShow(show), here = [for (final x in l) if (x.here) x], next = d.next(show), bytes = here.fold(0, (a, x) => a + x.bytes), n = l.length;
    final words = [next != null ? 'The next ${next.next} episodes' : '$n episode${n == 1 ? '' : 's'}', if (bytes > 0) gigs(bytes)].join(', ');
    return _Row(show, words, picture: l.firstOrNull?.picture ?? '', show: true);
  }
}

/// What an iPhone does and does not do while the app is closed.
class IPhoneWords extends StatelessWidget {
  const IPhoneWords({super.key});
  static const words = 'Keep LectusPlay open until your films are here. When you leave it, an iPhone stops the download after a short time. It goes on where it was when you open LectusPlay again. '
    'A film that Home has made ready can finish by itself, as long as you do not swipe the app away.';
  @override
  Widget build(BuildContext context) => Row(crossAxisAlignment: CrossAxisAlignment.start, spacing: 12, children: [const Ic('info', size: 20, color: Hue.dim), Expanded(child: Text(words, style: type(14, 500, Hue.soft, 20)))]);
}

/// How much of this device films take, and what is left.
class RoomLine extends StatelessWidget {
  const RoomLine(this.room, this.device, {super.key});
  final DownRoom room;
  final String device;
  @override
  Widget build(BuildContext context) {
    final all = room.used + room.free;
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: 8, children: [
      if (room.free >= 0) Far(all == 0 ? 0 : room.used / all, height: 6),
      Row(children: [
        Expanded(child: Text('Downloads, ${gigs(room.used)}', style: type(15, 600))),
        Text(!room.there ? 'The card is not there' : room.moving ? 'Moving your films' : room.free < 0 ? '' : '${gigs(room.free)} free', style: type(15, 500, room.there ? Hue.soft : Hue.wait)),
      ]),
    ]);
  }
}

class _Row extends StatelessWidget {
  const _Row(this.item, this.words, {this.picture = '', this.down, this.show = false});
  final Item item;
  final String words, picture;
  final Down? down;
  final bool show;
  @override
  Widget build(BuildContext context) {
    final d = down, lib = LibraryOf.read(context);
    void open() => show ? showDowns(context, item) : Go.title(context, item);
    void menu() { if (d != null) downMenu(context, d, play: () => playItem(context, item)); }
    return _Line(picture: picture.isNotEmpty ? picture : item.poster, width: 46, high: 69, name: item.name, words: words, onTap: open, hold: show ? null : menu,
      end: show ? const SizedBox(width: 44, child: Center(child: Ic('right', size: 20, color: Hue.soft))) : DownEnd(d!, onTap: d.moves ? () => lib.downs.away(d) : menu));
  }
}

/// The mark at the end of a row, which is also its button.
class DownEnd extends StatelessWidget {
  const DownEnd(this.d, {super.key, required this.onTap});
  final Down d;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) {
    final name = d.episode == null ? d.item.name : '${d.episode!.number}. ${d.episode!.name}';
    return Press(label: '$name, ${d.moves ? 'stop' : 'more'}', radius: 22, onTap: onTap, child: SizedBox.square(dimension: 44, child: Center(child: switch (d.state) {
      DownState.here => const Ic('check', size: 22, color: Hue.good), DownState.waits => const Ic('clock', size: 22, color: Hue.soft), DownState.failed => const Ic('alert', size: 22, color: Hue.wait), _ => DownRing(d.part, size: 28),
    })));
  }
}

class _Line extends StatelessWidget {
  const _Line({required this.picture, required this.width, required this.high, required this.name, required this.words, required this.onTap, this.hold, required this.end, this.part = 0});
  final String picture, name, words;
  final double width, high, part;
  final VoidCallback onTap;
  final VoidCallback? hold;
  final Widget end;
  @override
  Widget build(BuildContext context) => Padding(padding: const EdgeInsets.only(bottom: 18), child: Row(children: [
    Expanded(child: Press(label: '$name, $words', radius: 10, onTap: onTap, hold: hold, child: Row(children: [
      ClipRRect(borderRadius: BorderRadius.circular(8), child: SizedBox(width: width, height: high, child: Stack(fit: StackFit.expand, children: [
        Pic(picture, width: width, other: ColoredBox(color: tone(name))), if (part > 0 && part < 1) Positioned(left: 6, right: 6, bottom: 6, child: Far(part)),
      ]))),
      const SizedBox(width: 16),
      Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Text(name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(17, 600)), Text(words, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(15, 500, Hue.soft))])),
    ]))),
    const SizedBox(width: 8), end,
  ]));
}

/// The frame of these pages: beside the menu on wide windows, a column on the others.
class _Page extends StatelessWidget {
  const _Page(this.title, {required this.children, this.gear, this.trash, this.poster = ''});
  final String title, poster;
  final List<Widget> children;
  final VoidCallback? gear, trash;
  @override
  Widget build(BuildContext context) {
    final room = Room.of(context), size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), side = room.aside(size) && room != Room.phone, z = Sizes.of(context);
    final end = gear != null ? Round('gear', 'Size and Wi-Fi', gear, named: true) : trash != null ? Round('trash', 'Take all of it away', trash) : null;
    final name = Semantics(header: true, child: Text(title, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(34, 700, const Color(0xFFFFFFFF), 42, -.5)));
    final body = SingleChildScrollView(
      padding: EdgeInsets.fromLTRB((side ? z.left : room.side) + pad.left, side ? pad.top + 40 : pad.top + 12, room.side + pad.right, pad.bottom + 32),
      child: Align(alignment: side ? Alignment.topLeft : Alignment.topCenter, child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 760), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        if (side) Row(children: [Expanded(child: name), ?end]) else ...[Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, children: [Round('left', 'Back', () => Go.back(context), inner: 22), ?end]), const SizedBox(height: 14), name],
        const SizedBox(height: 26), ...children,
      ]))));
    return Scaffold(backgroundColor: const Color(0xFF000000), body: Beside(here: 'download', child: poster.isEmpty ? body : Lit(poster, name: title, strength: .6, child: body)));
  }
}

/// The episodes of one show that are here, and how many of the next ones always are.
class DownShowScreen extends StatelessWidget {
  const DownShowScreen(this.show, {super.key});
  final Item show;
  static const _many = {'None': 0, '1 episode': 1, '2 episodes': 2, '3 episodes': 3, '5 episodes': 5, '10 episodes': 10};

  @override
  Widget build(BuildContext context) {
    final d = LibraryOf.of(context).downs;
    return ListenableBuilder(listenable: d, builder: (context, _) {
      final device = thisDevice(context), l = d.ofShow(show), next = d.next(show), n = next?.next ?? 0, many = n == 0 ? 'None' : '$n episode${n == 1 ? '' : 's'}', seasons = {for (final x in l) x.episode!.season}.length > 1;
      return _Page(show.name, poster: l.firstOrNull?.picture ?? show.poster, trash: l.isEmpty && next == null ? null : () => _all(context, d, l), children: [
        Line('download', 'Always have the next', value: many, end: const Ic('right', size: 20, color: Hue.soft), onTap: () async {
          final to = _many[await pick(context, 'Always have the next', _many.keys.toList(), many)];
          if (to != null) await d.keep(show, to, seenGo: next?.seenGo ?? true);
        }),
        if (next != null) Line('trash', 'Take away what was seen', end: Toggle(next.seenGo), chosen: next.seenGo, onTap: () => d.keep(show, next.next, seenGo: !next.seenGo)),
        const SizedBox(height: 18),
        for (final x in l) _Line(
          picture: x.episode!.picture.isNotEmpty ? x.episode!.picture : x.picture, width: 104, high: 59, part: x.episode!.part, name: '${seasons ? 'S${x.episode!.season} ' : ''}${x.episode!.number}. ${x.episode!.name}',
          words: [if (x.episode!.minutes case final m?) spell(m), howFar(x, device)].join(', '), end: DownEnd(x, onTap: () => x.moves ? d.away(x) : _menu(context, x)), hold: () => _menu(context, x),
          onTap: () => x.here ? Go.play(context, item: show, episode: x.episode) : Go.episode(context, show, x.episode!)),
      ]);
    });
  }

  Future<void> _menu(BuildContext context, Down x) => downMenu(context, x, play: () => Go.play(context, item: show, episode: x.episode));
  Future<void> _all(BuildContext context, Downs d, List<Down> l) async {
    if (!await sure(context, 'Take all of it away?', '${show.name} is no longer on this ${thisDevice(context)}, and no new episodes come.', 'Take away')) return;
    await d.keep(show, 0);
    for (final x in l) { await d.away(x); }
    if (context.mounted) Go.back(context);
  }
}

/// How large, over which connection, how much room, and what goes by itself.
void showRules(BuildContext context) => panel<void>(context, 'Size and Wi-Fi', (_) => const _Rules());

class _Rules extends StatefulWidget {
  const _Rules();
  @override
  State<_Rules> createState() => _RulesState();
}

class _RulesState extends State<_Rules> {
  static const _most = {'All there is': 0, '5 GB': 5, '10 GB': 10, '25 GB': 25, '50 GB': 50, '100 GB': 100, '250 GB': 250}, _days = {'Never': 0, 'After a week': 7, 'After a month': 30, 'After 3 months': 90};
  late final Future<List<(String, String)>> places = LibraryOf.read(context).downs.places();
  static String _name(Map<String, int> m, int n, String other) => m.entries.where((e) => e.value == n).firstOrNull?.key ?? other;

  @override
  Widget build(BuildContext context) {
    final d = LibraryOf.of(context).downs, device = thisDevice(context);
    return ListenableBuilder(listenable: d, builder: (context, _) {
      final r = d.rules, most = _name(_most, r.most, '${r.most} GB'), days = _name(_days, r.days, 'After ${r.days} days');
      return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        for (var i = 0; i < 3; i++) SizeLine(i, on: i == r.size, onTap: () => d.set(r.but(size: i))),
        const Rule(8, 4),
        if (device != 'computer') Line('cloud', 'Only with Wi-Fi', end: Toggle(r.wifiOnly), chosen: r.wifiOnly, onTap: () => d.set(r.but(wifiOnly: !r.wifiOnly))),
        Line('disk', 'Room for films', value: most, onTap: () async { final to = _most[await pick(context, 'Room for films', _most.keys.toList(), most)]; if (to != null) d.set(d.rules.but(most: to)); }),
        Line('eye', 'Take away what was seen', end: Toggle(r.seenGo), chosen: r.seenGo, onTap: () => d.set(r.but(seenGo: !r.seenGo))),
        Line('timer', 'Take away films', value: days, onTap: () async { final to = _days[await pick(context, 'Take away films', _days.keys.toList(), days)]; if (to != null) d.set(d.rules.but(days: to)); }),
        FutureBuilder(future: places, builder: (context, l) => d.folders || (l.data?.isNotEmpty ?? false) ? Line('folder', 'Where they are', value: _where(l.data ?? const [], d.room.place), onTap: () => _move(l.data ?? const [])) : const SizedBox.shrink()),
        if (defaultTargetPlatform == TargetPlatform.iOS) const Padding(padding: EdgeInsets.only(top: 14), child: IPhoneWords()),
      ]);
    });
  }

  static String _where(List<(String, String)> l, String place) => l.where((p) => p.$2 == place).firstOrNull?.$1 ?? place.split(RegExp(r'[/\\]')).where((s) => s.isNotEmpty).lastOrNull ?? '';
  Future<void> _move(List<(String, String)> l) async {
    final d = LibraryOf.read(context).downs, now = _where(l, d.room.place);
    final to = l.isEmpty ? (await Folders.one.choose())?.path : l.where((p) => p.$1 == '').firstOrNull?.$2 ?? await pick(context, 'Where they are', [for (final p in l) p.$1], now).then((n) => l.where((p) => p.$1 == n).firstOrNull?.$2);
    if (to == null || to == d.room.place) return;
    final why = await d.move(to);
    if (why != null && mounted) say(context, why);
  }
}
