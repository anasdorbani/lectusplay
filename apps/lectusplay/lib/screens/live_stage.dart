import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/gestures.dart' show PointerDeviceKind;
import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../engine.dart';
import '../look.dart';
import '../parts.dart';

/// How everything on the Live page moves: one time and one curve.
const glideTime = Duration(milliseconds: 300);
const glide = Cubic(.22, .8, .24, 1);

/// Someone asked their device for less motion: things fade instead.
bool calm(BuildContext context) => MediaQuery.disableAnimationsOf(context);

/// Where the one picture of the Live page is: at home on the page, over the whole screen, or anywhere on the way. It can turn round at any moment.
class Stage extends ChangeNotifier {
  Rect _home = Rect.zero;
  Size window = Size.zero, picture = const Size(16, 9);
  BoxFit fit = BoxFit.contain;

  /// Its place on the page. Set while the page is built.
  set home(Rect r) => _home = r;

  bool _up = false;
  double _time = 0, _since = 0, _fromPart = 0;
  Rect? _from;

  /// The place of the picture itself when it fills the screen, without the black beside it.
  Rect get full {
    if (fit == BoxFit.fill) return Offset.zero & window;
    final s = applyBoxFit(fit, picture, window), k = fit == BoxFit.cover ? (window.width / picture.width > window.height / picture.height ? window.width / picture.width : window.height / picture.height) : 0.0;
    return Alignment.center.inscribe(k > 0 ? picture * k : s.destination, Offset.zero & window);
  }

  double get _way { final left = (_up ? 1 : 0) - _since; return left == 0 ? 1 : glide.transform(((_time - _since) / left).clamp(0, 1)); }

  /// 0 on the page, 1 over the whole screen.
  double get part => _from == null ? (_up ? 1 : 0) : _fromPart + ((_up ? 1 : 0) - _fromPart) * _way;
  Rect get place => _from == null ? (_up ? full : _home) : Rect.lerp(_from, _up ? full : _home, _way)!;

  /// The page is only there while the picture is less than half way.
  double get page => (1 - part * 2).clamp(0, 1);
  double get controls => ((part - .55) / .45).clamp(0, 1);

  void turn(bool up, double time) {
    if (_up == up && _from == null) return;
    final r = place, p = part;
    _from = r; _fromPart = p; _since = _time = time; _up = up;
    notifyListeners();
  }

  void go(double time) {
    _time = time;
    if (time == (_up ? 1 : 0)) _from = null;
    notifyListeners();
  }

  /// The finger holds it, [by] from where it belongs.
  void hold(Offset by, double time) {
    final far = (by.dy / window.height).clamp(0.0, 1.0), f = full, size = f.size * (1 - far * .5);
    _from = Rect.fromCenter(center: f.center + by, width: size.width, height: size.height);
    _fromPart = 1 - (far * 1.8).clamp(0, .8);
    _since = _time = time;
    notifyListeners();
  }
}

/// The player over the Live page. The picture that plays there grows to the whole screen, and shrinks back when it closes; nothing is opened again.
class StageRoute extends PageRoute<void> {
  StageRoute(this.stage, this.player, {required this.still});
  final Stage stage;
  final Widget player;

  /// Only fade: less motion was asked for, or it is another picture than the one on the page.
  final bool still;
  @override
  bool get opaque => true;
  @override
  bool get maintainState => true;
  @override
  Color? get barrierColor => null;
  @override
  String? get barrierLabel => null;
  @override
  Duration get transitionDuration => still ? const Duration(milliseconds: 200) : glideTime;

  /// The system makes animations very short when less motion is asked for. This fade is what stands in for them, so it keeps its time.
  @override
  AnimationController createAnimationController() => !still ? super.createAnimationController() : AnimationController(duration: transitionDuration, vsync: navigator!, animationBehavior: AnimationBehavior.preserve, debugLabel: debugLabel);

  @override
  TickerFuture didPush() {
    if (!still) {
      stage.turn(true, 0);
      // Not [animation]: that one says for a moment that all is done, while the page is being measured.
      final c = controller!;
      c..addListener(() => stage.go(c.value))..addStatusListener((s) {
        if (s == AnimationStatus.reverse) stage.turn(false, c.value);
        if (s == AnimationStatus.dismissed) stage.go(0);
      });
    }
    return super.didPush();
  }

