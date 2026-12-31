import 'dart:async';
import 'dart:math';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/widgets.dart';

import 'light.dart' show picture;

/// What the dots of a picture say about it. The TV app decides the same way (DESIGN.md, "A drawn name" and "Bars").

/// Whether a drawn name can stand on the black page: its ground is see-through, and it is not itself dark.
/// Of the dots along its four edges at least a quarter must be see-through (less than a tenth there), and all dots that are there must be at least a quarter bright on average.
bool stands(Uint8List rgba, int wide, int high) {
  if (wide < 2 || high < 2 || rgba.length < wide * high * 4) return false;
  int alpha(int x, int y) => rgba[(y * wide + x) * 4 + 3];
  var clear = 0, edge = 0;
  void look(int x, int y) { edge++; if (alpha(x, y) < 26) clear++; }
  for (var x = 0; x < wide; x++) { look(x, 0); look(x, high - 1); }
  for (var y = 1; y < high - 1; y++) { look(0, y); look(wide - 1, y); }
  if (clear * 4 < edge) return false;
  var there = 0.0, light = 0.0;
  for (var i = 0; i + 3 < wide * high * 4; i += 4) {
    final a = rgba[i + 3] / 255;
    if (a < .1) continue;
    there += a; light += a * _bright(rgba, i);
  }
  return there > 0 && light / there >= .25;
}
double _bright(Uint8List p, int i) => (p[i] * .299 + p[i + 1] * .587 + p[i + 2] * .114) / 255;

/// How much of the width a black bar takes at the left, and the same at the right, of an old picture that somebody made wide: 0 for none.
/// Both sides must be black from top to bottom, about as wide as each other, between 4 and 30 of 100, with something between them.
double bars(Uint8List rgba, int wide, int high) {
  if (wide < 25 || high < 2 || rgba.length < wide * high * 4) return 0;
  final step = max(1, high ~/ 60);
  bool black(int x) { for (var y = 0; y < high; y += step) { if (_bright(rgba, (y * wide + x) * 4) > .07) return false; } return true; }
  var l = 0, r = 0;
  while (l < wide ~/ 2 && black(l)) { l++; }
  while (r < wide ~/ 2 && black(wide - 1 - r)) { r++; }
  final a = max(l, r) / wide;
  return min(l, r) / wide < .04 || a > .3 || (l - r).abs() / wide > .03 ? 0 : a;
}

/// Asks the dots of a picture once and keeps the answer.
class Asked<T> {
  Asked(this.what, this.none, {this.wide = 240});
  final T Function(Uint8List rgba, int wide, int high) what;

  /// The answer for a picture that does not come.
  final T none;
  final int wide;
  final _known = <String, T>{};
  T? now(String url) => _known[url];

  Future<T> of(String url) {
    if (_known[url] case final T k) return Future.value(k);
    final done = Completer<T>(), stream = ResizeImage(picture(url), width: wide, policy: ResizeImagePolicy.fit).resolve(ImageConfiguration.empty);
    late final ImageStreamListener hears;
    hears = ImageStreamListener((i, _) async {
      stream.removeListener(hears);
      var said = none;
      try {
        final b = await i.image.toByteData(format: ui.ImageByteFormat.rawStraightRgba);
        if (b != null) said = what(b.buffer.asUint8List(), i.image.width, i.image.height);
        if (_known.length > 400) _known.remove(_known.keys.first);
        _known[url] = said;
      } catch (_) { /* then it is shown as it is */ } finally { i.dispose(); }
      if (!done.isCompleted) done.complete(said);
    }, onError: (_, _) { stream.removeListener(hears); if (!done.isCompleted) done.complete(none); });
    stream.addListener(hears);
    return done.future;
  }
}

final drawnNames = Asked<bool>(stands, false), sideBars = Asked<double>(bars, 0);
