import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_svg/flutter_svg.dart';

import 'data.dart';
import 'icons.dart';
import 'light.dart';
import 'look.dart';
import 'pixels.dart';
import 'screens/player_line.dart' show Waiting;

export 'light.dart' show Lit, Pulse, tone;

/// One of LectusPlay's icons, see lib/icons.dart for the names.
class Ic extends StatelessWidget {
  const Ic(this.name, {super.key, this.size = 24, this.color = const Color(0xFFFFFFFF)});
  final String name;
  final double size;
  final Color color;
  @override
  Widget build(BuildContext context) => SvgPicture.string(icons[name]!, width: size, height: size, colorFilter: ColorFilter.mode(color, BlendMode.srcIn), excludeFromSemantics: true);
}

class Logo extends StatelessWidget {
  const Logo({super.key, this.height = 28, this.name = true});
  final double height;
  final bool name;
  @override
  Widget build(BuildContext context) => SvgPicture.string(name ? wordmark : sofa, height: height, semanticsLabel: 'LectusPlay');
}

OverlayEntry? _said;

/// One plain sentence at the bottom of the screen, for a few seconds.
void say(BuildContext context, String words) {
  _said?.remove();
  late final OverlayEntry e;
  Overlay.of(context, rootOverlay: true).insert(e = _said = OverlayEntry(builder: (_) => _Said(words, over: () { if (_said == e) { _said = null; e.remove(); } })));
}

class _Said extends StatefulWidget {
  const _Said(this.words, {required this.over});
  final String words;
  final VoidCallback over;
  @override
  State<_Said> createState() => _SaidState();
}

class _SaidState extends State<_Said> with SingleTickerProviderStateMixin {
  late final shown = AnimationController(vsync: this, duration: const Duration(milliseconds: 180))..forward();
  late final Timer time;
  @override
  void initState() { super.initState(); time = Timer(const Duration(seconds: 4), () => shown.reverse().whenComplete(widget.over)); }
  @override
  void dispose() { time.cancel(); shown.dispose(); super.dispose(); }
  @override
  Widget build(BuildContext context) => Positioned(left: 20, right: 20, bottom: MediaQuery.paddingOf(context).bottom + (Room.of(context).big ? 32 : 112), child: IgnorePointer(child: FadeTransition(opacity: shown, child: Center(child: Container(
    constraints: const BoxConstraints(maxWidth: 480), padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 12), decoration: BoxDecoration(color: Hue.sheet, borderRadius: BorderRadius.circular(22), border: Border.all(color: Hue.rule)),
    child: Semantics(liveRegion: true, child: Text(widget.words, textAlign: TextAlign.center, style: type(15, 600))))))));
}

/// While the arrows are used, a pointer that lies still under a moving page takes nothing over; it counts again once it moves.
abstract final class Pointer { static bool rests = false; }

/// Anything that can be pressed: works with touch, mouse and keyboard, dips a little while pressed, white ring for the keyboard.
/// With [lift] it is one of many pictures: the pointer takes the highlight along, so there is only ever one, and [lit] hears of it.
class Press extends StatefulWidget {
  const Press({super.key, required this.onTap, required this.child, this.label, this.radius = 14, this.hold, this.chosen, this.lift = false, this.space = 0, this.above, this.lit, this.node, this.autofocus = false});
  final VoidCallback? onTap, hold;
  final Widget child;
  final String? label;
  final double radius;
  final bool? chosen;
  final bool lift, autofocus;

  /// For words without a ground of their own: the ring keeps so far away from them, and nothing grows or moves.
  final double space;

  /// The same above and below, when lines stand close to each other there.
  final double? above;
  final ValueChanged<bool>? lit;
  final FocusNode? node;
  @override
  State<Press> createState() => _PressState();
}

class _PressState extends State<Press> {
  bool down = false, ring = false, over = false, on = false;
  FocusNode? own;
  FocusNode get node => widget.node ?? (own ??= FocusNode());
  @override
  void dispose() { own?.dispose(); super.dispose(); }

