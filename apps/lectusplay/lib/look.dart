import 'dart:ui' show ColorSpace;

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

/// The person's colour of the app, one of the eight of the TV. It is chosen in Settings, Look.
class Theme8 extends ChangeNotifier {
  static const all = <String, Color>{
    'Purple': Color(0xFF7C3AED), 'Blue': Color(0xFF2563EB), 'Teal': Color(0xFF0F766E), 'Green': Color(0xFF15803D), 'Orange': Color(0xFFC2410C), 'Red': Color(0xFFC81E1E), 'Pink': Color(0xFFBE185D), 'White': Color(0xFFFFFFFF),
  };
  static final one = Theme8();
  String name = 'Purple';
  List<Color> _now = _made('Purple');

  /// Main, a darker one for tiles, a light one for small marks and lines, the chosen row, and what stands on the main one. The same rules as Ui.theme() of the TV.
  static List<Color> _made(String name) {
    if (name == 'Purple') return const [Color(0xFF7C3AED), Color(0xFF6D28D9), Color(0xFFC4A5FF), Color(0x8C7C3AED), Color(0xFFFFFFFF)];
    final c = all[name]!, white = name == 'White';
    return [c, white ? const Color(0xFFE5E2EA) : Color.lerp(c, const Color(0xFF000000), .14)!, white ? c : Color.lerp(c, const Color(0xFFFFFFFF), .56)!, c.withValues(alpha: white ? .28 : .55), white ? Hue.ink : const Color(0xFFFFFFFF)];
  }

  /// Before the first picture.
  void begin(String to) { _take(to); built = name; changed = false; }
  void _take(String to) { if (all.containsKey(to)) { name = to; _now = _made(to); } }
  void use(String to) {
    if (to == name || !all.containsKey(to)) return;
    _take(to);
    changed = true;
    notifyListeners();
  }

  /// Another one was chosen since the app opened, and the one that everything on the screen was built with.
  bool changed = false;
  String built = 'Purple';
}

/// One of the colours that follow the person's choice. It can stand in const widgets: what it is, is asked when it is painted. lib/main.dart builds everything anew when the choice changes.
class _Own extends Color {
  const _Own(this.part) : super(0);
  final int part;
  Color get _is => Theme8.one._now[part];
  @override
  double get a => _is.a;
  @override
  double get r => _is.r;
  @override
  double get g => _is.g;
  @override
  double get b => _is.b;
  // As it is now, no longer following.
  @override
  Color withValues({double? alpha, double? red, double? green, double? blue, ColorSpace? colorSpace}) => _is.withValues(alpha: alpha, red: red, green: green, blue: blue, colorSpace: colorSpace);
  @override
  bool operator ==(Object other) => other is _Own && other.part == part;
  @override
  int get hashCode => part;
}

/// LectusPlay's colours. One main colour (purple, unless somebody chose another), white, and true black; no greys as backgrounds.
abstract final class Hue {
  static const Color purple = _Own(0), tile = _Own(1), lilac = _Own(2);
  static const Color here = _Own(3); // the chosen row, tab or season
  static const Color on = _Own(4); // words and icons on the main colour
  static const ink = Color(0xFF1B0B33);
  static const soft = Color(0xFFC9C3D6), dim = Color(0xFFA39CB3), bright = Color(0xFFEDE9F5);
  static const glass = Color(0x1FFFFFFF), shade = Color(0x99000000), sheet = Color(0xFF15101D), field = Color(0xFF1A1522), rule = Color(0xFF2A2435);
  static const line = Color(0xFF3A3047); // round an empty place, such as Add among the people
  static const good = Color(0xFF4ADE80), wait = Color(0xFFFBBF24), bad = Color(0xFFF87171), now = Color(0xFFFBBF77);
}

TextStyle type(double size, [int weight = 500, Color color = const Color(0xFFFFFFFF), double? line, double spacing = 0]) => TextStyle(
  fontFamily: 'Schibsted', fontSize: size, height: (line ?? (size * 1.35).roundToDouble()) / size, letterSpacing: spacing, color: color,
  fontWeight: weight >= 700 ? FontWeight.w700 : weight >= 600 ? FontWeight.w600 : FontWeight.w500, decoration: TextDecoration.none);

/// How much room there is. The layout follows the window, not the name of the device.
enum Room {
  phone, upright, wide, desk;

  static Room of(BuildContext context) {
    final s = MediaQuery.sizeOf(context);
    if (s.shortestSide < 600 && s.width < 1000) return phone;
    if (s.width < 900) return upright;
    return s.width >= 1280 && s.height >= 700 && !_touch ? desk : wide;
  }

  static bool get _touch => defaultTargetPlatform == TargetPlatform.iOS || defaultTargetPlatform == TargetPlatform.android;

  /// The five places stand at the left: always on wide windows, and on a phone on its side.
  bool aside(Size s) => switch (this) { phone => s.width > s.height, upright => false, _ => true };

  /// Fingers, no pointer: buttons stand where a pointer would do.
  static bool get touch => _touch;

  /// Space between the edge of the screen and what is on it.
  double get side => switch (this) { phone => 20, upright => 36, wide => 28, desk => 40 };
  double get poster => switch (this) { phone => 102, upright => 142, wide => 132, desk => 138 };
  double get channel => switch (this) { phone => 210, upright => 250, wide => 230, desk => 240 };
  double get gap => this == phone ? 10 : 14;
  bool get big => this != phone;
}

/// The measures of a page on a laptop or a wide tablet: those of the TV times 0.75 at 1440 x 900, and a little smaller or larger with the window.
class Sizes {
  const Sizes._(this.k, this.wide);
  factory Sizes.of(BuildContext context) {
    final s = MediaQuery.sizeOf(context), wide = Room.of(context) != Room.desk;
    final x = wide ? s.width / 1180 : s.width / 1440, y = wide ? s.height / 820 : s.height / 900;
    return Sizes._((x < y ? x : y).clamp(wide ? .8 : .84, 1.4).toDouble(), wide);
  }

  final double k;

  /// A tablet, or a small window.
  final bool wide;
  double get left => wide ? 100 : 104;
  double get right => (56 * k).roundToDouble();
  double get name => ((wide ? 52 : 60) * k).roundToDouble();
  double get words => (18 * k).clamp(16, 22).toDouble();
  double get head => (20 * k).clamp(18, 26).toDouble();

  /// From the top of the page: the name of the title, the standing poster, the first row.
  double get top => ((wide ? 84 : 112) * k).roundToDouble();
  double get picture => (64 * k).roundToDouble();
  double get rows => ((wide ? 410 : 420) * k).roundToDouble();
  double get tall => ((wide ? 206 : 226) * k).roundToDouble();
  double get poster => ((wide ? 138 : 150) * k).roundToDouble();
  double get gap => (16 * k).roundToDouble();
  double get between => ((wide ? 30 : 34) * k).roundToDouble();
}
