import 'dart:async';
import 'dart:io';
import 'dart:math';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import 'pictures.dart';


/// The page is black, and what is highlighted lights it: a tiny blurred copy of its picture, stretched over the page. The same as Backdrop.java of the TV app, so there is no live blur.
class Lit extends StatefulWidget {
  const Lit(this.url, {super.key, this.strength = .75, this.name = '', required this.child});
  final String url;

  /// Gives the light its colour when there is no picture.
  final String name;
  final double strength;
  final Widget child;
  @override
  State<Lit> createState() => _LitState();
}

class _Layer {
  _Layer(this.image, this.from);
  final ui.Image? image;
  double from; // how strong it was when the last change began
  double now = 0;
}

class _LitState extends State<Lit> with SingleTickerProviderStateMixin {
  late final turn = AnimationController(vsync: this, duration: const Duration(milliseconds: 750))..addListener(_move);
  final layers = <_Layer>[], paint = ChangeNotifier();
  bool? tall;
  int asked = 0;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final s = MediaQuery.sizeOf(context), t = s.height > s.width;
    if (t != tall) { tall = t; _ask(); }
  }

  @override
  void didUpdateWidget(Lit old) { super.didUpdateWidget(old); if (old.url != widget.url || old.name != widget.name && widget.url.isEmpty) _ask(); }
  @override
  void dispose() { turn.dispose(); paint.dispose(); super.dispose(); }

  void _ask() {
    final mine = ++asked, u = widget.url, now = Glow.ready(u, widget.name, tall!);
    if (now != null) return _show(now);
    Glow.of(u, widget.name, tall!).then((i) { if (mounted && mine == asked) _show(i); });
  }

  /// What is there goes out from where it is, so quick changes never jump.
  void _show(ui.Image? i) {
    if (layers.isNotEmpty && layers.last.image == i) return;
    for (final l in layers) { l.from = l.now; }
    layers..removeWhere((l) => l.from < .01)..add(_Layer(i, 0));
    if (layers.length > 5) layers.removeAt(0);
    if (MediaQuery.disableAnimationsOf(context)) { turn.value = 1; } else { turn.forward(from: 0); }
    _move();
  }

  void _move() {
    final e = Curves.easeOut.transform(turn.value);
    for (final l in layers) { l.now = l == layers.last ? e : l.from * (1 - e); }
    if (turn.value == 1 && layers.length > 1) layers.removeRange(0, layers.length - 1);
    // ignore: invalid_use_of_protected_member, invalid_use_of_visible_for_testing_member
    paint.notifyListeners();
  }

  @override
  Widget build(BuildContext context) => ColoredBox(color: const Color(0xFF000000), child: Stack(fit: StackFit.expand, children: [
    RepaintBoundary(child: CustomPaint(painter: _LitPainter(layers, widget.strength, paint))),
    widget.child,
  ]));
}

class _LitPainter extends CustomPainter {
  _LitPainter(this.layers, this.strength, Listenable again) : super(repaint: again);
  final List<_Layer> layers;
  final double strength;
  @override
  void paint(Canvas canvas, Size size) {
    for (final l in layers) {
      final i = l.image;
      if (i == null || l.now <= 0) continue;
      // The new light drifts in from the right.
      final drift = l == layers.last ? 1 - l.now : 0.0, s = 1.06 + .16 * drift, w = size.width * s, h = size.height * s;
      canvas.drawImageRect(i, Offset.zero & Size(i.width.toDouble(), i.height.toDouble()), Rect.fromLTWH(size.width - w + size.width * .08 * drift, -h * .02, w, h),
        Paint()..filterQuality = FilterQuality.high..blendMode = BlendMode.plus..color = Color.fromRGBO(0, 0, 0, (l.now * min(1, strength * 1.25)).clamp(0, 1).toDouble()));
    }
  }

  @override
  bool shouldRepaint(_LitPainter old) => old.strength != strength || old.layers != layers;
}

/// Makes and keeps the lights of pictures.
abstract final class Glow {
  static const _w = 64, _h = 40;
  static final _kept = <(String, bool), ui.Image>{};
  static (String, bool) _key(String url, String name, bool tall) => (url.isEmpty ? ' $name' : url, tall);

  static ui.Image? ready(String url, String name, bool tall) {
    final k = _key(url, name, tall), i = _kept.remove(k);
    if (i != null) _kept[k] = i;
    return i;
  }

