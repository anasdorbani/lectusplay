import 'dart:math';

import 'package:material_ui/material_ui.dart';

import '../go.dart';
import '../light.dart' show picture;
import '../look.dart';
import '../parts.dart';
import '../pixels.dart';
import 'front.dart' show Cinema;

const _white = Color(0xFFFFFFFF), _black = Color(0xFF000000), _dark = Color(0x80000000);

/// The measures of a page in depth: where its words begin, and how large it is drawn.
class Frame {
  Frame(BuildContext context) : size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), z = Sizes.of(context), room = Room.of(context);
  final Size size;
  final EdgeInsets pad;
  final Sizes z;
  final Room room;
  bool get phone => room == Room.phone;

  /// One column with the picture on top.
  bool get tall => size.width < 600 && size.height > size.width;

  /// A phone on its side.
  bool get flat => phone && !tall;

  /// The menu stands at the left.
  bool get side => room.aside(size) && !phone;
  double get left => side ? z.left + pad.left : room.side + pad.left;
  double get right => side ? z.right + pad.right : room.side + pad.right;
  double get inner => size.width - left - right;
  double get gap => phone ? 10 : z.gap;
  double get between => phone ? 28 : z.between * 1.25;
  double get head => phone ? 20 : z.head;
  double get k => phone ? 1 : z.k;
  double get words => tall ? 16 : flat ? 15 : z.words;
  double get button => tall ? 52 : flat ? 44 : 50 * z.k.clamp(.92, 1.2).toDouble();
}

/// The name of a title in large words, smaller when it is long; or as somebody drew it.
class BigName extends StatelessWidget {
  const BigName(this.name, {super.key, required this.size, this.logo = '', this.lines = 3});
  final String name, logo;
  final double size;
  final int lines;
  @override
  Widget build(BuildContext context) {
    final words = LayoutBuilder(builder: (context, b) {
      final scale = MediaQuery.textScalerOf(context);
      TextStyle at(double s) => type(s.roundToDouble(), 700, _white, (s * 1.1).roundToDouble(), -s * .016);
      bool fits(double s, int most) {
        final p = TextPainter(text: TextSpan(text: name, style: at(s)), textDirection: TextDirection.ltr, textScaler: scale, maxLines: most)..layout(maxWidth: b.maxWidth);
        // One very long word must not be cut in the middle either.
        final words = name.split(RegExp(r'\s+')).every((w) { final x = TextPainter(text: TextSpan(text: w, style: at(s)), textDirection: TextDirection.ltr, textScaler: scale)..layout(); final ok = x.width <= b.maxWidth; x.dispose(); return ok; });
        final ok = !p.didExceedMaxLines && words;
        p.dispose();
        return ok;
      }
      final s = fits(size, 1) ? size : [for (final f in const [.86, .74, .64, .54, .46]) size * f].firstWhere((s) => fits(s, 2), orElse: () => max(18, size * .42));
      return Semantics(header: true, child: Text(name, maxLines: lines, overflow: TextOverflow.ellipsis, style: at(s)));
    });
    if (logo.isEmpty) return words;
    return Semantics(header: true, label: name, excludeSemantics: true, child: ConstrainedBox(constraints: BoxConstraints(maxWidth: size * 9), child: _Drawn(logo, high: size * 1.7, other: words)));
  }
}

/// A drawn name as large as it may be; the plain one stands there while it is on its way, when it does not come, and when it cannot stand on black ([stands]).
class _Drawn extends StatefulWidget {
  const _Drawn(this.url, {required this.high, required this.other});
  final String url;
  final double high;
  final Widget other;
  @override
  State<_Drawn> createState() => _DrawnState();
}

class _DrawnState extends State<_Drawn> {
  bool good = false;
  @override
  void initState() { super.initState(); _ask(); }
  @override
  void didUpdateWidget(_Drawn old) { super.didUpdateWidget(old); if (old.url != widget.url) _ask(); }
  void _ask() {
    final url = widget.url, now = drawnNames.now(url);
    good = now ?? false;
    if (now == null) drawnNames.of(url).then((g) { if (mounted && g && url == widget.url) setState(() => good = true); });
  }
  @override
  Widget build(BuildContext context) => !good ? widget.other : Image(
    image: picture(widget.url), height: widget.high, fit: BoxFit.contain, alignment: Alignment.bottomLeft, gaplessPlayback: true, excludeFromSemantics: true, errorBuilder: (_, _, _) => widget.other,
    frameBuilder: (_, child, frame, now) => frame == null && !now ? widget.other : child);
}

