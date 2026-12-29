import 'dart:convert';
import 'dart:math';
import 'dart:ui' as ui;

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'data.dart' show Person, personColors;
import 'look.dart';

/// The profile pictures: assets/start/faces.json, a copy of design/brand/faces.json. Names, colours, order and drawings all come from it, so another set needs no work here.
/// Characters have layers on 100 x 100, each in a colour of its own or in one of the five tones of the person's colour; the round ground is the first tone.
class Faces extends ChangeNotifier {
  Faces._();
  static final one = Faces._();
  Map<String, List<Color>> _tones = const {};
  Map<String, List<(Object, Path)>> _layers = const {};
  final _drawn = <(String, String), ui.Picture>{};
  Future<void>? _coming;

  /// The app waits for it before its first picture. Without that they come a moment later.
  Future<void> load() => _coming ??= rootBundle.loadString('assets/start/faces.json').then(read);

  static Color _color(String hex) => Color(0xFF000000 | int.parse(hex.substring(1), radix: 16));
  void read(String json) {
    final all = jsonDecode(json) as Map<String, dynamic>;
    List<Map<String, dynamic>> list(String k) => (all[k] as List).cast();
    _tones = {for (final c in list('colors')) c['name'] as String: [for (final t in c['tones'] as List) _color(t as String)]};
    _layers = {for (final f in list('faces')) f['name'] as String: [for (final l in (f['layers'] as List).cast<List<dynamic>>()) (l[0] is String ? _color(l[0] as String) : l[0] as int, pathOf(l[1] as String))]};
    personColors = colors; // so that a new person gets one nobody has
    _drawn.clear();
    notifyListeners();
  }

  /// Each is drawn once and kept, at no particular size.
  ui.Picture? _picture(String face, String color) {
    final layers = _layers[face] ?? _layers.values.firstOrNull, tones = _tones[color] ?? _tones.values.firstOrNull;
    if (layers == null || tones == null) return null;
    return _drawn[(face, color)] ??= () {
      final r = ui.PictureRecorder(), c = Canvas(r, _box)..clipPath(Path()..addOval(_box))..drawPaint(Paint()..color = tones[0]);
      for (final (paint, path) in layers) { c.drawPath(path, Paint()..color = paint is int ? tones[paint] : paint as Color); }
      return r.endRecording();
    }();
  }
}

const _box = Rect.fromLTWH(0, 0, 100, 100);

/// The names of the characters and of the colours, in the order they are shown.
List<String> get faces => Faces.one._layers.keys.toList(growable: false);
List<String> get colors => Faces.one._tones.keys.toList(growable: false);

// What somebody does not have, or this version does not know, comes from the id: the same on every device.
String _known(String name, List<String> all, String id) => all.isEmpty || all.contains(name) ? name : all[(int.tryParse(id) ?? 0) % all.length];
String faceOf(Person p) => _known(p.face, faces, p.id);
String colorOf(Person p) => _known(p.color, colors, p.id);

/// The highlight: a white ring with a black gap round something round.
BoxDecoration? ringed(bool on, double size) {
  final k = max(3.0, size * .022);
  return on ? BoxDecoration(shape: BoxShape.circle, boxShadow: [BoxShadow(color: const Color(0xFFFFFFFF), spreadRadius: k * 2), BoxShadow(color: const Color(0xFF000000), spreadRadius: k)]) : null;
}

/// Somebody's picture: a circle, sharp at any size. With [on] it has the ring.
class Face extends StatelessWidget {
  const Face(this.face, {super.key, required this.color, this.size = 40, this.on = false});
  Face.of(Person p, {super.key, this.size = 40, this.on = false}) : face = faceOf(p), color = colorOf(p);
  final String face, color;
  final double size;
  final bool on;
  @override
  Widget build(BuildContext context) {
    if (Faces.one._layers.isEmpty) Faces.one.load().ignore();
    return DecoratedBox(decoration: ringed(on, size) ?? const BoxDecoration(), child: CustomPaint(size: Size.square(size), painter: _FacePainter(face, color)));
  }
}