  /// Somebody is typing: the pointer must not take the keyboard away.
  static bool get _typing => FocusManager.instance.primaryFocus?.context?.findAncestorWidgetOfExactType<EditableText>() != null;
  void _over(bool v) {
    if (v == over || !mounted) return;
    setState(() => over = v);
    if (widget.lift && v) { if (!_typing) node.requestFocus(); _lit(true); } else if (widget.lift && !node.hasFocus) { _lit(false); }
  }

  void _lit(bool v) { if (v != on) { on = v; widget.lit?.call(v); } }

  @override
  Widget build(BuildContext context) {
    final lift = widget.lift && widget.onTap != null, high = ring || lift && over, still = widget.space > 0;
    return Semantics(
      button: true, label: widget.label, selected: widget.chosen, excludeSemantics: widget.label != null, onTap: widget.onTap, onLongPress: widget.hold,
      child: MouseRegion(
        onEnter: (_) { if (!Pointer.rests) _over(true); }, onHover: (_) { Pointer.rests = false; _over(true); }, onExit: (_) => _over(false),
        child: FocusableActionDetector(
          enabled: widget.onTap != null, focusNode: node, autofocus: widget.autofocus,
          mouseCursor: SystemMouseCursors.click,
          onShowFocusHighlight: (v) => setState(() => ring = v),
          onFocusChange: (v) { if (lift) _lit(v || over); },
          actions: {ActivateIntent: CallbackAction<ActivateIntent>(onInvoke: (_) => widget.onTap?.call())},
          child: GestureDetector(
            behavior: HitTestBehavior.opaque, onTap: widget.onTap, onLongPress: widget.hold, onSecondaryTap: widget.hold,
            onTapDown: (_) => setState(() => down = true), onTapUp: (_) => setState(() => down = false), onTapCancel: () => setState(() => down = false),
            child: AnimatedScale(
              scale: still ? 1 : down ? .97 : lift && high ? 1.03 : 1, duration: Duration(milliseconds: lift ? 150 : 120), curve: Curves.easeOut,
              child: AnimatedOpacity(
                opacity: still && down ? .7 : over && !down && !lift ? .86 : 1, duration: const Duration(milliseconds: 120),
                child: lift || still
                  ? CustomPaint(foregroundPainter: high ? _Ring(widget.radius, widget.space, widget.above) : null, child: widget.child)
                  : DecoratedBox(
                      position: DecorationPosition.foreground,
                      decoration: BoxDecoration(borderRadius: BorderRadius.circular(widget.radius), border: ring ? Border.all(color: const Color(0xFFFFFFFF), width: 3, strokeAlign: BorderSide.strokeAlignOutside) : null),
                      child: widget.child))))),
      ));
  }
}

/// The highlight: a white ring around a picture, with a little air between.
class _Ring extends CustomPainter {
  const _Ring(this.radius, [this.space = 0, double? above]) : above = above ?? space;
  final double radius, space, above;
  @override
  void paint(Canvas canvas, Size size) => canvas.drawRRect(RRect.fromRectAndRadius(EdgeInsets.symmetric(horizontal: 4.5 + space, vertical: 4.5 + above).inflateRect(Offset.zero & size), Radius.circular(radius + 4.5)), Paint()..style = PaintingStyle.stroke..strokeWidth = 3..color = const Color(0xFFFFFFFF)..isAntiAlias = true);
  @override
  bool shouldRepaint(_Ring old) => old.radius != radius || old.space != space || old.above != above;
}

/// Icons everybody knows. They never show their name.
const _plain = {'search', 'home', 'gear', 'back', 'left', 'remove', 'play', 'pause', 'next', 'previous', 'back10', 'forward10', 'full', 'corner'};

/// Shows the name of what it holds after 350 ms of pointing at it or of having the keyboard's highlight, above it or at its right side ([beside]).
/// With a finger the name comes with a long press. It never takes room or presses.
class Named extends StatefulWidget {
  const Named(this.name, {super.key, required this.child, this.beside = false, this.off = false});
  final String name;
  final Widget child;
  final bool beside, off;
  static const wait = Duration(milliseconds: 350);
  @override
  State<Named> createState() => _NamedState();
}

