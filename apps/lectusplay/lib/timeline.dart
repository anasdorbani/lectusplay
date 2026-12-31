import 'dart:math';

import 'package:flutter/widgets.dart';

import 'light.dart' show picture;

/// Small pictures along a film: [across] by [down] of them on each sheet, one for every so many milliseconds.
class Timeline {
  const Timeline({required this.sheets, required this.width, required this.height, this.across = 1, this.down = 1, required this.every, required this.count});
  final List<String> sheets;
  final int width, height, across, down, every, count;

  /// Which sheet, and which place on it, shows this moment; null when there is none.
  (String, int, int)? at(Duration t) {
    if (every <= 0 || count <= 0 || across <= 0 || down <= 0 || t.isNegative) return null;
    final n = min(t.inMilliseconds ~/ every, count - 1), sheet = n ~/ (across * down), i = n % (across * down);
    return sheet >= sheets.length || sheets[sheet].isEmpty ? null : (sheets[sheet], i % across, i ~/ across);
  }
}

/// The picture of one moment. While its sheet is on its way the one before stays, and where there is none it takes no place at all.
class Moment extends StatefulWidget {
  const Moment(this.line, this.at, {super.key, required this.width, this.radius = 9});
  final Timeline line;
  final Duration at;
  final double width, radius;
  @override
  State<Moment> createState() => _MomentState();
}

class _MomentState extends State<Moment> {
  (String, int, int)? place; // of what is shown
  ImageInfo? shown;
  ImageStream? asked;
  String url = '';
  late final hears = ImageStreamListener((i, _) {
    if (!mounted) return i.dispose();
    setState(() { shown?.dispose(); shown = i; place = widget.line.at(widget.at); });
  }, onError: (_, _) { if (mounted) setState(() { shown?.dispose(); shown = null; url = ''; }); }); // not made yet: asked again at the next place

  @override
  void didChangeDependencies() { super.didChangeDependencies(); _ask(); }
  @override
  void didUpdateWidget(Moment old) { super.didUpdateWidget(old); _ask(); }
  void _ask() {
    final p = widget.line.at(widget.at);
    if (p == null) return;
    if (p.$1 == url) { if (shown != null && asked != null) place = p; return; }
    asked?.removeListener(hears);
    url = p.$1;
    asked = picture(url).resolve(createLocalImageConfiguration(context))..addListener(hears);
  }

  @override
  void dispose() { asked?.removeListener(hears); shown?.dispose(); super.dispose(); }

  @override
  Widget build(BuildContext context) {
    final i = shown, p = place, l = widget.line;
    if (i == null || p == null) return const SizedBox.shrink();
    return ClipRRect(borderRadius: BorderRadius.circular(widget.radius), child: CustomPaint(size: Size(widget.width, widget.width * l.height / l.width), painter: _One(i, p.$2, p.$3, l)));
  }
}

class _One extends CustomPainter {
  _One(this.i, this.x, this.y, this.l);
  final ImageInfo i;
  final int x, y;
  final Timeline l;
  @override
  void paint(Canvas canvas, Size size) {
    // By the sheet itself: a browser or a server may have made it smaller.
    final w = i.image.width / l.across, h = i.image.height / l.down;
    canvas.drawImageRect(i.image, Rect.fromLTWH(x * w, y * h, w, h), Offset.zero & size, Paint()..filterQuality = FilterQuality.medium);
  }
  @override
  bool shouldRepaint(_One old) => old.i != i || old.x != x || old.y != y;
}