  void pull(double down) {
    controller!.value = 1 - (down / stage.window.height).clamp(0, 1) * .6 - .0001;
    stage.hold(Offset(0, down), controller!.value);
  }

  Future<void> release(double down, double speed) async {
    if (down > stage.window.height * .16 || speed > 700) await navigator?.maybePop();
    if (!isActive || controller!.status == AnimationStatus.reverse) return;
    stage.turn(true, controller!.value);
    unawaited(controller!.forward());
  }

  @override
  Widget buildPage(BuildContext context, Animation<double> animation, Animation<double> secondaryAnimation) => still ? FadeTransition(opacity: animation, child: player) : _Grown(this);
}

class _Grown extends StatefulWidget {
  const _Grown(this.route);
  final StageRoute route;
  @override
  State<_Grown> createState() => _GrownState();
}

class _GrownState extends State<_Grown> {
  double down = 0;
  @override
  Widget build(BuildContext context) {
    final r = widget.route, s = r.stage, touch = defaultTargetPlatform == TargetPlatform.iOS || defaultTargetPlatform == TargetPlatform.android;
    s.window = MediaQuery.sizeOf(context);
    final player = RepaintBoundary(child: !touch ? r.player : GestureDetector(
      supportedDevices: const {PointerDeviceKind.touch}, onVerticalDragStart: (_) => down = 0,
      onVerticalDragUpdate: (d) { down = (down + d.delta.dy).clamp(0, double.infinity); r.pull(down); },
      onVerticalDragEnd: (d) => r.release(down, d.primaryVelocity ?? 0), onVerticalDragCancel: () { if (down > 0) r.release(0, 0); }, child: r.player));
    // The controls go where the picture goes, so that its two views lie exactly on each other while they fade.
    return ListenableBuilder(listenable: s, child: player, builder: (_, child) {
      final p = s.place, f = s.full, k = f.width == 0 ? 1.0 : p.width / f.width;
      return IgnorePointer(ignoring: s.controls == 0, child: Opacity(opacity: s.controls, child: Transform(transform: Matrix4.translationValues(p.left - f.left * k, p.top - f.top * k, 0)..scaleByDouble(k, k, 1, 1), child: child)));
    });
  }
}

/// How much of each side of the picture melts into the black page.
class Melt {
  const Melt({this.left = 0, this.top = 0, this.bottom = 0});
  final double left, top, bottom;
}

/// The bare picture of what plays: no box and no edge. The next channel fades in when it is there.
class StagePicture extends StatefulWidget {
  const StagePicture({super.key, required this.channel, required this.melt, required this.edges, this.under = 0, this.trouble, this.onAgain, this.label = '', this.onTap});
  final Channel? channel;
  final Melt melt;

  /// 1 on the page, 0 when it is the whole screen.
  final double edges;

  /// How high the subtitles stand on the page, above what covers the picture's lower end.
  final double under;

  /// Why it does not play, in a plain sentence.
  final String? trouble;
  final VoidCallback? onAgain, onTap;
  final String label;
  @override
  State<StagePicture> createState() => _StagePictureState();
}

class _StagePictureState extends State<StagePicture> with SingleTickerProviderStateMixin {
  late final breath = AnimationController(vsync: this, duration: const Duration(milliseconds: 1600), lowerBound: .45);
  Playing? seen; // has shown a picture; from then on a short wait doesn't hide it
  @override
  void dispose() { breath.dispose(); super.dispose(); }

  @override
  Widget build(BuildContext context) {
    final c = widget.channel, e = deck.engine, here = c != null && deck.playing?.channel?.id == c.id;
    return ColoredBox(color: const Color(0xFF000000), child: e == null ? _over(context, c, null, false) : ListenableBuilder(listenable: e, builder: (_, _) {
      if (here && deck.ready && !e.waiting && e.failure == null) seen = deck.playing;
      final shown = here && seen != null && identical(seen, deck.playing) && e.failure == null;
      return _over(context, c, e, shown, here ? e.failure : null);
    }));
  }