class _FacePainter extends CustomPainter {
  _FacePainter(this.face, this.color) : super(repaint: Faces.one);
  final String face, color;
  @override
  void paint(Canvas canvas, Size size) {
    final p = Faces.one._picture(face, color);
    if (p == null) return;
    canvas..save()..scale(size.width / 100, size.height / 100)..drawPicture(p)..restore();
  }

  @override
  bool shouldRepaint(_FacePainter old) => old.face != face || old.color != color;
}

/// One of the colours to choose from.
class Tint extends StatelessWidget {
  const Tint(this.color, {super.key, this.size = 44, this.on = false});
  final String color;
  final double size;
  final bool on;
  @override
  Widget build(BuildContext context) => DecoratedBox(decoration: ringed(on, size) ?? const BoxDecoration(), child: Container(width: size, height: size, decoration: BoxDecoration(shape: BoxShape.circle, color: Faces.one._tones[color]?.first ?? Hue.field)));
}

/// A [Face] or a [Tint] to press; [child] gets whether it has the ring. Pointed at or highlighted it is 6 % larger.
/// With [chosen] the ring says which one is chosen, otherwise which one is highlighted.
class RoundChoice extends StatefulWidget {
  const RoundChoice({super.key, required this.label, required this.onTap, required this.size, required this.child, this.chosen, this.high = false, this.node});
  final String label;
  final double size;
  final bool? chosen;

  final FocusNode? node;

  /// For a page that moves its highlight itself.
  final bool high;
  final VoidCallback? onTap;
  final Widget Function(bool on) child;
  @override
  State<RoundChoice> createState() => _RoundChoiceState();
}

class _RoundChoiceState extends State<RoundChoice> {
  bool lit = false, over = false, down = false;
  @override
  Widget build(BuildContext context) => Semantics(
    button: true, label: widget.label, selected: widget.chosen, excludeSemantics: true, onTap: widget.onTap,
    child: FocusableActionDetector(
      focusNode: widget.node, enabled: widget.onTap != null, mouseCursor: SystemMouseCursors.click, onShowFocusHighlight: (v) => setState(() => lit = v), onShowHoverHighlight: (v) => setState(() => over = v),
      actions: {ActivateIntent: CallbackAction<ActivateIntent>(onInvoke: (_) { widget.onTap?.call(); return null; })},
      child: GestureDetector(
        behavior: HitTestBehavior.opaque, onTap: widget.onTap, onTapDown: (_) => setState(() => down = true), onTapUp: (_) => setState(() => down = false), onTapCancel: () => setState(() => down = false),
        child: SizedBox.square(dimension: widget.size < 44 ? 44 : widget.size, child: Center(child: AnimatedScale(
          scale: down ? .96 : lit || over || widget.high ? 1.06 : 1, duration: const Duration(milliseconds: 150), curve: Curves.easeOut,
          child: widget.child(widget.chosen ?? (lit || over))))))));
}

/// The path of an SVG, as far as our pictures use it: M L C Z, all of them absolute.
Path pathOf(String d) {
  final p = Path();
  for (final m in RegExp(r'([MLCZ])([^A-Z]*)').allMatches(d)) {
    final n = [for (final v in RegExp(r'-?(\d+\.?\d*|\.\d+)').allMatches(m[2]!)) double.parse(v[0]!)], c = m[1]!, k = c == 'C' ? 6 : 2;
    if (c == 'Z') { p.close(); continue; }
    for (var i = 0; i + k <= n.length; i += k) {
      if (c == 'C') { p.cubicTo(n[i], n[i + 1], n[i + 2], n[i + 3], n[i + 4], n[i + 5]); } else if (c == 'M' && i == 0) { p.moveTo(n[0], n[1]); } else { p.lineTo(n[i], n[i + 1]); }
    }
  }
  return p;
}