class _NamedState extends State<Named> with SingleTickerProviderStateMixin {
  late final shown = AnimationController(vsync: this, duration: const Duration(milliseconds: 140))..addStatusListener((s) { if (s == AnimationStatus.dismissed && over.isShowing) over.hide(); });
  final over = OverlayPortalController();
  Timer? time;
  bool pointed = false, lit = false;

  void _now() { time?.cancel(); if (!mounted || widget.off || widget.name.isEmpty) return; over.show(); shown.forward(); }
  void _soon() { time?.cancel(); time = Timer(Named.wait, _now); }
  void _away() { time?.cancel(); if (over.isShowing) shown.reverse(); }
  void _change() => pointed || lit ? _soon() : _away();
  @override
  void didUpdateWidget(Named old) { super.didUpdateWidget(old); if (widget.off && !old.off) _away(); }
  @override
  void dispose() { time?.cancel(); shown.dispose(); super.dispose(); }

  @override
  Widget build(BuildContext context) => OverlayPortal.overlayChildLayoutBuilder(
    controller: over,
    overlayChildBuilder: (context, at) => IgnorePointer(child: ExcludeSemantics(child: FadeTransition(opacity: shown, child: CustomSingleChildLayout(
      delegate: _NamePlace(MatrixUtils.transformRect(at.childPaintTransform, Offset.zero & at.childSize), widget.beside),
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6), decoration: BoxDecoration(color: const Color(0xF21C1626), borderRadius: BorderRadius.circular(10)),
        child: Text(widget.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(13, 600))))))),
    child: MouseRegion(
      opaque: false, onEnter: (_) { pointed = true; _change(); }, onExit: (_) { pointed = false; _change(); },
      child: Listener(
        onPointerDown: (_) => _away(),
        child: Focus(
          canRequestFocus: false, skipTraversal: true, includeSemantics: false,
          onFocusChange: (on) { lit = on && FocusManager.instance.highlightMode == FocusHighlightMode.traditional; _change(); },
          child: RawGestureDetector(
            gestures: widget.off ? const {} : {LongPressGestureRecognizer: GestureRecognizerFactoryWithHandlers<LongPressGestureRecognizer>(
              () => LongPressGestureRecognizer(supportedDevices: const {PointerDeviceKind.touch, PointerDeviceKind.stylus}),
              (g) => g..onLongPress = _now..onLongPressUp = _away..onLongPressCancel = () {})},
            child: widget.child)))));
}

class _NamePlace extends SingleChildLayoutDelegate {
  const _NamePlace(this.on, this.beside);
  final Rect on;
  final bool beside;
  @override
  BoxConstraints getConstraintsForChild(BoxConstraints b) => BoxConstraints(maxWidth: b.maxWidth < 296 ? b.maxWidth : 280);
  @override
  Offset getPositionForChild(Size all, Size it) {
    var at = beside ? Offset(on.right + 8, on.center.dy - it.height / 2) : Offset(on.center.dx - it.width / 2, on.top - it.height - 8);
    if (!beside && at.dy < 8) at = Offset(at.dx, on.bottom + 8);
    if (beside && at.dx + it.width > all.width - 8) at = Offset(on.left - it.width - 8, at.dy);
    return Offset(at.dx.clamp(8, all.width - it.width < 16 ? 8 : all.width - it.width - 8), at.dy.clamp(8, all.height - it.height < 16 ? 8 : all.height - it.height - 8));
  }
  @override
  bool shouldRelayout(_NamePlace old) => old.on != on || old.beside != beside;
}

/// A round button with an icon; the label is read aloud, and drawn after a moment of pointing unless everybody knows the icon.
class Round extends StatelessWidget {
  const Round(this.icon, this.label, this.onTap, {super.key, this.size = 44, this.color = Hue.glass, this.ink = const Color(0xFFFFFFFF), this.inner, this.named, this.beside = false});
  final String icon, label;
  final VoidCallback? onTap;
  final double size;
  final double? inner;
  final Color color, ink;

