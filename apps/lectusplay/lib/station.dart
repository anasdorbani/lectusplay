import 'dart:async';
import 'dart:convert';
import 'dart:math';
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import 'data.dart';
import 'light.dart' show picture;
import 'look.dart';
import 'parts.dart';

/// The ground of a channel: a soft gradient of its logo's own main colour, dark or light so that the logo stands out. It is measured once, and kept.
class Ground {
  const Ground(this.top, this.low, {this.light = false});

  /// Of one colour, full and then dark.
  factory Ground.plain(Color c) { final h = HSVColor.fromColor(c); return Ground(h.withValue(min(.78, h.value + .12)).toColor(), h.withValue(.3).toColor()); }
  final Color top, low;

  /// Words on it are dark.
  final bool light;
  Color get ink => light ? Hue.ink : const Color(0xFFFFFFFF);
  Gradient get gradient => LinearGradient(begin: Alignment.topLeft, end: Alignment.bottomRight, colors: [top, low]);

  static double _lum(double r, double g, double b) { double l(double c) => pow(c / 255, 2.2).toDouble(); return .2126 * l(r) + .7152 * l(g) + .0722 * l(b); }
  static double _against(double a, double b) => (max(a, b) + .05) / (min(a, b) + .05);

  /// From the dots of a logo, four bytes each: red, green, blue, and how solid.
  static Ground of(Uint8List p, int wide) {
    final n = p.length ~/ 4, high = n ~/ wide, bins = List.generate(24, (_) => [0.0, 0.0, 0.0, 0.0]);
    var solid = 0, r = 0.0, g = 0.0, b = 0.0, colour = 0.0;
    final lums = <double>[];
    for (var i = 0; i < n; i++) {
      final a = p[i * 4 + 3];
      if (a < 128) continue;
      // Drawn pictures are multiplied by how solid they are.
      final x = p[i * 4] * 255 / a, y = p[i * 4 + 1] * 255 / a, z = p[i * 4 + 2] * 255 / a;
      solid++; r += x; g += y; b += z;
      lums.add(_lum(x, y, z));
      final h = HSVColor.fromColor(Color.fromARGB(255, x.round().clamp(0, 255), y.round().clamp(0, 255), z.round().clamp(0, 255)));
      if (h.saturation < .28 || h.value < .2) continue;
      final w = h.saturation * h.value, q = bins[(h.hue ~/ 15) % 24];
      q[0] += w; q[1] += x * w; q[2] += y * w; q[3] += z * w; colour += w;
    }
    if (solid == 0) return const Ground(Color(0xFF3A3448), Color(0xFF16121F));
    Color at(int x, int y) { final i = (y * wide + x) * 4; return Color.fromARGB(255, p[i], p[i + 1], p[i + 2]); }
    // A logo that fills its picture brings its ground along: its corners say which.
    final corners = [(0, 0), (wide - 1, 0), (0, high - 1), (wide - 1, high - 1)];
    if (solid > n * .97 && corners.every((c) => _near(at(c.$1, c.$2), at(0, 0)))) {
      final c = at(0, 0), l = _lum(c.r * 255, c.g * 255, c.b * 255);
      return Ground(c, l > .35 ? c : Color.lerp(c, const Color(0xFF000000), .25)!, light: l > .35);
    }
    final best = bins.reduce((a, b) => b[0] > a[0] ? b : a), grey = colour < solid * .06;
    final main = HSVColor.fromColor(grey ? Color.fromARGB(255, r ~/ solid, g ~/ solid, b ~/ solid) : Color.fromARGB(255, best[1] ~/ best[0], best[2] ~/ best[0], best[3] ~/ best[0]));
    final hue = main.hue, s = grey ? .12 : main.saturation.clamp(.45, .88).toDouble();
    Ground make(double s1, double v1, double s2, double v2, bool light) => Ground(HSVColor.fromAHSV(1, hue, s1, v1).toColor(), HSVColor.fromAHSV(1, hue, s2, v2).toColor(), light: light);
    final ways = [make(s, grey ? .3 : .72, s, grey ? .12 : .3, false), make(s, .3, s, .1, false), make(s * .16, .97, s * .3, .84, true)];
    // How much of the logo is seen on it.
    double seen(Ground w) { final m = Color.lerp(w.top, w.low, .4)!, l = _lum(m.r * 255, m.g * 255, m.b * 255); return lums.where((x) => _against(x, l) > 1.9).length / lums.length; }
    final how = [for (final w in ways) seen(w)];
    for (var i = 0; i < ways.length; i++) { if (how[i] > .72) return ways[i]; }
    return ways[how.indexOf(how.reduce(max))];
  }

  static bool _near(Color a, Color b) => ((a.r - b.r).abs() + (a.g - b.g).abs() + (a.b - b.b).abs()) < .12;

  // ---- once for each logo

  static final _known = <String, Ground>{}, _asked = <String, Future<Ground?>>{};
  static Library? _read;
  static Timer? _later;

