import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data.dart' show span;
import '../engine.dart';
import '../look.dart';
import '../parts.dart';
import '../sound.dart';
import '../start.dart';
import 'music_now.dart';
import 'player_line.dart' show Waiting;
import 'music_parts.dart';

/// Which page is on top, so that the bar knows its place: over the five places of a phone, at the foot of other pages, and away under sheets and beside films.
class BarRoutes extends NavigatorObserver {
  static final _all = <Route<dynamic>>[];
  static final here = ValueNotifier<(bool deep, bool away)>((false, false));
  static const now = 'now';
  void _tell() => scheduleMicrotask(() { final t = _all.lastOrNull; here.value = (_all.whereType<PageRoute<dynamic>>().length > 1, t is! PageRoute || t.settings.name == now); });
  @override
  void didPush(Route<dynamic> route, Route<dynamic>? previousRoute) { if (previousRoute == null) _all.clear(); _all.add(route); _tell(); }
  @override
  void didPop(Route<dynamic> route, Route<dynamic>? previousRoute) { _all.remove(route); _tell(); }
  @override
  void didRemove(Route<dynamic> route, Route<dynamic>? previousRoute) { _all.remove(route); _tell(); }
  @override
  void didReplace({Route<dynamic>? newRoute, Route<dynamic>? oldRoute}) { final i = _all.indexWhere((r) => r == oldRoute); if (newRoute != null) { if (i < 0) { _all.add(newRoute); } else { _all[i] = newRoute; } } _tell(); }
}

/// Whether something sounds or rests, and no film has the screen.
final _shown = ValueNotifier(false);

bool _phone(BuildContext context) => !Room.of(context).aside(MediaQuery.sizeOf(context)) || Room.of(context) == Room.phone;

/// Keeps the foot of a page free for the bar.
class OverBar extends StatelessWidget {
  const OverBar(this.child, {super.key});
  final Widget child;
  static double space(BuildContext context) => _phone(context) ? 74 : 84;

  /// The bar of another screen (remote_now.dart) stands above that of the music.
  static final screen = ValueNotifier(false);
  static ValueNotifier<bool> get music => _shown;
  static bool small(BuildContext context) => _phone(context);
  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: Listenable.merge([_shown, screen]), child: child, builder: (context, child) {
    final q = MediaQuery.of(context), on = _shown.value;
    return MediaQuery(data: q.copyWith(padding: q.padding.copyWith(bottom: q.padding.bottom + (on ? space(context) : 0) + (screen.value ? 74 : 0))), child: child!);
  });
}

/// What plays, small, over every page. A press opens the page of it.
class MusicBar extends StatefulWidget {
  const MusicBar(this.pages, {super.key});
  final GlobalKey<NavigatorState> pages;
  @override
  State<MusicBar> createState() => _MusicBarState();
}