  /// Says whether the name appears; without it the icon decides.
  final bool? named;
  final bool beside;
  @override
  Widget build(BuildContext context) => Named(label, beside: beside, off: !(named ?? !_plain.contains(icon)), child: Press(
    label: label, onTap: onTap, radius: size / 2,
    child: Container(width: size, height: size, alignment: Alignment.center, decoration: BoxDecoration(color: color, shape: BoxShape.circle), child: Ic(icon, size: inner ?? size / 2, color: ink))));
}

/// The one important button of a screen.
class MainButton extends StatelessWidget {
  const MainButton(this.text, this.onTap, {super.key, this.icon = 'play', this.height = 52, this.width, this.size = 17, this.node, this.busy = false});
  final FocusNode? node;

  /// It was pressed, and what it needs is still on its way.
  final bool busy;
  final String text;
  final String? icon;
  final VoidCallback? onTap;
  final double height, size;
  final double? width;
  @override
  Widget build(BuildContext context) => Press(
    label: busy ? '$text, one moment' : text, onTap: onTap, radius: height / 2, node: node,
    child: Container(
      height: height, width: width, padding: const EdgeInsets.symmetric(horizontal: 22), decoration: BoxDecoration(color: Hue.purple, borderRadius: BorderRadius.circular(height / 2)),
      child: Row(mainAxisSize: MainAxisSize.min, mainAxisAlignment: MainAxisAlignment.center, children: [
        if (busy) ...[const Waiting(true, size: 20), const SizedBox(width: 10)] else if (icon != null) ...[Ic(icon!, size: 20, color: Hue.on), const SizedBox(width: 10)],
        Flexible(child: FittedBox(fit: BoxFit.scaleDown, child: Text(text, maxLines: 1, style: type(size, 600, Hue.on)))),
      ])));
}

/// A choice such as a version of a film.
class Pill extends StatelessWidget {
  const Pill(this.text, this.onTap, {super.key, this.on = false});
  final String text;
  final bool on;
  final VoidCallback? onTap;
  @override
  Widget build(BuildContext context) => Press(
    label: text, onTap: onTap, radius: 22, chosen: on,
    child: Container(
      height: 44, padding: const EdgeInsets.symmetric(horizontal: 16), decoration: BoxDecoration(color: on ? Hue.here : Hue.glass, borderRadius: BorderRadius.circular(22)),
      child: Row(mainAxisSize: MainAxisSize.min, children: [if (on) ...[const Ic('check', size: 18), const SizedBox(width: 8)], Flexible(child: Text(text, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 600)))])));
}

/// The thin line that says how far something is; [ahead] is what is already downloaded.
class Far extends StatelessWidget {
  const Far(this.part, {super.key, this.height = 3, this.ahead = 0, this.color = Hue.lilac, this.cuts = const []});
  final double part, ahead, height;
  final Color color;

  /// Small gaps at these parts of it.
  final List<double> cuts;
  @override
  Widget build(BuildContext context) => cuts.isEmpty ? _bar() : ClipPath(clipper: _Gaps(cuts), child: _bar());
  Widget _bar() => ClipRRect(
    borderRadius: BorderRadius.circular(height),
    child: SizedBox(height: height, child: Stack(fit: StackFit.expand, children: [
      const ColoredBox(color: Color(0x3DFFFFFF)),
      if (ahead > 0) FractionallySizedBox(alignment: Alignment.centerLeft, widthFactor: ahead.clamp(0, 1), child: const ColoredBox(color: Color(0x59FFFFFF))),
      FractionallySizedBox(alignment: Alignment.centerLeft, widthFactor: part.clamp(0, 1), child: ColoredBox(color: color)),
    ])));
}

