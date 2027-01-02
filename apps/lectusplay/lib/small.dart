import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'engine.dart';
import 'parts.dart';

/// The small window of a computer: the app's own, made small, without its frame, and over all others. Telephones and browsers have one of the system.
class SmallWindow {
  static const _line = MethodChannel('lectusplay/small');
  static bool can = false;
  static final on = ValueNotifier(false);

  static void start() {
    _line.invokeMethod<bool>('can').then((v) { can = v ?? false; if (can) deck.addListener(_look); }, onError: (_) {});
  }
  // What played is over: the window is as it was.
  static void _look() { if (on.value && deck.engine == null) unawaited(set(false)); }

  static Future<void> set(bool v) async {
    if (v == on.value || !can) return;
    on.value = v;
    deck.stir();
    try { await _line.invokeMethod<void>('set', v); } catch (_) { on.value = false; deck.stir(); }
  }
  static void drag() => _line.invokeMethod<void>('drag').ignore();
}

/// The pages behind the small window keep the size they had, so that nothing is laid out anew and every place is found again.
class StaysLarge extends StatefulWidget {
  const StaysLarge({super.key, required this.child});
  final Widget child;
  @override
  State<StaysLarge> createState() => _StaysLargeState();
}

class _StaysLargeState extends State<StaysLarge> {
  MediaQueryData? was;
  @override
  Widget build(BuildContext context) => ValueListenableBuilder(valueListenable: SmallWindow.on, child: widget.child, builder: (context, small, child) {
    final now = MediaQuery.of(context);
    // While it grows back it is still too small for a moment. Where there is no such window the size is always true: a phone is turned upright again, or closed.
    if (!small && (!SmallWindow.can || was == null || now.size.width >= 560 || now.size.width >= was!.size.width)) was = now;
    final m = was ?? now;
    return ClipRect(child: OverflowBox(alignment: Alignment.topLeft, minWidth: m.size.width, maxWidth: m.size.width, minHeight: m.size.height, maxHeight: m.size.height, child: MediaQuery(data: m, child: child!)));
  });
}

/// The picture, and what one needs over it while the pointer is there. Pulled anywhere, the window moves.
class SmallFace extends StatefulWidget {
  const SmallFace(this.engine, {super.key});
  final Engine engine;
  @override
  State<SmallFace> createState() => _SmallFaceState();
}

class _SmallFaceState extends State<SmallFace> {
  bool over = false;
  Timer? away;
  void _near() { away?.cancel(); away = Timer(const Duration(seconds: 3), () { if (mounted) setState(() => over = false); }); if (!over) setState(() => over = true); }
  final _last = Stopwatch();
  void _press() {
    if (_last.isRunning && _last.elapsedMilliseconds < 300) { unawaited(SmallWindow.set(false)); return; }
    _last..reset()..start();
    _near();
  }
  @override
  void dispose() { away?.cancel(); super.dispose(); }

  @override
  Widget build(BuildContext context) {
    final e = widget.engine;
    return MouseRegion(onHover: (_) => _near(), onExit: (_) { away?.cancel(); setState(() => over = false); }, child: ColoredBox(color: const Color(0xFF000000), child: Stack(fit: StackFit.expand, children: [
        e.view(fit: BoxFit.contain),
        // A double press is counted here: a recognizer for it would make the buttons wait for a second press.
        GestureDetector(behavior: HitTestBehavior.opaque, onPanStart: (_) => SmallWindow.drag(), onTap: _press),
        IgnorePointer(ignoring: !over, child: ExcludeFocus(child: AnimatedOpacity(opacity: over ? 1 : 0, duration: const Duration(milliseconds: 140), child: Stack(fit: StackFit.expand, children: [
          const IgnorePointer(child: ColoredBox(color: Color(0x66000000))),
          Positioned(left: 10, top: 10, child: Round('popup', 'Back to the window', () => SmallWindow.set(false), size: 38, inner: 20, color: const Color(0x00000000))),
          Center(child: ListenableBuilder(listenable: e, builder: (_, _) => Round(e.playing ? 'pause' : 'play', e.playing ? 'Pause' : 'Play', () => e.playing ? e.pause() : e.play(), size: 60, inner: 34, color: const Color(0x00000000)))),
        ])))),
      ])));
  }
}