  static Future<ui.Image?> of(String url, String name, bool tall) async {
    if (url.isEmpty && name.isEmpty) return null;
    final read = url.isEmpty ? null : await _read(url), i = await _make(_shine(read ?? _plain(tone(name)), tall));
    if (read == null && url.isNotEmpty) return i; // the picture may come later
    _kept[_key(url, name, tall)] = i;
    if (_kept.length > 80) _kept.remove(_kept.keys.first);
    return i;
  }

  static Uint8List _plain(Color c) {
    final p = Uint8List(_w * _h * 4);
    for (var i = 0; i < _w * _h; i++) { p[i * 4] = (c.r * 255).round(); p[i * 4 + 1] = (c.g * 255).round(); p[i * 4 + 2] = (c.b * 255).round(); p[i * 4 + 3] = 255; }
    return p;
  }

  /// The upper part of the picture, where faces and skies are, made as small as the light.
  static Future<Uint8List?> _read(String url) async {
    final done = Completer<ui.Image?>();
    final stream = ResizeImage(picture(url), width: 96).resolve(ImageConfiguration.empty);
    late final ImageStreamListener l;
    l = ImageStreamListener((i, _) { if (!done.isCompleted) { done.complete(i.image.clone()); } i.dispose(); }, onError: (_, _) { if (!done.isCompleted) done.complete(null); });
    stream.addListener(l);
    final i = await done.future;
    stream.removeListener(l);
    if (i == null) return null;
    final rec = ui.PictureRecorder(), high = i.height > i.width ? i.width * .9 : i.height.toDouble();
    Canvas(rec).drawImageRect(i, Rect.fromLTWH(0, 0, i.width.toDouble(), high), Rect.fromLTWH(0, 0, _w.toDouble(), _h.toDouble()), Paint()..filterQuality = FilterQuality.medium);
    final pic = rec.endRecording(), small = await pic.toImage(_w, _h), b = await small.toByteData();
    pic.dispose(); small.dispose(); i.dispose();
    return b?.buffer.asUint8List();
  }

  static Future<ui.Image> _make(Uint8List p) { final c = Completer<ui.Image>(); ui.decodeImageFromPixels(p, _w, _h, ui.PixelFormat.rgba8888, c.complete); return c.future; }
  static double _soft(double from, double to, double v) { final t = ((v - from) / (to - from)).clamp(0.0, 1.0); return t * t * (3 - 2 * t); }

  static Uint8List _shine(Uint8List src, bool tall) {
    final p = Float32List(_w * _h * 3);
    for (var i = 0; i < _w * _h; i++) { for (var c = 0; c < 3; c++) { p[i * 3 + c] = src[i * 4 + c].toDouble(); } }
    for (var k = 0; k < 3; k++) { _blur(p, _w, _h, 1, _w, 6); _blur(p, _h, _w, _w, 1, 5); }
    final out = Uint8List(_w * _h * 4);
    for (var y = 0; y < _h; y++) {
      for (var x = 0; x < _w; x++) {
        final i = y * _w + x, u = x / (_w - 1), v = y / (_h - 1);
        // From the upper right, where the picture is, so that the menu stays dark; on an upright screen from above.
        final m = tall ? 1 - _soft(.04, .62, v) : _soft(.05, .62, u) * (1 - .72 * _soft(.3, 1, v));
        final c = HSVColor.fromColor(Color.fromARGB(255, p[i * 3].round().clamp(0, 255), p[i * 3 + 1].round().clamp(0, 255), p[i * 3 + 2].round().clamp(0, 255)));
        final full = min(1.0, c.saturation * 1.8); // pale pictures would only make a grey fog, so they shine less
        final s = min(.92, c.saturation * (1.6 - .45 * full)), a = min(.62, .08 + c.value * .62) * (.38 + .62 * full) * m, o = HSVColor.fromAHSV(1, c.hue, s, 1).toColor();
        // Only as solid as it is bright: the same on black. Multiplied already, as pictures are.
        out[i * 4] = (o.r * a * 255).round(); out[i * 4 + 1] = (o.g * a * 255).round(); out[i * 4 + 2] = (o.b * a * 255).round(); out[i * 4 + 3] = (a * 255).round();
      }
    }
    return out;
  }