/// The first screen of an episode or a person: a wide picture that melts into black, over it the name and what comes with it.
class DeepHead extends StatelessWidget {
  const DeepHead({super.key, required this.picture, this.above = '', required this.name, required this.lines, this.story, required this.buttons, this.corner = const [], this.aside, this.high = .46, this.lit = ''});
  final String picture, above, name, lit;

  /// Under the name, from top to bottom.
  final List<Widget> lines, buttons;
  final Widget? story;

  /// On a phone these stand at the top right.
  final List<Widget> corner;

  /// At the right of the buttons on a wide window.
  final Widget? aside;

  /// How much of a phone the picture takes.
  final double high;
  @override
  Widget build(BuildContext context) {
    final p = Frame(context), pad = p.pad, has = picture.isNotEmpty;
    final over = above.isEmpty ? null : Text(above, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(p.tall ? 15 : p.words, 600, Hue.soft));
    if (p.tall) {
      final high = has ? min<double>(420, p.size.height * this.high) : 0.0, top = max<double>(high - 116, max<double>(pad.top, 12) + 60);
      return Padding(padding: const EdgeInsets.only(bottom: 26), child: Stack(children: [
        if (has) Positioned(left: 0, right: 0, top: 0, height: high, child: Pic(picture, trim: true, align: const Alignment(0, -.4), other: const SizedBox.expand())),
        if (has) Positioned(left: 0, right: 0, top: 0, height: high + 2, child: const Fade(LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter, colors: [_dark, Color(0x00000000), Color(0x00000000), _black], stops: [0, .26, .42, 1]))),
        Positioned(left: 20, right: 20, top: max(pad.top, 12), child: Row(spacing: 10, children: [Round('left', 'Back', () => Go.back(context), inner: 22, color: _dark), const Spacer(), ...corner])),
        Padding(padding: EdgeInsets.fromLTRB(20, top, 20, 0), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          ?over, BigName(name, size: 36), const SizedBox(height: 8),
          for (final l in lines) Padding(padding: const EdgeInsets.only(bottom: 8), child: l),
          if (buttons.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 6), child: Row(spacing: 10, children: [Expanded(child: buttons.first), ...buttons.skip(1)])),
          if (story != null) Padding(padding: const EdgeInsets.only(top: 14), child: story),
        ])),
      ]));
    }
    final z = p.z, wide = min(650 * max<double>(1, z.k), p.inner * (has ? .62 : 1));
    return Stack(clipBehavior: Clip.none, children: [
      if (has) Positioned(right: 0, top: 0, width: p.size.width * .72, height: p.flat ? p.size.height : 640 * z.k, child: Cinema(picture)),
      ConstrainedBox(constraints: BoxConstraints(minWidth: p.size.width), child: Padding(padding: EdgeInsets.fromLTRB(p.left, pad.top + (p.flat ? 14 : 62 * z.k), p.right, p.flat ? 26 : 56 * z.k), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        // The menu at the left has its own way back.
        if (!p.side) Round('left', 'Back', () => Go.back(context), inner: 22, size: 46), SizedBox(height: p.flat ? 12 : 44 * z.k),
        SizedBox(width: wide, child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          ?over, BigName(name, size: p.flat ? 32 : z.name), SizedBox(height: p.flat ? 6 : 8),
          for (final l in lines) Padding(padding: EdgeInsets.only(bottom: p.flat ? 6 : 10), child: l),
          ?story,
        ])),
        if (buttons.isNotEmpty || aside != null) Padding(padding: EdgeInsets.only(top: p.flat ? 12 : 22 * z.k), child: Wrap(alignment: WrapAlignment.spaceBetween, runSpacing: 12, spacing: 24, children: [
          Wrap(spacing: 12, runSpacing: 10, children: buttons), ?aside,
        ])),
      ]))),
    ]);
  }
}