  Widget _over(BuildContext context, Channel? c, Engine? e, bool shown, [String? failure]) {
    final words = widget.trouble ?? failure, m = widget.melt, wait = c != null && !shown && words == null;
    if (wait && !calm(context)) { if (!breath.isAnimating) breath.repeat(reverse: true); } else if (breath.isAnimating) { breath.stop(); }
    Widget edge(AlignmentGeometry from, AlignmentGeometry to, double part) => Fade(LinearGradient(begin: from, end: to, colors: [for (final a in const [1.0, .9, .68, .38, .12, 0.0]) Color.fromRGBO(0, 0, 0, a)], stops: [for (var i = 0; i < 6; i++) part * i / 5]));
    return Stack(fit: StackFit.expand, clipBehavior: Clip.none, children: [
      if (e != null) AnimatedOpacity(opacity: shown ? 1 : 0, duration: const Duration(milliseconds: 260), curve: Curves.easeOut, child: RepaintBoundary(child: Covered(widget.under * widget.edges, child: e.view(fit: BoxFit.cover)))),
      // A little larger than the picture, so that no line of it stays at the edge.
      Positioned(left: -1, top: -1, right: -1, bottom: -1, child: Opacity(opacity: widget.edges, child: Stack(fit: StackFit.expand, children: [
        if (m.left > 0) edge(Alignment.centerLeft, Alignment.centerRight, m.left),
        if (m.bottom > 0) edge(Alignment.bottomCenter, Alignment.topCenter, m.bottom),
        if (m.top > 0) edge(Alignment.topCenter, Alignment.bottomCenter, m.top),
      ]))),
      if (widget.onTap != null) Press(label: widget.label, onTap: widget.onTap, radius: 0, child: const SizedBox.expand()),
      if (c != null) Align(alignment: Alignment(m.left * .8, -.2), child: AnimatedSwitcher(duration: const Duration(milliseconds: 260), child: words != null
        ? Padding(key: const ValueKey('words'), padding: const EdgeInsets.symmetric(horizontal: 24), child: LayoutBuilder(builder: (_, b) => b.maxHeight < 150 && b.maxHeight.isFinite ? Round('reload', '$words Try again', widget.onAgain) : Column(mainAxisSize: MainAxisSize.min, children: [
            ConstrainedBox(constraints: const BoxConstraints(maxWidth: 360), child: Semantics(liveRegion: true, child: Text(words, textAlign: TextAlign.center, maxLines: 3, overflow: TextOverflow.ellipsis, style: type(16, 600)))),
            const SizedBox(height: 12), Round('reload', 'Try again', widget.onAgain, inner: 22),
          ])))
        : wait ? FadeTransition(key: ValueKey(c.id), opacity: calm(context) ? const AlwaysStoppedAnimation(1) : breath, child: LayoutBuilder(builder: (_, b) => ChannelMark(c, size: (b.maxHeight * .3).clamp(36, 96)))) : const SizedBox.shrink())),
    ]);
  }
}

/// The light of what is on, over the lower edge of the picture, so that nothing shows where one ends and the other begins.
class Glow extends StatelessWidget {
  const Glow(this.color, this.center, this.radius, {super.key, this.strength = .3});
  final Color color;
  final Offset center;
  final Size radius;
  final double strength;
  @override
  Widget build(BuildContext context) => IgnorePointer(child: TweenAnimationBuilder<Color?>(tween: ColorTween(end: color), duration: const Duration(milliseconds: 700), curve: Curves.easeOut,
    builder: (_, c, _) => CustomPaint(painter: _GlowPainter(c!, center, radius, strength), size: Size.infinite)));
}

class _GlowPainter extends CustomPainter {
  const _GlowPainter(this.color, this.center, this.radius, this.strength);
  final Color color;
  final Offset center;
  final Size radius;
  final double strength;
  @override
  void paint(Canvas canvas, Size size) {
    // Small and then made larger, for the same reason as [Fade].
    const box = Rect.fromLTWH(-50, -50, 100, 100);
    canvas..clipRect(Offset.zero & size)..translate(center.dx, center.dy)..scale(radius.width / 50, radius.height / 50)
      ..drawRect(box, Paint()..shader = RadialGradient(colors: [for (final a in const [1.0, .72, .36, .1, 0.0]) color.withValues(alpha: strength * a)], stops: const [0, .25, .5, .78, 1]).createShader(box));
  }

  @override
  bool shouldRepaint(_GlowPainter o) => o.color != color || o.center != center || o.radius != radius || o.strength != strength;
}