class _Gaps extends CustomClipper<Path> {
  const _Gaps(this.cuts);
  final List<double> cuts;
  static const wide = 3.0;
  @override
  Path getClip(Size size) {
    final all = Path();
    var from = 0.0;
    for (final c in cuts) { final to = c * size.width - wide / 2; if (to > from) all.addRect(Rect.fromLTRB(from, 0, to, size.height)); from = to + wide; }
    return all..addRect(Rect.fromLTRB(from, 0, size.width, size.height));
  }
  @override
  bool shouldReclip(_Gaps old) => old.cuts.length != cuts.length || [for (final (i, c) in cuts.indexed) old.cuts[i] != c].contains(true);
}

/// A picture of the service: an address, or a file of the app when it begins with "assets/". Shows [other] while there is none.
class Pic extends StatefulWidget {
  const Pic(this.url, {super.key, this.width, this.other, this.wait, this.align = Alignment.center, this.label, this.clear = false, this.trim = false});
  final String url;
  final double? width;
  final Widget? other;

  /// Stands there while the picture is on its way; without it [other] does.
  final Widget? wait;
  final Alignment align;
  final String? label;

  /// Logos: shown whole, and as they can be see-through, [other] makes way for them.
  final bool clear;

  /// Black bars at the sides of an old picture are cut off, so that it fills its card.
  final bool trim;
  @override
  State<Pic> createState() => _PicState();
}

class _PicState extends State<Pic> {
  /// Home fetches some pictures from outside only when somebody wants them, and says 404 until then: it is asked again after so many seconds.
  static const _again = [4, 10, 30];
  int _tries = 0;
  Timer? _soon;
  double _bars = 0;

  @override
  void initState() { super.initState(); _measure(); }
  void _measure() {
    final url = widget.url;
    _bars = !widget.trim || url.isEmpty ? 0 : sideBars.now(url) ?? 0;
    if (!widget.trim || url.isEmpty || sideBars.now(url) != null) return;
    sideBars.of(url).then((b) { if (mounted && b != _bars && url == widget.url) setState(() => _bars = b); });
  }

  @override
  void didUpdateWidget(Pic old) {
    super.didUpdateWidget(old);
    if (old.url != widget.url || old.trim != widget.trim) _measure();
    if (old.url != widget.url) { _soon?.cancel(); _soon = null; _tries = 0; }
  }

  @override
  void dispose() { _soon?.cancel(); super.dispose(); }

  void _failed(Object why) {
    if (_soon != null || _tries == _again.length || why is! NetworkImageLoadException || why.statusCode != 404 || !RegExp('/media/Items/|/web/p/').hasMatch(widget.url)) return;
    _soon = Timer(Duration(seconds: _again[_tries]), () {
      _soon = null;
      if (mounted) setState(() => _tries++);
    });
  }

  @override
  Widget build(BuildContext context) {
    final Pic(:url, :width, :other, :wait, :align, :label, :clear) = widget;
    final none = other ?? const ColoredBox(color: Hue.field);
    if (url.isEmpty) return none;
    final px = width == null ? null : (width * MediaQuery.devicePixelRatioOf(context)).round();
    final raw = picture(url), image = px == null ? raw : ResizeImage(raw, width: px);
    final shown = Image(
      key: ValueKey(_tries), image: image, fit: clear ? BoxFit.contain : BoxFit.cover, alignment: align, semanticLabel: label, excludeFromSemantics: label == null, gaplessPlayback: true,
      errorBuilder: (_, why, _) { _failed(why); return none; },
      frameBuilder: (_, child, frame, now) => now ? child : Stack(fit: StackFit.expand, children: [clear ? AnimatedOpacity(opacity: frame == null ? 1 : 0, duration: const Duration(milliseconds: 220), child: none) : frame == null || wait == null ? wait ?? none : const SizedBox.shrink(), AnimatedOpacity(opacity: frame == null ? 0 : 1, duration: const Duration(milliseconds: 220), child: child)]));
    return _bars == 0 ? shown : ClipRect(child: Transform.scale(scale: 1 / (1 - 2 * _bars), child: shown));
  }
}

const _fade = BoxDecoration(gradient: LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter, colors: [Color(0x00000000), Color(0xE0000000)]));

