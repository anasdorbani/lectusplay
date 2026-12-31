import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../shell.dart' show barSpace;
import '../start.dart' show Who;
import 'down.dart';
import 'down_page.dart';
import 'options.dart' show playItem;

/// The top of Home while nobody answers: what is on this device. The rows below stay.
class DownHome extends StatelessWidget {
  const DownHome({super.key});
  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), d = lib.downs, device = thisDevice(context), room = Room.of(context), size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), space = barSpace(context), side = room.aside(size);
    final here = <String, Down>{for (final x in d.list) if (x.here && x.waits.isEmpty) x.item.id: x}, resume = [for (final r in lib.resume) if (here.containsKey(r.item.id) && (r.episode == null || (d.of(r.item, r.episode)?.here ?? false))) r], first = resume.firstOrNull;
    final left = side ? space.left : room.side + pad.left, w = room.big ? Sizes.of(context).poster : ((size.width - left - room.side - pad.right - 28) / 3).clamp(90.0, 116.0); // three in a row on a phone
    Item seen(Down x) => x.item.poster == x.picture || x.picture.isEmpty ? x.item : Item(id: x.item.id, kind: x.item.kind, name: x.item.name, poster: x.picture, year: x.item.year, versions: x.item.versions);
    Widget poster(Down x) {
      final r = lib.resume.where((r) => r.item.id == x.item.id).firstOrNull, show = x.episode != null;
      void menu() => show ? showDowns(context, x.item) : downMenu(context, x, play: () => playItem(context, x.item));
      return SizedBox(width: w, child: Column(crossAxisAlignment: CrossAxisAlignment.start, spacing: 8, children: [
        Poster(seen(x), width: w, part: r?.part, onTap: () => show ? showDowns(context, x.item) : Go.title(context, x.item), hold: menu),
        ExcludeSemantics(child: Text(x.item.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 600))),
      ]));
    }

    return TweenAnimationBuilder(tween: Tween(begin: MediaQuery.disableAnimationsOf(context) ? 1.0 : 0.0, end: 1.0), duration: const Duration(milliseconds: 420), curve: Curves.easeOut, builder: (_, v, child) => Opacity(opacity: v, child: child), child: Padding(padding: EdgeInsets.fromLTRB(left, pad.top + (room.big ? 32 : 14), room.side + pad.right, 34), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      if (!side) Row(children: [const Logo(height: 26), const Spacer(), const Who(size: 44)]),
      SizedBox(height: side ? 6 : 26),
      Semantics(container: true, liveRegion: true, child: Row(spacing: 12, children: [const Ic('unplug', size: 22, color: Hue.soft), Flexible(child: Text(here.isEmpty ? 'Not connected. Nothing is on this $device yet.' : 'Not connected. These play anyway.', style: type(16, 600, Hue.soft)))])),
      if (first != null) Padding(padding: const EdgeInsets.only(top: 26), child: _Continue(first, seen(d.of(first.item, first.episode) ?? here[first.item.id]!), room.big ? w * 1.25 : 130)),
      if (here.isNotEmpty) ...[
        const SizedBox(height: 32), Semantics(header: true, child: Text('On this $device', style: type(20, 700))), const SizedBox(height: 14),
        Wrap(spacing: 14, runSpacing: 22, children: [for (final x in here.values) poster(x)]),
      ],
    ])));
  }
}

class _Continue extends StatelessWidget {
  const _Continue(this.r, this.item, this.width);
  final Resume r;
  final Item item;
  final double width;
  @override
  Widget build(BuildContext context) {
    final e = r.episode, left = r.left > 0 ? '${spell(r.left)} left' : '';
    return Row(spacing: 20, children: [
      ExcludeSemantics(child: ClipRRect(borderRadius: BorderRadius.circular(12), child: SizedBox(width: width, height: width * 1.5, child: Pic(item.poster, width: width, other: ColoredBox(color: tone(item.name)))))),
      Flexible(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(e?.name ?? item.name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(26, 700, const Color(0xFFFFFFFF), 32)),
        Text([if (e != null) item.name, if (left.isNotEmpty) left].join(', '), maxLines: 2, overflow: TextOverflow.ellipsis, style: type(15, 500, Hue.soft)),
        const SizedBox(height: 16), MainButton('Continue', () => Go.play(context, item: r.item, episode: e), height: 50),
      ])),
    ]);
  }
}
