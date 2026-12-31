import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../home_sync.dart' show NoHome;
import '../look.dart';
import '../parts.dart';
import '../screens_out.dart';
import '../start.dart';
import '../thing.dart';
import 'library.dart' show Choice, choose;
import 'music_bar.dart' show BarRoutes, OverBar;
import 'play_on.dart';
import 'player.dart' show PlayerScreen;
import 'player_line.dart';

/// Opens the remote of the screen that plays.
Future<void> openRemote(BuildContext context, {bool instead = false}) {
  final n = Navigator.of(context, rootNavigator: true), page = PageRouteBuilder<void>(
    settings: const RouteSettings(name: BarRoutes.now), pageBuilder: (_, _, _) => const RemoteNow(), transitionDuration: const Duration(milliseconds: 260), reverseTransitionDuration: const Duration(milliseconds: 200),
    transitionsBuilder: (context, a, _, child) => MediaQuery.disableAnimationsOf(context) ? FadeTransition(opacity: a, child: child)
      : SlideTransition(position: Tween(begin: const Offset(0, 1), end: Offset.zero).animate(CurvedAnimation(parent: a, curve: Curves.easeOutCubic, reverseCurve: Curves.easeInCubic)), child: child));
  return instead ? n.pushReplacement(page) : n.push(page);
}

const _clear = Color(0x00000000), _black = Color(0xFF000000);

/// It plays over there, and this device is the remote (board NewScreensNow). Home writes down where somebody is.
class RemoteNow extends StatefulWidget {
  const RemoteNow({super.key});
  @override
  State<RemoteNow> createState() => _RemoteNowState();
}

class _RemoteNowState extends State<RemoteNow> {
  late final Library lib = LibraryOf.read(context);
  late final Screens s = screensOf(lib);
  Timer? _clock, _gather;

  /// Where a finger holds the line, and where it was let go until the screen is there.
  double? _drag, _loud;
  Duration? _aim;
  bool _busy = false;

  @override
  void initState() {
    super.initState();
    s.addListener(_changed);
    _clock = Timer.periodic(const Duration(milliseconds: 500), (_) { if (mounted && (s.now?.plays ?? false)) setState(() {}); });
    scheduleMicrotask(() => s.open.value = true);
  }
  @override
  void dispose() { s.removeListener(_changed); _clock?.cancel(); _gather?.cancel(); scheduleMicrotask(() => s.open.value = false); super.dispose(); }