  /// One pass along lines of n pixels, step apart.
  static void _blur(Float32List p, int n, int lines, int step, int next, int r) {
    final o = Float32List(n * 3), d = 2 * r + 1;
    for (var l = 0; l < lines; l++) {
      for (var c = 0; c < 3; c++) {
        final a = l * next;
        double at(int i) => p[(a + i.clamp(0, n - 1) * step) * 3 + c];
        var sum = 0.0;
        for (var i = -r; i <= r; i++) { sum += at(i); }
        for (var i = 0; i < n; i++) { o[i * 3 + c] = sum / d; sum += at(i + r + 1) - at(i - r); }
      }
      for (var i = 0; i < n; i++) { for (var c = 0; c < 3; c++) { p[(l * next + i * step) * 3 + c] = o[i * 3 + c]; } }
    }
  }
}

ImageProvider picture(String url) => url.startsWith('assets/') ? AssetImage(url) : url.startsWith('file:') ? FileImage(File(url.substring(5))) : KeptPicture.folder == null ? NetworkImage(url) as ImageProvider : KeptPicture(url); // "file:" and a path: beside a film in a folder

const _tones = [0xFF1E3A6E, 0xFF6B1722, 0xFF155E63, 0xFF7A4A1E, 0xFF3E2A63, 0xFF2F5D3A, 0xFF35507E, 0xFF8A3B2A, 0xFF5A6121, 0xFF6A2E5B, 0xFF1F7A5A, 0xFF2B5AA0];

/// Always the same colour for the same name.
Color tone(String name) => Color(_tones[name.codeUnits.fold(0, (a, b) => (a * 31 + b) & 0xFFFFFF) % _tones.length]);

/// The shape of something that is still loading. One soft light passes over all of them from left to right, as if they were one page. They appear only after a moment, so what is there at once never flickers.
class Pulse extends StatefulWidget {
  const Pulse({super.key, this.radius = 10, this.width, this.height});
  final double radius;
  final double? width, height;
  @override
  State<Pulse> createState() => _PulseState();
}

class _PulseState extends State<Pulse> with SingleTickerProviderStateMixin {
  final time = ValueNotifier(0.0);
  late final Ticker tick = createTicker((t) => time.value = t.inMicroseconds / 1e6);
  @override
  void initState() { super.initState(); tick.start(); }
  @override
  void dispose() { tick.dispose(); time.dispose(); super.dispose(); }
  @override
  Widget build(BuildContext context) => ExcludeSemantics(child: SizedBox(width: widget.width, height: widget.height, child: _Bone(time, widget.radius, MediaQuery.disableAnimationsOf(context))));
}

class _Bone extends LeafRenderObjectWidget {
  const _Bone(this.time, this.radius, this.still);
  final ValueNotifier<double> time;
  final double radius;
  final bool still;
  @override
  RenderObject createRenderObject(BuildContext context) => _RenderBone(time, radius, still);
  @override
  void updateRenderObject(BuildContext context, _RenderBone r) => r..radius = radius..still = still;
}

class _RenderBone extends RenderBox {
  _RenderBone(this.time, this.radius, this.still);
  final ValueNotifier<double> time;
  double radius;
  bool still;
  static const _grey = Color(0x17FFFFFF), _light = Color(0x30FFFFFF);
  @override
  bool get isRepaintBoundary => true;
  @override
  void attach(PipelineOwner owner) { super.attach(owner); time.addListener(markNeedsPaint); }
  @override
  void detach() { time.removeListener(markNeedsPaint); super.detach(); }
  @override
  void performLayout() => size = constraints.biggest.isFinite ? constraints.biggest : constraints.constrain(const Size(100, 20));
  @override
  void paint(PaintingContext context, Offset offset) {
    final seen = still ? 1.0 : ((time.value - .12) / .18).clamp(0.0, 1.0);
    if (seen == 0) return;
    final p = Paint();
    if (still) { p.color = _grey; } else {
      final part = min(1.0, (SchedulerBinding.instance.currentSystemFrameTimeStamp.inMilliseconds % 1800) / 1500), at = localToGlobal(Offset.zero), x = offset.dx - at.dx - 700 + part * 2600;
      p.shader = ui.Gradient.linear(Offset(x, offset.dy - at.dy), Offset(x + 535, offset.dy - at.dy + 195), [_grey, _light, _grey].map((c) => c.withValues(alpha: c.a * seen)).toList(), const [0, .5, 1]);
    }
    context.canvas.drawRRect(RRect.fromRectAndRadius(offset & size, Radius.circular(radius)), p);
  }
}
