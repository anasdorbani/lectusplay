import 'dart:math';

import 'package:flutter/rendering.dart' show RenderAbstractViewport;
import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../strip.dart';
import '../yours.dart';
import 'books.dart';
import 'depth_head.dart' show Frame;
import 'devices.dart' show homeOf;
import 'down_page.dart' show showDowns;
import 'library.dart';
import 'music_home.dart';
import 'photos.dart';
import 'podcasts.dart';

/// The place with the heart: My list, and what Home has of music, photos, books and podcasts, as large words on top. It opens where it was left.
class YoursScreen extends StatefulWidget {
  const YoursScreen({super.key});
  @override
  State<YoursScreen> createState() => _YoursScreenState();
}

class _YoursScreenState extends State<YoursScreen> {
  final seen = <String>{};
  final word = FocusNode();

  @override
  void didChangeDependencies() { super.didChangeDependencies(); final lib = LibraryOf.of(context); yours.look(lib, homeOf(lib)); }
  @override
  void dispose() { word.dispose(); super.dispose(); }

  void _choose(String k) {
    final lib = LibraryOf.read(context);
    switch (k) { case 'downloads': showDowns(context); case 'history': Go.history(context); default: lib.choose('yours', k); }
  }
  bool _up() { word.requestFocus(); return true; }

  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: yours, builder: (context, _) {
    final lib = LibraryOf.of(context);
    if (yours.kinds.isEmpty) return const LibraryScreen();
    final all = ['list', ...yours.kinds], kept = lib.choice('yours', 'list'), on = all.contains(kept) ? kept : 'list';
    seen..retainAll(all)..add(on);
    // Where the menu at the left has them all, a page only says which it is.
    final words = Strip.kinds(context).isEmpty ? all : [on];
    return IndexedStack(index: all.indexOf(on), sizing: StackFit.expand, children: [
      for (final k in all) KeyedSubtree(key: ValueKey('$k ${lib.me.id}'), child: !seen.contains(k) ? const SizedBox.shrink() : TickerMode(enabled: k == on, child: ExcludeFocus(excluding: k != on, child: _page(k, ([end = const []]) => YoursWords(words, on, _choose, node: k == on ? word : null, end: end))))),
    ]);
  });

  Widget _page(String k, Above above) => switch (k) {
    'music' => _Beside(MusicPage(above: above(), up: _up)),
    'photos' => _Beside(PhotosPage(above: above)),
    'books' => _Beside(BooksPage(above: above, up: _up)),
    'podcasts' => _Beside(PodcastsPage(above: above, up: _up)),
    _ => LibraryScreen(above: _Beside(above())),
  };
}

/// On a phone on its side the menu takes a little of the left.
class _Beside extends StatelessWidget {
  const _Beside(this.child);
  final Widget child;
  @override
  Widget build(BuildContext context) { final m = MediaQuery.of(context); return MediaQuery(data: Frame(context).flat ? m.copyWith(padding: m.padding.copyWith(left: m.padding.left + 52)) : m, child: child); }
}

/// Makes the words for the top of a page, with the buttons of that page at their end.
typedef Above = Widget Function([List<Widget> end]);

/// The large words. The chosen one stands first on a phone; the others are reached sideways.
class YoursWords extends StatefulWidget {
  const YoursWords(this.all, this.on, this.choose, {super.key, this.node, this.end = const []});
  final List<String> all;
  final String on;
  final ValueChanged<String> choose;
  final FocusNode? node;
  final List<Widget> end;
  @override
  State<YoursWords> createState() => _YoursWordsState();
}

class _YoursWordsState extends State<YoursWords> {
  final here = GlobalKey();
  @override
  void initState() { super.initState(); WidgetsBinding.instance.addPostFrameCallback((_) => _show()); }
  @override
  void didUpdateWidget(YoursWords old) { super.didUpdateWidget(old); if (old.on != widget.on || old.all.length != widget.all.length) WidgetsBinding.instance.addPostFrameCallback((_) => _show()); }
  void _show() {
    final c = here.currentContext;
    if (!mounted || c == null) return;
    final word = c.findRenderObject()!, at = Scrollable.of(c).position;
    final to = RenderAbstractViewport.of(word), first = to.getOffsetToReveal(word, 0).offset - Frame(context).left;
    // Elsewhere they move only when the word would not be seen.
    at.jumpTo((Frame(context).phone ? first : min(first, to.getOffsetToReveal(word, 1).offset + 60)).clamp(0, at.maxScrollExtent));
  }

  @override
  Widget build(BuildContext context) {
    final p = Frame(context), size = p.phone ? 30.0 : (34 * p.k).roundToDouble(), gap = p.phone ? 20.0 : 26.0;
    // On wide windows the menu at the left has these.
    final more = p.side || p.flat ? const <(String, String)>[] : [if (LibraryOf.of(context).downs.there) ('downloads', 'Downloads'), ('history', 'History')];
    Widget word(String k, String name) => Press(key: k == widget.on ? here : null, label: name, chosen: k == widget.on, node: k == widget.on ? widget.node : null, radius: 10, space: 6, onTap: () => widget.choose(k),
      child: Text(name, style: type(size, 700, k == widget.on ? const Color(0xFFFFFFFF) : const Color(0xFF6E6580), size * 1.24, -.4)));
    return Padding(padding: EdgeInsets.only(top: p.tall ? p.pad.top + 6 : p.pad.top + (p.phone ? 16 : 40 * p.k), bottom: p.phone ? 18 : 28), child: SizedBox(height: MediaQuery.textScalerOf(context).scale(size) * 1.24 + 12, child: Row(children: [Expanded(child: ShaderMask(
      blendMode: BlendMode.dstIn, shaderCallback: (r) => const LinearGradient(colors: [Color(0xFF000000), Color(0xFF000000), Color(0x00000000)], stops: [0, .88, 1]).createShader(r),
      child: SingleChildScrollView(scrollDirection: Axis.horizontal, padding: EdgeInsets.fromLTRB(p.left, 6, p.right + (p.tall ? p.inner * .6 : 0), 6), child: Row(spacing: gap, children: [for (final k in widget.all) word(k, Yours.names[k]!), for (final (k, n) in more) word(k, n)])))),
      for (final e in widget.end) Padding(padding: const EdgeInsets.only(left: 10), child: e), if (widget.end.isNotEmpty) SizedBox(width: p.right)])));
  }
}