  void _changed() {
    if (!mounted) return;
    if (s.on.isEmpty && !_busy) { WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted && (ModalRoute.of(context)?.isCurrent ?? false)) Navigator.of(context).pop(); }); return; }
    setState(() {});
  }

  Future<bool> _tell(String what, [Object? to]) async {
    try { await s.tell(what, to); return true; } on NoHome catch (e) { if (mounted) say(context, screenWhy(e, s.now?.name ?? 'The screen')); } catch (_) { if (mounted) say(context, 'LectusPlay Home does not answer.'); }
    return false;
  }

  /// Many presses are one jump.
  void _jump(ScreenNow n, int seconds) {
    final to = (_aim ?? n.at) + Duration(seconds: seconds), end = Duration(milliseconds: n.whole);
    setState(() => _aim = to < Duration.zero ? Duration.zero : n.whole > 0 && to > end ? end : to);
    _gather?.cancel(); _gather = Timer(const Duration(milliseconds: 350), _land);
  }
  Future<void> _land() async {
    final to = _aim;
    if (to == null) return;
    await _tell('to', to.inMilliseconds);
    if (mounted && _aim == to) setState(() => _aim = null);
  }

  Future<void> _here() async {
    final n = s.now, one = n?.one;
    if (n == null || _busy) return;
    final at = n.at, t = s.thing ?? (one == null ? null : _found(one));
    if (t == null) return;
    setState(() => _busy = true);
    try {
      final p = await t.open(lib);
      if (n.on) await _tell('stop');
      s.leave();
      if (mounted) unawaited(Navigator.of(context, rootNavigator: true).pushReplacement(MaterialPageRoute<void>(builder: (_) => PlayerScreen(playingFrom(p, at)))));
    } catch (e) { if (mounted) { setState(() => _busy = false); say(context, whyNot(e)); } }
  }

  /// What another device began: its name is all that is known here.
  Thing _found(ScreenItem one) => Thing(key: one.id.contains(':') ? one.id : '', name: one.title, live: one.sort == 'live', year: int.tryParse(one.line) ?? 0);

  Future<void> _words(ScreenNow n, ScreenItem one) async {
    final i = await choose(context, title: 'Subtitles', on: (n.words ?? -1) + 1, choices: [const Choice('Off'), for (final w in one.words) Choice(w)]);
    if (i != null) await _tell('words', i == 0 ? null : i - 1);
  }

  Future<void> _more(ScreenNow n) async {
    final next = [for (var i = 0; i < n.items.length; i++) if (i != n.item) i].take(12).toList();
    final i = await choose(context, title: n.name, choices: [const Choice('Stop over there', icon: 'stop'), for (final k in next) Choice(n.items[k].title, icon: 'play', note: n.items[k].line)]);
    if (i == null) return;
    if (i > 0) { await _tell('item', next[i - 1]); return; }
    if (await _tell('stop')) s.leave();
  }

  @override
  Widget build(BuildContext context) {
    final n = s.now, size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), tall = size.height > size.width && size.width < 700, i = s.thing?.item, art = (i?.wide ?? '').isNotEmpty ? i!.wide : i?.poster ?? '';
    if (n == null) return const ColoredBox(color: _black);
    final one = n.one, top = Row(children: [
      Round('down', 'Close', () => Navigator.of(context).maybePop(), inner: 24, color: const Color(0x80000000)), const Spacer(),
      if (one != null && one.words.isNotEmpty) ...[Round('subs', 'Subtitles', () => _words(n, one), inner: 22, color: const Color(0x80000000)), const SizedBox(width: 10)],
      if (n.on) Round('more', 'More', () => _more(n), inner: 22, color: const Color(0x80000000)),
    ]);
    final Widget page;
    if (tall) {
      page = Stack(children: [
        Positioned(left: 0, right: 0, top: 0, height: size.height * .55, child: Pic(art, align: const Alignment(0, -.4), other: const SizedBox.expand())),
        Positioned(left: 0, right: 0, top: 0, height: size.height * .55 + 2, child: const Fade(LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter, colors: [Color(0x99000000), _clear, _black], stops: [0, .4, .98]))),
        Padding(padding: EdgeInsets.fromLTRB(20, (pad.top < 12 ? 12 : pad.top) + 4, 20, 16 + pad.bottom), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          top, const Spacer(), ..._pieces(n, false),
        ])),
      ]);
    } else {
      final flat = size.height < 500;
      page = SafeArea(child: Padding(padding: EdgeInsets.fromLTRB(flat ? 24 : 48, flat ? 12 : 32, flat ? 24 : 48, flat ? 12 : 32), child: Column(children: [
        top,
        Expanded(child: Center(child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 980), child: Row(children: [
          if ((i?.poster ?? '').isNotEmpty) ...[ClipRRect(borderRadius: BorderRadius.circular(18), child: SizedBox(width: flat ? 130 : 280, height: flat ? 195 : 420, child: Pic(i!.poster, width: 280))), SizedBox(width: flat ? 28 : 56)],
          Expanded(child: SingleChildScrollView(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: _pieces(n, flat)))),
        ])))),
      ])));
    }
    return Scaffold(backgroundColor: _black, body: Lit(i?.poster ?? '', name: one?.title ?? n.name, strength: tall ? .5 : .85, child: page));
  }

  String _state(ScreenNow n) => n.away ? 'Does not answer just now' : switch (n.state) {
    'loading' => 'Loading', 'failed' => 'It could not be played there', 'other' => 'Another app plays there now',
    'ended' || 'idle' => switch (n.why) { 'time' => 'That was enough for today', 'limit' => 'This is not for you any more', _ => 'It is over' }, _ => '',
  };

  List<Widget> _pieces(ScreenNow n, bool flat) {
    final one = n.one, t = s.thing, whole = n.whole, at = _aim ?? n.at, shown = _drag != null ? Duration(milliseconds: (whole * _drag!).round()) : at, state = _state(n);
    final title = t == null ? one?.title ?? '' : t.name, line = t != null && t.number > 0 ? t.line : t?.item != null ? t!.item!.facts(rated: false) : one?.line ?? '';
    Widget act(String icon, String label, VoidCallback? tap, double z) => Round(icon, label, tap, size: 68, inner: z, color: _clear, named: false);
    final far = SizedBox(width: flat ? 12 : 22), more = n.items.length > 1;
    return [
      Row(children: [Flexible(child: Text(n.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 600, Hue.lilac))), if (state.isNotEmpty) Flexible(child: Semantics(liveRegion: true, child: Text('   $state', maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 500, Hue.soft))))]),
      const SizedBox(height: 4),
      Text(title, maxLines: flat ? 1 : 2, overflow: TextOverflow.ellipsis, style: type(flat ? 26 : 34, 700)),
      if (line.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 4), child: Text(line, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 500, Hue.bright))),
      SizedBox(height: flat ? 8 : 26),
      if (!n.live) ...[
        Line(label: 'Position', part: whole == 0 ? 0 : (shown.inMilliseconds / whole).clamp(0, 1).toDouble(), now: span(shown), says: whole == 0 ? null : (v) => span(Duration(milliseconds: (whole * v).round())),
          onMove: whole == 0 || !n.on ? null : (v) => setState(() => _drag = v), onLand: whole == 0 || !n.on ? null : (v) { setState(() { _drag = null; _aim = Duration(milliseconds: (whole * v).round()); }); _land(); }),
        Row(children: [Text(span(shown), style: type(15, 600)), const Spacer(), if (whole > 0) Text(span(Duration(milliseconds: whole)), style: type(15, 500, Hue.soft))]),
      ],
      SizedBox(height: flat ? 0 : 14),
      if (n.on) FittedBox(fit: BoxFit.scaleDown, child: Row(mainAxisAlignment: MainAxisAlignment.center, children: [
        if (more) ...[act('previous', 'Previous', n.item > 0 ? () => _tell('item', n.item - 1) : null, 26), far],
        if (!n.live) ...[act('back10', 'Back 10 seconds', () => _jump(n, -10), 36), far],
        if (n.state == 'loading') const SizedBox.square(dimension: 84, child: Center(child: Waiting(true, size: 62)))
        else Press(label: n.plays ? 'Pause' : 'Play', onTap: () => _tell(n.plays ? 'pause' : 'go'), radius: 42, child: SizedBox.square(dimension: 84, child: Center(child: PlayGlyph(n.plays, size: 62)))),
        if (!n.live) ...[far, act('forward10', 'Forward 10 seconds', () => _jump(n, 10), 36)],
        if (more) ...[far, act('next', 'Next', n.item + 1 < n.items.length ? () => _tell('item', n.item + 1) : null, 26)],
      ])),
      SizedBox(height: flat ? 0 : 14),
      if (n.volume case final v? when n.on) Row(children: [
        Round(n.muted || v == 0 ? 'off' : 'sound', n.muted ? 'Sound on' : 'Sound off', () => _tell('mute', !n.muted), inner: 24, color: _clear, named: false), const SizedBox(width: 8),
        Expanded(child: Line(label: 'Volume', color: const Color(0xFFFFFFFF), part: _loud ?? (n.muted ? 0 : v), now: '${((_loud ?? v) * 100).round()}%', says: (x) => '${(x * 100).round()}%',
          onMove: (x) => setState(() => _loud = x), onLand: (x) async { setState(() => _loud = x); await _tell('volume', x); if (mounted) setState(() => _loud = null); })),
      ]),
      SizedBox(height: flat ? 6 : 26),
      if (one != null) Press(label: 'Watch on here', onTap: _busy ? null : _here, radius: 27, child: Container(
        height: flat ? 44 : 54, decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(27)),
        child: _busy ? const Center(child: Waiting(true, size: 28)) : Row(mainAxisAlignment: MainAxisAlignment.center, children: [Ic(thisIcon, size: 22), const SizedBox(width: 12), Text('Watch on here', style: type(17, 600))]))),
    ];
  }
}