class _MusicBarState extends State<MusicBar> {
  late final from = Listenable.merge([sound, deck, Start.came]);
  @override
  void initState() { super.initState(); from.addListener(_look); _shown.value = false; WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) _look(); }); }
  @override
  void dispose() { from.removeListener(_look); super.dispose(); }
  void _look() => _shown.value = sound.song != null && deck.playing == null && Start.inside;

  void _open([String part = '']) {
    final c = widget.pages.currentState?.overlay?.context;
    if (c == null) return;
    if (sound.page case final p?) { p(c); } else { openNow(c, part: part); }
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: Listenable.merge([_shown, BarRoutes.here, sound]), builder: (context, _) {
    final (deep, away) = BarRoutes.here.value;
    final s = sound.song, there = _shown.value && !away && s != null;
    if (s == null) return const SizedBox.shrink();
    final small = _phone(context), low = MediaQuery.viewPaddingOf(context), size = MediaQuery.sizeOf(context), side = small && size.width > size.height;
    final part = sound.length > Duration.zero ? sound.position.inMilliseconds / sound.length.inMilliseconds : 0.0;
    Widget sign(String icon, String name, VoidCallback tap, double z) => Round(icon, name, tap, color: const Color(0x00000000), inner: z, size: 48);
    Widget play(double z) => sound.waiting ? SizedBox.square(dimension: 48, child: Center(child: Waiting(true, size: z))) : sign(sound.playing ? 'pause' : 'play', sound.playing ? 'Pause' : 'Play', sound.toggle, z);
    final words = Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(s.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 600)),
      Text(sound.problem ?? (s.artist.isEmpty ? s.album : s.artist), maxLines: 1, overflow: TextOverflow.ellipsis, style: type(14.5, 500, sound.problem == null ? Hue.soft : Hue.bad)),
    ]);
    Widget open(Widget child) => Press(label: 'Playing now: ${s.name}, ${s.artist}', onTap: _open, radius: 16, child: child);
    final Widget bar;
    if (small) {
      bar = Container(height: 62, padding: const EdgeInsets.fromLTRB(9, 0, 8, 0), decoration: BoxDecoration(color: const Color(0xFF2A2136), borderRadius: BorderRadius.circular(20)), child: Row(children: [
        Expanded(child: open(SizedBox(height: 62, child: Row(children: [Cover(s.cover, 44, name: s.album, radius: 9), const SizedBox(width: 12), Expanded(child: words)])))),
        play(24), if (sound.long) sign('forward30', '30 seconds on', () => sound.skip(30), 24) else sign('next', 'Next', sound.next, 22),
      ]));
    } else {
      bar = SizedBox(height: 84, child: ColoredBox(color: const Color(0xF5140F1C), child: Stack(children: [
        Positioned(left: 0, right: 0, top: 0, child: Far(part, height: 2)),
        Positioned.fill(child: Padding(padding: const EdgeInsets.fromLTRB(28, 0, 36, 0), child: Row(children: [
          Expanded(child: Align(alignment: Alignment.centerLeft, child: open(ConstrainedBox(constraints: const BoxConstraints(maxWidth: 420), child: Row(mainAxisSize: MainAxisSize.min, children: [Cover(s.cover, 54, name: s.album, radius: 9), const SizedBox(width: 18), Flexible(child: SizedBox(height: 60, child: words))]))))),
          if (sound.long) sign('back15', '15 seconds back', () => sound.skip(-15), 24) else sign('previous', 'Previous', sound.previous, 22), const SizedBox(width: 10), play(28), const SizedBox(width: 10),
          if (sound.long) sign('forward30', '30 seconds on', () => sound.skip(30), 24) else sign('next', 'Next', sound.next, 22),
          Expanded(child: Row(mainAxisAlignment: MainAxisAlignment.end, children: [
            Flexible(child: Text('${span(sound.position)} / ${span(sound.length)}', maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 500, Hue.soft))), const SizedBox(width: 14),
            if (s.words) sign('words', 'Words', () => _open('words'), 22),
            if (!sound.long) sign('queue', 'Queue', () => _open('queue'), 22),
          ])),
        ]))),
      ])));
    }
    final foot = small ? (deep || side ? 10.0 : 82.0) + (low.bottom > 0 ? low.bottom : deep || side ? 0 : 16) : 0.0;
    return Positioned(left: small ? (side ? 84 + low.left : 14) : 76 + low.left, right: small ? 14 + low.right : 0, bottom: foot, child: IgnorePointer(ignoring: !there, child: ExcludeFocus(excluding: !there, child: ExcludeSemantics(excluding: !there, child: AnimatedOpacity(
      duration: const Duration(milliseconds: 180), opacity: there ? 1 : 0, child: Center(heightFactor: 1, child: ConstrainedBox(constraints: BoxConstraints(maxWidth: small && !side ? 460 : double.infinity), child: Semantics(container: true, label: 'Playing now', child: bar))))))));
  });
}
