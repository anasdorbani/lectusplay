import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../browse.dart';
import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../strip.dart';
import 'depth_head.dart';
import 'library.dart' show Choice, choose;
import 'options.dart' show resumeOf;
import 'rows.dart';
import 'title_rows.dart';

/// Films that belong together, in the order of the story. The large button plays the next one that is not seen.
class CollectionScreen extends StatefulWidget {
  const CollectionScreen(this.set, {super.key});
  final Together set;
  @override
  State<CollectionScreen> createState() => _CollectionScreenState();
}

class _CollectionScreenState extends State<CollectionScreen> {
  final strands = GlobalKey<StrandsState>(), play = FocusNode();
  int? over; // under the highlight
  Together get set => widget.set;

  @override
  void dispose() { play.dispose(); super.dispose(); }

  KeyEventResult _key(FocusNode _, KeyEvent k) {
    if (k is KeyUpEvent || k.logicalKey != LogicalKeyboardKey.arrowDown || (strands.currentState?.hasFocus ?? true)) return KeyEventResult.ignored;
    return strands.currentState!.focus() ? KeyEventResult.handled : KeyEventResult.ignored;
  }

  Future<void> _more() async {
    final lib = LibraryOf.read(context), all = set.items.every((i) => lib.pages.watchedAll(i.id));
    final n = await choose(context, title: set.name, choices: [Choice(all ? 'Mark all as not watched' : 'Mark all as watched', icon: 'check')]);
    if (n == null || !mounted) return;
    for (final i in set.items) {
      if (lib.pages.watchedAll(i.id) != all) continue;
      final l = [if (i.kind == Kind.show) for (var s = 1; s <= i.seasons; s++) ...await lib.episodes(i, s).catchError((_) => const <Episode>[])];
      lib.pages.mark(i, !all, episodes: l);
    }
  }

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), p = Frame(context), next = set.next(lib.pages.watchedAll), kept = set.items.every((i) => lib.saved(i.id)), going = resumeOf(lib, next.id) != null;
    final width = p.phone ? 164.0 : (p.z.poster * 1.42).roundToDouble(), more = Round('more', 'More', _more, size: p.tall ? 44 : p.button, inner: p.tall ? 22 : p.button * .44);
    final page = Strands([belongs(context, set, width: width, large: true, lit: (i) { if (over != i) setState(() => over = i); })],
      key: strands, left: p.left, right: p.right, gap: p.phone ? 12 : p.gap * 1.3, between: p.between, head: p.head, bottom: p.pad.bottom + 28, up: () { play.requestFocus(); return true; },
      above: DeepHead(
        picture: '', name: set.name, corner: [more],
        lines: [Text(set.line, style: type(p.tall ? 16 : p.words, 600))],
        story: set.about.isEmpty ? null : Text(set.about, maxLines: 3, overflow: TextOverflow.ellipsis, style: type(p.tall ? 16 : p.words, 500, Hue.soft, p.tall ? 23 : (p.words * 1.45).roundToDouble())),
        buttons: [
          MainButton('${going ? 'Continue' : 'Play'} ${next.name}', () => Go.play(context, item: next), height: p.tall ? 52 : p.button, node: play),
          Round(kept ? 'heart_full' : 'heart', kept ? 'Remove all from my list' : 'Save all to my list', () { for (final i in set.items) { lib.save(i.id, !kept); } }, size: p.tall ? 52 : p.button, inner: p.tall ? 22 : p.button * .44),
          if (!p.tall) more,
        ]));
    final lights = set.items[over ?? set.items.indexOf(next)];
    return Scaffold(backgroundColor: const Color(0xFF000000), body: Beside(here: next.kind == Kind.show ? 'shows' : 'film', child: Focus(canRequestFocus: false, skipTraversal: true, onKeyEvent: _key, child: Lit(lights.poster, name: lights.name, strength: .7, child: page))));
  }
}