/// An upright poster, without words on it. [part] is how far you are, [note] something new about it ("S2 E9  today") in the dark lower edge.
class Poster extends StatelessWidget {
  const Poster(this.item, {super.key, required this.width, this.part, this.note, this.onTap, this.hold, this.radius = 10, this.lit, this.node, this.autofocus = false, this.done = false, this.said});
  final Item item;
  final double width, radius;
  final double? part;
  final String? note;

  /// Read aloud after the name.
  final String? said;
  final bool autofocus, done;
  final VoidCallback? onTap, hold;
  final ValueChanged<bool>? lit;
  final FocusNode? node;
  @override
  Widget build(BuildContext context) {
    final name = Container(color: tone(item.name), alignment: Alignment.topLeft, padding: EdgeInsets.all(width * .08), child: Text(item.name, maxLines: 5, overflow: TextOverflow.ellipsis, style: type((width * .125).clamp(13, 26).toDouble(), 700)));
    return Press(
      label: [item.name, ?said ?? note, if (done) 'watched'].join(', '), onTap: onTap, hold: hold, radius: radius, lift: true, lit: lit, node: node, autofocus: autofocus,
      child: ClipRRect(borderRadius: BorderRadius.circular(radius), child: SizedBox(width: width, height: width * 1.5, child: Stack(fit: StackFit.expand, children: [
        Pic(item.poster, width: width, wait: const Pulse(radius: 0), other: name),
        if (part != null || note != null) Align(alignment: Alignment.bottomCenter, child: Container(
          decoration: _fade, padding: const EdgeInsets.fromLTRB(10, 34, 10, 10),
          child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [if (note != null) Text(note!, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(13, 700)), if (part != null) ...[if (note != null) const SizedBox(height: 7), Far(part!)]]))),
        if (done) Positioned(right: 8, top: 8, child: Container(width: 24, height: 24, alignment: Alignment.center, decoration: const BoxDecoration(color: Hue.shade, shape: BoxShape.circle), child: const Ic('check', size: 15))),
      ]))));
  }
}

/// A wide card: a channel with what is on now, or an episode. The name sits in a soft fade, never in a box.
class WideCard extends StatelessWidget {
  const WideCard({super.key, required this.width, required this.name, required this.picture, this.note, this.part, this.on = false, this.onTap, this.hold});
  final double width;
  final String name;
  final String? note;
  final Widget picture;
  final double? part;
  final bool on;
  final VoidCallback? onTap, hold;
  @override
  Widget build(BuildContext context) => Press(
    label: [name, ?note].join(', '), onTap: onTap, hold: hold, radius: 14, chosen: on,
    child: Container(
      width: width, height: width * 9 / 16, clipBehavior: Clip.antiAlias, decoration: BoxDecoration(borderRadius: BorderRadius.circular(14)),
      foregroundDecoration: on ? BoxDecoration(borderRadius: BorderRadius.circular(14), border: Border.all(color: const Color(0xFFFFFFFF), width: 3)) : null,
      child: Stack(fit: StackFit.expand, children: [
        picture,
        Align(alignment: Alignment.bottomCenter, child: Container(
          decoration: _fade, padding: const EdgeInsets.fromLTRB(12, 40, 12, 11),
          child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            Text(name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 600)),
            if (part != null) ...[const SizedBox(height: 6), Far(part!)] else if (note != null) Text(note!, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(12, 500, Hue.soft)),
          ]))),
      ])));
}

/// The mark of a channel: its own picture or logo, or its first letter, on its colour.
class ChannelMark extends StatelessWidget {
  const ChannelMark(this.channel, {super.key, this.size = 48, this.fill = false});
  final Channel channel;
  final double size;
  final bool fill;
  @override
  Widget build(BuildContext context) {
    final letter = Text(channel.name.isEmpty ? '' : channel.name.characters.first, style: type(size * .46, 700, const Color(0xFFFFFFFF), size * .46));
    final logo = channel.logo.isEmpty ? letter : SizedBox(width: size, height: fill ? size * .5 : size, child: Pic(channel.logo, width: size, clear: true, other: Center(child: letter)));
    final tile = Container(color: Color(channel.color), alignment: Alignment.center, padding: EdgeInsets.only(bottom: fill ? 26 : 0), child: logo);
    return ExcludeSemantics(child: fill ? Pic(channel.picture, other: tile) : ClipRRect(borderRadius: BorderRadius.circular(size * .25), child: SizedBox.square(dimension: size, child: tile)));
  }
}