  /// What was measured before, at once.
  static Ground? ready(Library lib, String url) {
    if (_read != lib) {
      _read = lib; _known.clear(); _asked.clear();
      try { for (final MapEntry(:key, :value) in (jsonDecode(lib.choice('grounds', '{}')) as Map).entries) { final l = value as List; _known[key as String] = Ground(Color(l[0] as int), Color(l[1] as int), light: l[2] == 1); } } catch (_) {}
    }
    return _known[url];
  }

  static Future<Ground?> find(Library lib, String url) => _asked[url] ??= () async {
    final done = Completer<ui.Image?>(), stream = ResizeImage(picture(url), width: 72).resolve(ImageConfiguration.empty);
    final l = ImageStreamListener((i, _) { if (!done.isCompleted) done.complete(i.image.clone()); i.dispose(); }, onError: (_, _) { if (!done.isCompleted) done.complete(null); });
    stream.addListener(l);
    final i = await done.future.timeout(const Duration(seconds: 20), onTimeout: () => null);
    stream.removeListener(l);
    if (i == null) { unawaited(Future(() => _asked.remove(url))); return null; }
    final b = await i.toByteData(), wide = i.width;
    i.dispose();
    if (b == null) return null;
    final g = _known[url] = of(b.buffer.asUint8List(), wide);
    // Many come at once while a row fills, and are written together.
    _later?.cancel();
    _later = Timer(const Duration(seconds: 4), () => _keep(lib));
    return g;
  }();

  static void _keep(Library lib) {
    if (_read != lib) return;
    final l = _known.entries.toList();
    lib.choose('grounds', jsonEncode({for (final e in l.skip(max(0, l.length - 800))) e.key: [e.value.top.toARGB32(), e.value.low.toARGB32(), e.value.light ? 1 : 0]}));
  }

  /// For tests.
  @visibleForTesting
  static void stop() { _later?.cancel(); _later = null; _read = null; }
}

/// Builds with the ground of a channel: its own colour at first, and that of its logo as soon as it is measured.
class Grounded extends StatefulWidget {
  const Grounded(this.channel, {super.key, required this.builder});
  final Channel channel;
  final Widget Function(BuildContext context, Ground ground) builder;
  @override
  State<Grounded> createState() => _GroundedState();
}

class _GroundedState extends State<Grounded> {
  Ground? ground;
  @override
  void initState() { super.initState(); _ask(); }
  @override
  void didUpdateWidget(Grounded oldWidget) { super.didUpdateWidget(oldWidget); if (oldWidget.channel.logo != widget.channel.logo) { ground = null; _ask(); } }
  void _ask() {
    final lib = LibraryOf.read(context), url = widget.channel.logo;
    if (url.isEmpty) return;
    ground = Ground.ready(lib, url);
    if (ground == null) Ground.find(lib, url).then((g) { if (mounted && g != null && url == widget.channel.logo) setState(() => ground = g); });
  }

  @override
  Widget build(BuildContext context) => widget.builder(context, ground ?? Ground.plain(Color(widget.channel.color)));
}

/// A channel as a wide card, 16:9: the ground of its logo, the logo in the middle, what is on and how far it is at the bottom.
class StationCard extends StatelessWidget {
  const StationCard(this.channel, {super.key, required this.width, required this.onTap, this.now, this.at, this.hold, this.lit, this.node, this.radius = 14, this.on = false});
  final Channel channel;
  final double width, radius;

  /// What is on, and the time it is.
  final Programme? now;
  final DateTime? at;
  final bool on;
  final VoidCallback? onTap, hold;
  final ValueChanged<bool>? lit;
  final FocusNode? node;
  @override
  Widget build(BuildContext context) {
    final p = now, high = width * 9 / 16, inner = (width * .06).roundToDouble();
    final name = Padding(padding: const EdgeInsets.symmetric(horizontal: 4), child: FittedBox(fit: BoxFit.scaleDown, child: Text(channel.name, maxLines: 1, style: type((width * .125).clamp(20, 36).toDouble(), 700, const Color(0xFFFFFFFF), null, -.5))));
    return Press(
      label: [channel.name, if (p != null) p.name].join(', '), chosen: on ? true : null, onTap: onTap, hold: hold, lift: true, lit: lit, node: node, radius: radius,
      child: Grounded(channel, builder: (_, g) => AnimatedContainer(
        duration: const Duration(milliseconds: 300), width: width, height: high, decoration: BoxDecoration(gradient: g.gradient, borderRadius: BorderRadius.circular(radius)), padding: EdgeInsets.fromLTRB(inner, inner, inner, inner * .85),
        child: ExcludeSemantics(child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Expanded(child: Center(child: channel.logo.isEmpty ? name : FractionallySizedBox(widthFactor: .74, heightFactor: .84, child: Pic(channel.logo, width: width * .74, clear: true, other: Center(child: name))))),
          if (p != null) ...[
            const SizedBox(height: 4),
            Text(p.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type((width * .06).clamp(13, 17).toDouble(), 600, g.ink)), SizedBox(height: high * .05),
            Far(p.part(at ?? DateTime.now()), color: g.ink),
          ],
        ])))));
  }
}
