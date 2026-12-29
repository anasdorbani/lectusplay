import 'dart:math';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'icons.dart' show wordmark;
import 'parts.dart' show Logo;

/// The logo at the place where the opening lets it land: in the menu, or at the top of Home.
class Nest extends StatefulWidget {
  const Nest({super.key, required this.child});
  final Widget child;

  /// Where the sofa of the logo stands on the screen, or null when nothing shows it.
  static Rect? find(Size screen) {
    for (final n in _all.reversed) {
      final b = n.context.findRenderObject() as RenderBox?;
      if (b == null || !b.attached || !b.hasSize || b.size.isEmpty || !TickerMode.valuesOf(n.context).enabled) continue;
      final r = b.localToGlobal(Offset.zero) & Size(b.size.height * 1.25, b.size.height);
      if ((Offset.zero & screen).contains(r.center)) return r;
    }
    return null;
  }

  static final _all = <_NestState>[];
  @override
  State<Nest> createState() => _NestState();
}

class _NestState extends State<Nest> {
  @override
  void initState() { super.initState(); Nest._all.add(this); }
  @override
  void dispose() { Nest._all.remove(this); super.dispose(); }
  @override
  Widget build(BuildContext context) => widget.child;
}

/// The opening, the same as on the TV (design/brand/intro.py): the logo puts itself together and flies to its place on Home, which gets ready behind it.
/// Any key or tap ends it. Settings turn it off with the choice 'intro'.
class Intro extends StatefulWidget {
  const Intro({super.key, required this.done, this.flies = true});
  final VoidCallback done;

  /// Otherwise the page behind has no place for the logo, and it goes where it stands.
  final bool flies;
  static const whole = Duration(milliseconds: 2500);
  @override
  State<Intro> createState() => _IntroState();
}

class _IntroState extends State<Intro> with TickerProviderStateMixin {
  late final run = AnimationController(vsync: this, duration: Intro.whole)..addStatusListener((s) { if (s == AnimationStatus.completed) _over(); });
  late final leave = AnimationController(vsync: this, duration: const Duration(milliseconds: 140))..addStatusListener((s) { if (s == AnimationStatus.completed) _over(); });
  Rect? to;
  bool looked = false, over = false;

  @override
  void initState() {
    super.initState();
    FocusManager.instance.addEarlyKeyEventHandler(_key); // before the page behind, which would take an Enter as its own
    // Counted from the first picture on, however long the app took.
    WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) run.forward(); });
    run.addListener(() {
      if (looked || run.value * 2500 < _fly) return;
      looked = true; // Home has long been built by now
      if (widget.flies) setState(() => to = Nest.find(MediaQuery.sizeOf(context)));
    });
  }

  @override
  void dispose() { FocusManager.instance.removeEarlyKeyEventHandler(_key); run.dispose(); leave.dispose(); super.dispose(); }

  KeyEventResult _key(KeyEvent k) { if (over) return KeyEventResult.ignored; if (k is KeyDownEvent) _skip(); return KeyEventResult.handled; }
  void _skip() { if (mounted && !leave.isAnimating && !over) leave.forward(); }
  void _over() { if (!over) { over = true; widget.done(); } }

  @override
  Widget build(BuildContext context) => ExcludeSemantics(child: GestureDetector(
    behavior: HitTestBehavior.opaque, onTap: _skip, child: FadeTransition(opacity: ReverseAnimation(leave), child: CustomPaint(size: Size.infinite, painter: _Drawn(run, to))),
  ));
}

const _fly = 1960.0, _takes = 540.0;
const _over = Cubic(.3, 1.45, .55, 1), _glide = Cubic(.6, 0, .15, 1);
const _tx = 61.5, _ty = 37.0, _white = Color(0xFFFFFFFF), _ground = Color(0xFF6D28D9); // the purple of the icon, whatever colour the app has

/// The shapes of the logo: the back of the sofa with the hole of the play sign, its arms, and the letters.
final (Path, Path, List<Path>) _logo = () {
  final d = [for (final m in RegExp(r' d="([^"]*)"').allMatches(wordmark)) m[1]!];
  return (shapeOf(d[0]), shapeOf(d[1]), [for (final l in d.last.split('Z M').indexed) shapeOf('${l.$1 > 0 ? 'M' : ''}${l.$2}')]);
}();
final _play = shapeOf('M52.5 28.4V45.6Q52.5 49.4 55.8 47.4L69.6 39Q72.8 37 69.6 35L55.8 26.6Q52.5 24.6 52.5 28.4Z');

