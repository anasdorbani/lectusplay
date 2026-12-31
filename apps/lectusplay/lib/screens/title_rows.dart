import 'package:material_ui/material_ui.dart';

import '../browse.dart';
import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../outside.dart';
import '../parts.dart';
import 'options.dart';
import 'rows.dart';

/// The rows of a title's page that are about more than itself: what comes with it, and what it belongs to.

/// Plays it, or opens its page when it is only somewhere on the internet.
Future<void> playExtra(BuildContext context, Item item, Extra x) async {
  if (x.id.isEmpty) return Outside.trailer(context, item: item, url: x.url);
  await Go.extra(context, item, x);
}

/// Trailer and extras: pictures as wide as an episode's, with the play sign on them. Only when at least one of them plays here.
Strand? comesWith(BuildContext context, Item item, List<Extra> l, {required bool phone, required double k}) {
  if (!l.any((x) => x.id.isNotEmpty)) return null;
  final w = phone ? 220.0 : (268 * k).roundToDouble(), high = (w * 9 / 16).roundToDouble(), scale = MediaQuery.textScalerOf(context);
  return Strand(l.any((x) => x.kind == 'trailer') ? 'Trailer and extras' : 'Extras', id: 'extras', count: l.length, width: w, height: high + 10 + scale.scale(44), play: (i) => playExtra(context, item, l[i]), cell: (i, c) {
    final x = l[i];
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Press(label: [x.name, if (x.length.isNotEmpty) x.length, if (x.id.isEmpty) 'opens the browser'].join(', '), radius: 12, lift: true, lit: c.lit, node: c.node, onTap: () => playExtra(context, item, x), child: ClipRRect(borderRadius: BorderRadius.circular(12), child: SizedBox(width: w, height: high, child: Stack(fit: StackFit.expand, children: [
        Pic(x.picture.isEmpty ? item.wide : x.picture, width: w, trim: true, wait: const Pulse(radius: 0), other: ColoredBox(color: tone(x.name))),
        Center(child: Container(width: 40, height: 40, alignment: Alignment.center, decoration: const BoxDecoration(color: Hue.shade, shape: BoxShape.circle), child: Ic(x.id.isEmpty ? 'trailer' : 'play', size: 18))),
      ])))),
      const SizedBox(height: 10),
      SizedBox(width: w, child: ExcludeSemantics(child: Text(x.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 600, const Color(0xFFFFFFFF), 22)))),
      if (x.length.isNotEmpty) SizedBox(width: w, child: ExcludeSemantics(child: Text(x.length, maxLines: 1, style: type(14, 500, Hue.dim, 20)))),
    ]);
  });
}

/// The films it belongs to, in the order of the story; the name leads to their page.
Strand belongs(BuildContext context, Together s, {required double width, VoidCallback? open, ValueChanged<int>? lit, bool large = false}) {
  final lib = LibraryOf.of(context), scale = MediaQuery.textScalerOf(context), size = large ? 18.0 : 16.0;
  return Strand(open == null ? '' : s.name, id: 'set ${s.id} ${s.name}', count: s.items.length, width: width, height: width * 1.5 + 10 + scale.scale(size * 1.38 + 21) + 2, open: open, lit: lit, hold: (i) => options(context, s.items[i]), play: (i) => playItem(context, s.items[i]), cell: (i, c) {
    final x = s.items[i], seen = lib.pages.watchedAll(x.id), note = [if (x.year != null) '${x.year}', if (seen) 'seen'].join(', ');
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Poster(x, width: width, radius: large ? 14 : 10, said: note.isEmpty ? null : note, onTap: () => Go.title(context, x), hold: () => options(context, x), lit: c.lit, node: c.node),
      const SizedBox(height: 10),
      SizedBox(width: width, child: ExcludeSemantics(child: Text(x.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(size, 600, const Color(0xFFFFFFFF), size * 1.38)))),
      SizedBox(width: width, child: ExcludeSemantics(child: Text(note, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(large ? 16 : 14, 500, Hue.dim, 21)))),
    ]);
  });
}
