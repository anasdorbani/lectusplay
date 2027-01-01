import 'dart:async';

import 'package:flutter/widgets.dart';

import '../data.dart';
import '../engine.dart';
import '../parts.dart';
import '../start.dart';
import 'music_bar.dart' show BarRoutes, OverBar;
import 'player.dart';
import 'player_line.dart' show PlayGlyph, Waiting;

/// What goes on, small, after the player of a phone or a tablet was pulled down. It keeps the place that is remembered, and ends with the film.
class Mini extends ChangeNotifier {
  Mini._();
  static final one = Mini._();

  Playing? playing;

  /// The same with the version that is watched, for the place that is remembered.
  Playing? _told;
  Library? _lib;
  Timer? _clock;
  AppLifecycleListener? _life;
  Duration _at = Duration.zero, _length = Duration.zero;
  int _turn = 0;

  void take(Library lib, Playing p, Playing told) {
    _lib = lib; playing = p; _told = told;
    _at = _length = Duration.zero;
    _clock ??= Timer.periodic(const Duration(seconds: 1), (_) => _tick());
    _life ??= AppLifecycleListener(onPause: () { tell(); final e = deck.engine; if (playing != null && e != null && !e.floating) e.pause(); });
    deck.addListener(_look);
    notifyListeners();
  }

  /// The large player has it again.
  void back() => _off();

  void close() { final p = playing; if (p == null) return; tell(); _off(); deck.close(p); }

  /// Where it is, for "Continue".
  void tell() { if (_told case final p? when !p.live && _at > Duration.zero) _lib?.watched(p, _at, _length); }

  void _off() {
    if (playing == null) return;
    _clock?.cancel(); _life?.dispose(); _clock = null; _life = null;
    deck.removeListener(_look);
    playing = _told = null;
    scheduleMicrotask(notifyListeners); // the large one takes it back while the page is being built
  }

  /// Something else plays now.
  void _look() { if (!identical(deck.playing, playing)) { tell(); _off(); } }

  void _tick() {
    final e = deck.engine;
    if (e == null || playing == null) return;
    if (!Start.inside || PlayerScreen.over) return close();
    if (!deck.ready) return;
    if (e.position > Duration.zero) _at = e.position;
    if (e.length > Duration.zero) _length = e.length;
    if (!playing!.live && (e.ended || e.failure != null)) { if (e.ended && _length > Duration.zero) _at = _length; return close(); }
    if (++_turn % 10 == 0) tell();
  }
}

class MiniPlayer extends StatefulWidget {
  const MiniPlayer(this.pages, {super.key});
  final GlobalKey<NavigatorState> pages;
  @override
  State<MiniPlayer> createState() => _MiniPlayerState();
}

class _MiniPlayerState extends State<MiniPlayer> {
  Offset _by = Offset.zero;

  void _open() {
    final p = Mini.one.playing, n = widget.pages.currentState;
    if (p == null || n == null) return;
    n.push(PageRouteBuilder<void>(pageBuilder: (_, _, _) => OverBar(PlayerScreen(p)), transitionDuration: const Duration(milliseconds: 220), transitionsBuilder: (_, a, _, child) => FadeTransition(opacity: a, child: child)));
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: Listenable.merge([Mini.one, BarRoutes.here]), builder: (context, _) {
    final p = Mini.one.playing, e = deck.engine;
    if (p == null || e == null) return const SizedBox.shrink();
    final size = MediaQuery.sizeOf(context), safe = MediaQuery.viewPaddingOf(context), phone = size.shortestSide < 600, wide = phone ? 228.0 : 320.0, deep = BarRoutes.here.value.$1;
    return Align(alignment: Alignment.bottomRight, child: Padding(
      padding: EdgeInsets.fromLTRB(0, 0, 12 + safe.right, safe.bottom + (phone && size.height > size.width && !deep ? 78 : 14)),
      child: Transform.translate(offset: _by, child: GestureDetector(
        onPanUpdate: (d) => setState(() => _by += d.delta),
        // Thrown away it stops; anything less brings it back to its corner.
        onPanEnd: (d) { final gone = _by.dx.abs() > wide * .45 || _by.dy > 70 || d.velocity.pixelsPerSecond.distance > 900; setState(() => _by = Offset.zero); if (gone) Mini.one.close(); },
        onPanCancel: () => setState(() => _by = Offset.zero),
        child: Semantics(container: true, explicitChildNodes: true, child: Container(
          width: wide, height: wide * 9 / 16, clipBehavior: Clip.antiAlias, decoration: BoxDecoration(color: const Color(0xFF000000), borderRadius: BorderRadius.circular(16), boxShadow: const [BoxShadow(color: Color(0xB3000000), blurRadius: 32, offset: Offset(0, 10))]),
          child: Stack(fit: StackFit.expand, children: [
            e.view(fit: BoxFit.cover),
            Press(label: 'Open ${p.title}', onTap: _open, radius: 16, child: const ColoredBox(color: Color(0x40000000))),
            ListenableBuilder(listenable: e, builder: (_, _) => Stack(fit: StackFit.expand, children: [
              Center(child: e.waiting ? const Waiting(true, size: 40) : Press(label: e.playing ? 'Pause' : 'Play', onTap: () => e.playing ? e.pause() : e.play(), radius: 26, child: Container(width: 52, height: 52, alignment: Alignment.center, decoration: const BoxDecoration(color: Color(0x73000000), shape: BoxShape.circle), child: PlayGlyph(e.playing, size: 30)))),
              if (!p.live && e.length > Duration.zero) Align(alignment: Alignment.bottomCenter, child: Far(e.position.inMilliseconds / e.length.inMilliseconds, height: 3)),
            ])),
            Positioned(right: 2, top: 2, child: Round('cross', 'Stop', Mini.one.close, size: 40, inner: 18, color: const Color(0x00000000))),
          ])))))));
  });
}
