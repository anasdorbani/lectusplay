import 'dart:async';
import 'dart:math';

import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../library_admin.dart';
import '../look.dart';
import '../parts.dart';
import '../strip.dart';
import 'care_parts.dart';
import 'devices.dart' show homeOf;
import 'services.dart' show thousands;

/// What the pages of the library of Home and of moving over share.

/// How these pages ask: `adminOf(context).scan()`.
LibraryAdmin adminOf(BuildContext context) => LibraryAdmin(homeOf(LibraryOf.read(context)));

/// Does something and says why it did not work. True when it worked.
Future<bool> doing(BuildContext context, Future<void> what, {String done = ''}) async {
  try { await what; } catch (e) { if (context.mounted) say(context, careWhy(e)); return false; }
  if (done.isNotEmpty && context.mounted) say(context, done);
  return true;
}

String many(int n, String one) => '${thousands(n)} $one${n == 1 ? '' : 's'}';

/// A page with one question: back, the question in large words, and what answers it. On phones [button] stays at the bottom with [note] over it.
class LibPage extends StatelessWidget {
  const LibPage(this.title, this.children, {super.key, this.right = const [], this.button, this.note = '', this.glow = false, this.most = 1120, this.head = true, this.middle = false});
  final String title, note;
  final List<Widget> children, right;
  final Widget? button;

  /// The purple light from above. [head] is false when the title stands somewhere in [children], [middle] puts them into the middle of the window.
  final bool glow, head, middle;
  final double most;

  static bool big(BuildContext context) => Room.of(context).big;
  @override
  Widget build(BuildContext context) {
    final room = Room.of(context), size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), side = room.aside(size), big = room.big;
    final left = pad.left + (side ? 104 : 20), end = pad.right + (side ? (room == Room.desk ? 90 : 28) : 20), low = !big && button != null;
    final words = Text(title, style: big ? type(room == Room.desk ? 44 : 38, 700, careWhite, room == Room.desk ? 52 : 46, -.7) : type(30, 700, careWhite, 38, -.4));
    final page = Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Expanded(child: LayoutBuilder(builder: (_, box) => SingleChildScrollView(padding: EdgeInsets.fromLTRB(left, max(pad.top, big ? 40 : 12), end, 24 + (low ? 0 : pad.bottom + 16)), child: Align(alignment: Alignment.topLeft, child: ConstrainedBox(constraints: BoxConstraints(maxWidth: most, minHeight: middle ? max(0, box.maxHeight - max(pad.top, big ? 40 : 12) - 40 - pad.bottom) : 0), child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch, mainAxisAlignment: middle ? MainAxisAlignment.spaceBetween : MainAxisAlignment.start, children: [
          Row(children: [Round('left', 'Back', () => Go.back(context), size: big ? 46 : 44), const Spacer(), ...[for (final (i, w) in right.indexed) Padding(padding: EdgeInsets.only(left: i == 0 ? 0 : 12), child: w)]]),
          if (head) Padding(padding: EdgeInsets.only(top: big ? 24 : 14, bottom: big ? 30 : 20), child: Semantics(header: true, child: words)),
          ...children,
          if (!low && button != null) Padding(padding: const EdgeInsets.only(top: 28), child: Wrap(spacing: 22, runSpacing: 14, crossAxisAlignment: WrapCrossAlignment.center, children: [button!, if (note.isNotEmpty) Text(note, style: type(15, 500, Hue.soft, 21))])),
          if (middle) const SizedBox(height: 46),
        ])))))),
      if (low) Padding(padding: EdgeInsets.fromLTRB(20, 10, 20, max(16, pad.bottom)), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: 14, children: [if (note.isNotEmpty) Text(note, textAlign: TextAlign.center, style: type(14, 500, Hue.soft, 19)), button!])),
    ]);
    final whole = side ? Beside(here: 'gear', child: page) : page;
    return Scaffold(body: glow ? Stack(fit: StackFit.expand, children: [const _Glow(), whole]) : whole);
  }
}

class _Glow extends StatelessWidget {
  const _Glow();
  @override
  Widget build(BuildContext context) => const RepaintBoundary(child: DecoratedBox(decoration: BoxDecoration(gradient: RadialGradient(
    center: Alignment(.3, -1.25), radius: .9, colors: [Color(0xB34C1D95), Color(0x994A1A92), Color(0x4D4A1A92), Color(0x144A1A92), Color(0x004A1A92)], stops: [0, .3, .58, .82, 1]))));
}

/// Tiles to choose one of: an icon (or a dot) above its name.
class Tiles extends StatelessWidget {
  const Tiles(this.all, this.onTap, {super.key, this.chosen = -1, this.high = 170, this.columns = 4});
  final List<(Widget, String)> all;
  final ValueChanged<int> onTap;
  final int chosen, columns;
  final double high;
  @override
  Widget build(BuildContext context) => LayoutBuilder(builder: (_, box) {
    final gap = box.maxWidth < 560 ? 12.0 : 16.0, w = (box.maxWidth - gap * (columns - 1)) / columns;
    return Wrap(spacing: gap, runSpacing: gap, children: [for (final (i, (icon, name)) in all.indexed) SizedBox(width: w.floorToDouble(), child: Press(label: name, chosen: chosen < 0 ? null : i == chosen, radius: 20, onTap: () => onTap(i), child: Container(
      constraints: BoxConstraints(minHeight: high), padding: EdgeInsets.all(high < 140 ? 16 : 22), decoration: BoxDecoration(color: i == chosen ? Hue.here : const Color(0x12FFFFFF), borderRadius: BorderRadius.circular(20)),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisAlignment: MainAxisAlignment.spaceBetween, children: [icon, SizedBox(height: high * .28), Text(name, style: type(high < 140 ? 17 : 19, 600, careWhite, 24))]))))]);
  });
}

/// A thin line that says how far something is.
class Bar extends StatelessWidget {
  const Bar(this.part, {super.key});
  final double part;
  @override
  Widget build(BuildContext context) => ClipRRect(borderRadius: BorderRadius.circular(2), child: Container(height: 3, color: const Color(0x33FFFFFF), alignment: Alignment.centerLeft, child: FractionallySizedBox(widthFactor: part.clamp(0, 1), heightFactor: 1, child: const ColoredBox(color: Hue.lilac))));
}

/// Hands on where the pictures of Home can be fetched; '' until it is known.
class PicturesOf extends StatefulWidget {
  const PicturesOf(this.build, {super.key});
  final Widget Function(BuildContext context, String Function(String at) of) build;
  @override
  State<PicturesOf> createState() => _PicturesOfState();
}

class _PicturesOfState extends State<PicturesOf> {
  String? base;
  @override
  void initState() {
    super.initState();
    unawaited(homeOf(LibraryOf.read(context)).base().then((b) { if (mounted) setState(() => base = b); }, onError: (_) {}));
  }
  @override
  Widget build(BuildContext context) => widget.build(context, (at) => at.isEmpty || at.startsWith('/') && base == null ? '' : pictureAt(base ?? '', at));
}