/// A path of an SVG picture, as far as the logo needs it.
Path shapeOf(String d) {
  final p = Path();
  var x = 0.0, y = 0.0;
  for (final m in RegExp('([MLHVCQAZ])([^A-Z]*)').allMatches(d)) {
    final n = [for (final v in RegExp(r'-?(\d+\.?\d*|\.\d+)').allMatches(m[2]!)) double.parse(v[0]!)], c = m[1]!;
    if (c == 'Z') { p.close(); continue; }
    final k = switch (c) { 'H' || 'V' => 1, 'Q' => 4, 'C' => 6, 'A' => 7, _ => 2 };
    for (var i = 0; i + k <= n.length; i += k) {
      if (c == 'H') { x = n[i]; } else if (c == 'V') { y = n[i]; } else { x = n[i + k - 2]; y = n[i + k - 1]; }
      switch (c) {
        case 'M' when i == 0: p.moveTo(x, y);
        case 'Q': p.quadraticBezierTo(n[i], n[i + 1], x, y);
        case 'C': p.cubicTo(n[i], n[i + 1], n[i + 2], n[i + 3], x, y);
        case 'A': p.arcToPoint(Offset(x, y), radius: Radius.elliptical(n[i], n[i + 1]), rotation: n[i + 2], largeArc: n[i + 3] == 1, clockwise: n[i + 4] == 1);
        default: p.lineTo(x, y);
      }
    }
  }
  return p;
}

class _Drawn extends CustomPainter {
  _Drawn(this.run, this.to) : super(repaint: run);
  final Animation<double> run;
  final Rect? to;

  @override
  void paint(Canvas canvas, Size size) {
    final t = run.value * 2500;
    double go(double a, double b, double start, double takes, [Curve ease = Curves.easeOutCubic]) => a + (b - a) * ease.transform(((t - start) / takes).clamp(0.0, 1.0));
    final u = min(size.width / (size.width < size.height ? 350 : 480), size.height / 270), k = .6 * u;
    final (back, arms, letters) = _logo;
    final x0 = size.width / 2 - 245 * k, y0 = size.height / 2 - 50 * k, begin = 185.0; // sofa and name together in the middle; how far right the sofa is while alone
    // The purple goes while the logo flies.
    canvas.drawRect(Offset.zero & size, Paint()..color = _ground.withValues(alpha: go(1, 0, _fly + 60, _takes - 120, Curves.linear)));
    final centre = Offset(x0 + (begin + _tx) * k, y0 + _ty * k);
    for (final (start, takes, reach, thin) in const [(170.0, 620.0, 67.0, 1.6), (330.0, 720.0, 91.0, 1.1)]) {
      if (t < start || t > start + takes) continue;
      final alpha = t < start + 60 ? go(0, .9, start, 40) : go(.9, 0, start + 60, takes - 60);
      canvas.drawCircle(centre, go(7, reach, start, takes) * u, Paint()..style = PaintingStyle.stroke..color = const Color(0xFFD9C2FF).withValues(alpha: alpha)..strokeWidth = go(1.4, thin, start, takes) * u);
    }
    final leaving = t >= _fly, away = leaving ? go(1, 0, to == null ? _fly : _fly + _takes - 130, to == null ? 300 : 130, Curves.linear) : 1.0;
    var x = x0, y = y0, s = k;
    if (leaving && to != null) { final g = go(0, 1, _fly, _takes, _glide), e = to!.height / 96; x += (to!.left - x0) * g; y += (to!.top - y0) * g; s += (e - k) * g; }
    canvas..save()..translate(x, y)..scale(s);
    // The name comes out from behind the sofa: only what is right of it can be seen.
    final aside = go(begin, 0, 960, 520, _glide), ink = to == null ? away : go(1, 0, 1860, 180, Curves.linear);
    if (t > 1000 && ink > 0) {
      canvas..save()..translate(aside, 0)..clipRect(const Rect.fromLTRB(110, 0, 700, 110));
      for (final (i, l) in letters.indexed) {
        canvas..save()..translate(go(-(70.0 + i * 36), 0, 1000 + 150 * (1 - i / (letters.length - 1)), 560, _glide), 0)..drawPath(l, Paint()..color = _white.withValues(alpha: ink))..restore();
      }
      canvas.restore();
    }
    canvas.translate(aside, 0);
    void sized(double by, void Function() draw) { canvas..save()..translate(_tx, _ty)..scale(by)..translate(-_tx, -_ty); draw(); canvas.restore(); }
    final white = Paint()..color = _white.withValues(alpha: go(0, 1, 400, 140, Curves.linear) * away);
    sized(go(.3, 1, 400, 440, _over), () => canvas.drawPath(back, white));
    canvas..save()..translate(0, go(18, 0, 560, 440, _over))..drawPath(arms, Paint()..color = _white.withValues(alpha: go(0, 1, 560, 160, Curves.linear) * away))..restore();
    // The play sign is white while alone, and the hole of the sofa afterwards.
    if (t < 520) sized(t < 170 ? go(1.7, 1.2, 0, 170, Curves.easeInCubic) : t < 400 ? go(1.2, 2.3, 170, 200) : go(2.3, 1, 400, 360, _over), () => canvas.drawPath(_play, Paint()..color = Color.lerp(_white, _ground, go(0, 1, 400, 120, Curves.linear))!));
    canvas.restore();
  }

  @override
  bool shouldRepaint(_Drawn old) => old.to != to;
}

/// The logo of the menu and of Home, where the opening ends.
class NestLogo extends StatelessWidget {
  const NestLogo({super.key, required this.height, this.name = true});
  final double height;
  final bool name;
  @override
  Widget build(BuildContext context) => Nest(child: Logo(height: height, name: name));
}