/// A gradient over a large area. It is painted small and made larger: many phones count with 16 bits in the engine's shader for
/// gradients, and one of more than 256 dots then turns into its last colour half way.
class Fade extends StatelessWidget {
  const Fade(this.gradient, {super.key});
  final Gradient gradient;
  @override
  Widget build(BuildContext context) => CustomPaint(painter: _FadePainter(gradient), size: Size.infinite);
}

class _FadePainter extends CustomPainter {
  const _FadePainter(this.gradient);
  final Gradient gradient;
  static const _box = Rect.fromLTWH(0, 0, 100, 100);
  @override
  void paint(Canvas canvas, Size size) {
    if (size.isEmpty) return;
    // A round one stays round: the box has the shape of the area.
    final round = gradient is RadialGradient, k = size.longestSide / 100, box = round ? Offset.zero & size / k : _box;
    canvas
      ..scale(round ? k : size.width / 100, round ? k : size.height / 100)
      ..drawRect(box, Paint()..shader = gradient.createShader(box));
  }
  @override
  bool shouldRepaint(_FadePainter old) => old.gradient != gradient;
}

/// A titled row that scrolls sideways and runs off the edge of the screen. See lib/screens/rows.dart for the rows of a whole page.
class Rail extends StatelessWidget {
  const Rail(this.title, {super.key, required this.count, required this.height, required this.item, this.start, this.note = ''});
  final String title, note;
  final int count;
  final double height;
  final double? start;
  final Widget Function(int) item;
  @override
  Widget build(BuildContext context) {
    final room = Room.of(context), side = start ?? room.side;
    if (count == 0) return const SizedBox.shrink();
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Padding(padding: EdgeInsets.symmetric(horizontal: side), child: Heading(title, note: note)),
      const SizedBox(height: 12),
      SizedBox(height: height, child: ListView.separated(scrollDirection: Axis.horizontal, clipBehavior: Clip.none, padding: EdgeInsets.only(left: side, right: room.side), itemCount: count, separatorBuilder: (_, _) => SizedBox(width: room.gap), itemBuilder: (_, i) => item(i))),
    ]);
  }
}

/// The name of a row, and a few quiet words beside it.
class Heading extends StatelessWidget {
  const Heading(this.title, {super.key, this.note = '', this.size = 20, this.onTap});

  /// Opens all of it; a small arrow says so.
  final VoidCallback? onTap;
  final String title, note;
  final double size;
  @override
  // The name comes first; the note gets the room that is left.
  Widget build(BuildContext context) => LayoutBuilder(builder: (_, b) => Row(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.baseline, textBaseline: TextBaseline.alphabetic, children: [
    ConstrainedBox(constraints: BoxConstraints(maxWidth: b.maxWidth), child: onTap == null ? Semantics(header: true, child: _words()) : ExcludeFocus(child: Press(label: '$title, all', onTap: onTap, radius: 8, child: Row(mainAxisSize: MainAxisSize.min, children: [
      Flexible(child: _words()), const SizedBox(width: 4), Padding(padding: EdgeInsets.only(top: size * .1), child: Ic('right', size: size * .8, color: Hue.dim)),
    ])))),
    if (note.isNotEmpty) Flexible(child: Padding(padding: const EdgeInsets.only(left: 12), child: Text(note, maxLines: 1, overflow: TextOverflow.ellipsis, style: type((size * .85).roundToDouble(), 500, Hue.soft)))),
  ]));

  Widget _words() => Text(title, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(size, 600));
}
