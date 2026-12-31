import 'package:material_ui/material_ui.dart';

import '../look.dart';
import '../music.dart';
import '../parts.dart';
import '../sound.dart';
import 'music_parts.dart';

/// The words of a song run along with it. A press on a line goes there.
class SungWords extends StatefulWidget {
  const SungWords(this.lines, {super.key, required this.size, required this.length, this.wait = false});
  final List<SungLine> lines;
  final double size;
  final Duration length;
  final bool wait;

  /// The line that is sung at [at], or -1 before the first and when nobody knows.
  static int at(List<SungLine> l, Duration at) => l.lastIndexWhere((x) => x.at != null && x.at! <= at);
  @override
  State<SungWords> createState() => _SungWordsState();
}

class _SungWordsState extends State<SungWords> {
  final scroll = ScrollController();
  late var keys = _keys();
  int now = -2;

  /// Somebody looks around: it does not pull them back for a while.
  DateTime away = DateTime(0);
  List<GlobalKey> _keys() => [for (final _ in widget.lines) GlobalKey()];

  @override
  void initState() { super.initState(); sound.addListener(_look); WidgetsBinding.instance.addPostFrameCallback((_) => _look()); }
  @override
  void didUpdateWidget(SungWords old) { super.didUpdateWidget(old); if (old.lines != widget.lines) { keys = _keys(); now = -2; WidgetsBinding.instance.addPostFrameCallback((_) => _look()); } }
  @override
  void dispose() { sound.removeListener(_look); scroll.dispose(); super.dispose(); }

  void _look() {
    if (!mounted) return;
    // A little early, as one reads before one sings.
    final n = SungWords.at(widget.lines, sound.position + const Duration(milliseconds: 250));
    if (n == now) return;
    final first = now == -2;
    setState(() => now = n);
    final c = n < 0 || n >= keys.length ? null : keys[n].currentContext;
    if (c == null || DateTime.now().isBefore(away)) return;
    Scrollable.ensureVisible(c, alignment: .36, duration: first || MediaQuery.disableAnimationsOf(context) ? Duration.zero : const Duration(milliseconds: 420), curve: Curves.easeOutCubic);
  }

  @override
  Widget build(BuildContext context) {
    if (widget.lines.isEmpty) return Center(child: Text(widget.wait ? '' : 'There are no words for this song.', style: type(17, 500, Hue.soft)));
    final timed = widget.lines.any((l) => l.at != null), z = widget.size;
    return ShaderMask(
      blendMode: BlendMode.dstIn, shaderCallback: (r) => const LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter, colors: [Color(0x00000000), Color(0xFF000000), Color(0xFF000000), Color(0x00000000)], stops: [0, .06, .88, 1]).createShader(r),
      child: Listener(
        onPointerMove: (_) => away = DateTime.now().add(const Duration(seconds: 4)), onPointerSignal: (_) => away = DateTime.now().add(const Duration(seconds: 4)),
        child: LayoutBuilder(builder: (_, b) => SingleChildScrollView(controller: scroll, padding: EdgeInsets.fromLTRB(8, 24, 8, timed ? b.maxHeight * .5 : 40), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          for (final (i, l) in widget.lines.indexed) if (l.text.trim().isEmpty) SizedBox(key: keys[i], height: z * .8) else Padding(key: keys[i], padding: EdgeInsets.symmetric(vertical: z * .27), child: Press(
            label: l.text, onTap: l.at == null ? null : () { away = DateTime(0); sound.seek(l.at!); }, radius: 8, space: 6, above: 0,
            child: AnimatedDefaultTextStyle(duration: const Duration(milliseconds: 220), style: type(z, 700, !timed || i == now ? const Color(0xFFFFFFFF) : i < now ? const Color(0x80FFFFFF) : const Color(0x6BFFFFFF), (z * 1.2).roundToDouble(), -z * .015), child: Text(l.text)))),
        ]))),
      ));
  }
}

/// What comes next. A row can be moved by its sign, and taken out.
class QueueList extends StatefulWidget {
  const QueueList({super.key});
  @override
  State<QueueList> createState() => _QueueListState();
}

class _QueueListState extends State<QueueList> {
  static const _high = 62.0;
  late final scroll = ScrollController(initialScrollOffset: sound.place * _high);
  @override
  void dispose() { scroll.dispose(); super.dispose(); }

  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: sound, builder: (context, _) {
    final l = sound.queue, at = sound.place;
    return ReorderableListView.builder(
      scrollController: scroll, buildDefaultDragHandles: false, padding: const EdgeInsets.fromLTRB(8, 8, 0, 30), itemCount: l.length, itemExtent: _high,
      proxyDecorator: (child, _, _) => Material(color: const Color(0xF01C1626), borderRadius: BorderRadius.circular(14), child: child),
      onReorderItem: sound.move,
      itemBuilder: (context, i) => Opacity(key: ValueKey('$i ${l[i].id}'), opacity: i < at ? .55 : 1, child: Row(children: [
        Expanded(child: SongRow(l[i], cover: true, by: true, big: false, here: i == at, onTap: () => sound.goTo(i))),
        Round('cross', 'Take out ${l[i].name}', () => sound.remove(i), color: const Color(0x00000000), ink: Hue.dim, inner: 18),
        ReorderableDragStartListener(index: i, child: Semantics(label: 'Move ${l[i].name}', child: const SizedBox.square(dimension: 44, child: Center(child: Ic('grip', size: 20, color: Hue.dim))))),
      ])));
  });
}