/// How far from the lower edge a bar stands: above the tabs of a phone and the bar of the music.
double barFoot(BuildContext context) {
  final (deep, away) = BarRoutes.here.value;
  final size = MediaQuery.sizeOf(context), low = MediaQuery.viewPaddingOf(context).bottom, small = OverBar.small(context), bare = deep || away || small && size.width > size.height;
  return (small ? (bare ? 10.0 : 82.0) + (low > 0 ? low : bare ? 0 : 16) : 18.0) + (OverBar.music.value ? small ? 70 : 90 : 0);
}

/// While something plays over there: a small bar over every page, which leads back to its remote.
class ScreenBar extends StatelessWidget {
  const ScreenBar(this.pages, {super.key});
  final GlobalKey<NavigatorState> pages;
  @override
  Widget build(BuildContext context) {
    final s = screensOf(LibraryOf.of(context));
    return ListenableBuilder(listenable: Listenable.merge([s, s.open, BarRoutes.here, Start.came, OverBar.music]), builder: (context, _) {
      final away = BarRoutes.here.value.$2;
      final n = s.now, there = n != null && n.on && !s.open.value && !away && Start.inside, one = n?.one;
      final size = MediaQuery.sizeOf(context), low = MediaQuery.viewPaddingOf(context), small = OverBar.small(context), side = small && size.width > size.height;
      WidgetsBinding.instance.addPostFrameCallback((_) => OverBar.screen.value = there);
      if (n == null) return const SizedBox.shrink();
      final title = s.thing?.name ?? one?.title ?? '';
      return Positioned(left: small ? (side ? 84 + low.left : 14) : null, right: 14 + low.right, bottom: barFoot(context), width: small ? null : 420, child: IgnorePointer(ignoring: !there, child: ExcludeFocus(excluding: !there, child: ExcludeSemantics(excluding: !there, child: AnimatedOpacity(
        duration: const Duration(milliseconds: 180), opacity: there ? 1 : 0, child: Material(type: MaterialType.transparency, child: Container(
          height: 62, padding: const EdgeInsets.fromLTRB(16, 0, 8, 0), decoration: BoxDecoration(color: const Color(0xFF2A2136), borderRadius: BorderRadius.circular(20)), child: Row(children: [
            Expanded(child: Press(label: '${n.name}: $title', radius: 16, onTap: () { final c = pages.currentState?.overlay?.context; if (c != null) openRemote(c); }, child: SizedBox(height: 62, child: Row(children: [
              const Ic('cast', size: 24, color: Hue.lilac), const SizedBox(width: 14),
              Expanded(child: Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.start, children: [
                Text(title, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 600)), Text(n.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(14.5, 500, Hue.soft)),
              ])),
            ])))),
            Round(n.plays ? 'pause' : 'play', n.plays ? 'Pause' : 'Play', () => s.tell(n.plays ? 'pause' : 'go').catchError((_) {}), color: _clear, inner: 24, size: 48, named: false),
          ])))))))); 
    });
  }
}
