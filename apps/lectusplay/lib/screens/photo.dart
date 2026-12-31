import 'dart:async';
import 'dart:math';

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../light.dart' show picture;
import '../look.dart';
import '../parts.dart';
import '../shelf.dart';
import 'depth_head.dart' show Frame;
import 'library.dart' show Choice, choose;
import 'music_parts.dart' show tried;
import 'photos.dart';
import 'services.dart' show Line, panel;
import 'whole.dart';

String _when(Photo p) => p.timed ? '${'${p.taken!.hour}'.padLeft(2, '0')}:${'${p.taken!.minute}'.padLeft(2, '0')}' : '';

/// What can be done with one photo.
Future<void> photoMenu(BuildContext context, PhotoFeed feed, int i, {bool here = false}) async {
  final p = feed.all[i], now = LibraryOf.read(context).now;
  final what = [
    (Choice(p.loved ? 'Not a favourite any more' : 'Favourite', icon: p.loved ? 'heart_full' : 'heart'), () => tried(context, () => feed.love(i))),
    (const Choice('Save on this device', icon: 'download'), () => saveIt(context, feed.home, p.id)),
    if (!here) (const Choice('Slide show from here', icon: 'play'), () => whole(context, PhotoScreen(feed, i, play: true))),
    if (feed.album.isEmpty && p.albumId.isNotEmpty) (Choice(p.album, icon: 'folder'), () => Go.to(context, AlbumPhotos(PhotoAlbum(id: p.albumId, name: p.album)))),
    (const Choice('About it', icon: 'info'), () => aboutPhoto(context, feed.home, p)),
  ];
  final n = await choose(context, title: dayOf(p.taken, now), text: [p.album, _when(p)].where((s) => s.isNotEmpty).join(', '), choices: [for (final w in what) w.$1]);
  if (n != null && context.mounted) await what[n].$2();
}

Future<void> aboutPhoto(BuildContext context, AtHome home, Photo p) async {
  var m = const <String, dynamic>{};
  if (!await tried(context, () async => m = await home.about(p.id)) || !context.mounted) return;
  num? n(String k) => m[k] is num ? m[k] as num : null;
  final time = n('ExposureTime'), light = [
    if (time != null) time < 1 ? '1/${(1 / time).round()} s' : '$time s', if (n('Aperture') case final a?) 'f/${_short(a)}', if (n('IsoSpeedRating') case final i?) 'ISO $i', if (n('FocalLength') case final f?) '${_short(f)} mm'].join(', ');
  final now = LibraryOf.read(context).now;
  await panel<void>(context, 'About it', (c) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    Line('calendar', [dayOf(p.taken, now), _when(p)].where((s) => s.isNotEmpty).join(', ')),
    if (p.album.isNotEmpty) Line('folder', p.album),
    Line('image', p.name, value: p.wide > 0 ? '${p.wide} x ${p.high}' : ''),
    if (p.camera.isNotEmpty) Line('trailer', p.camera, value: light),
    if ((n('Latitude'), n('Longitude')) case (final a?, final b?)) Line('globe', '${a.toStringAsFixed(3)}, ${b.toStringAsFixed(3)}'),
  ]));
}
String _short(num n) => n.toStringAsFixed(1).replaceFirst(RegExp(r'\.0$'), '');

/// One photo as large as the window, the others beside it: a swipe, the arrow keys, two fingers to come nearer. With [play] they change by themselves.
class PhotoScreen extends StatefulWidget {
  const PhotoScreen(this.feed, this.at, {super.key, this.play = false});
  final PhotoFeed feed;
  final int at;
  final bool play;
  static const every = Duration(seconds: 5);
  @override
  State<PhotoScreen> createState() => _PhotoScreenState();
}

class _PhotoScreenState extends State<PhotoScreen> {
  late int at = widget.at;
  late final pages = PageController(initialPage: widget.at);
  late bool plays = widget.play, signs = !widget.play;
  Timer? _next, _rest;
  int fingers = 0;
  bool near = false;
  PhotoFeed get feed => widget.feed;
  Photo? get photo => at < feed.all.length ? feed.all[at] : null;

  @override
  void initState() { super.initState(); feed.addListener(_came); if (plays) _run(); }
  @override
  void didChangeDependencies() { super.didChangeDependencies(); _ready(); }
  @override
  void dispose() { feed.removeListener(_came); _next?.cancel(); _rest?.cancel(); if (plays) stayLit(false); pages.dispose(); super.dispose(); }
  void _came() { if (mounted) setState(() {}); }

  /// Those beside it are fetched before somebody goes there.
  void _ready() {
    if (at > feed.all.length - 20) feed.more();
    for (final i in [at + 1, at - 1]) { if (i >= 0 && i < feed.all.length && feed.all[i].large.isNotEmpty) unawaited(precacheImage(picture(feed.all[i].large), context, onError: (_, _) {})); }
  }
  void _at(int i) { setState(() { at = i; near = false; }); _ready(); }

  void _go(int by) {
    final to = at + by;
    if (to < 0 || to >= feed.all.length) return;
    if (plays) { _at(to); _run(); return; }
    MediaQuery.disableAnimationsOf(context) ? pages.jumpToPage(to) : pages.animateToPage(to, duration: const Duration(milliseconds: 280), curve: Curves.easeOutCubic);
  }

  void _run() {
    stayLit(true);
    _next?.cancel();
    _next = Timer(PhotoScreen.every, () {
      if (!mounted || !plays) return;
      // Videos wait for somebody who presses play.
      var to = at;
      do { to = (to + 1) % feed.all.length; } while (feed.all[to].video && to != at);
      _at(to); _run();
    });
  }
  void _play(bool on) {
    _next?.cancel(); _rest?.cancel();
    setState(() { plays = on; signs = !on; });
    if (on) { _run(); } else { stayLit(false); WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted && pages.hasClients) pages.jumpToPage(at); }); }
  }

  void _press() { if (plays) return _play(false); _rest?.cancel(); setState(() => signs = !signs); }
  void _moved() { if (plays) return; if (!signs) setState(() => signs = true); _rest?.cancel(); _rest = Timer(const Duration(seconds: 4), () { if (mounted) setState(() => signs = false); }); }

  Future<void> _video() async { final p = photo; if (p != null) await playShot(context, feed.home, p, dayOf(p.taken, LibraryOf.read(context).now)); }

  KeyEventResult _key(FocusNode n, KeyEvent k) {
    if (k is KeyUpEvent) return KeyEventResult.ignored;
    switch (k.logicalKey) {
      case LogicalKeyboardKey.arrowRight || LogicalKeyboardKey.pageDown: _go(1);
      case LogicalKeyboardKey.arrowLeft || LogicalKeyboardKey.pageUp: _go(-1);
      // On one of the signs it presses that.
      case LogicalKeyboardKey.space || LogicalKeyboardKey.enter when n.hasPrimaryFocus: photo?.video ?? false ? _video() : _play(!plays);
      case LogicalKeyboardKey.arrowUp || LogicalKeyboardKey.arrowDown when !signs: _press();
      default: return KeyEventResult.ignored;
    }
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) {
    final p = Frame(context), x = photo, now = LibraryOf.of(context).now;
    if (x == null) return const Scaffold(backgroundColor: Color(0xFF000000));
    final heart = Round(x.loved ? 'heart_full' : 'heart', x.loved ? 'Not a favourite any more' : 'Favourite', () => tried(context, () => feed.love(at))), more = Round('more', 'More', () => photoMenu(context, feed, at, here: true));
    final show = Round('play', 'Slide show', () => _play(true)), save = Round('download', 'Save on this device', () => saveIt(context, feed.home, x.id)), back = Round('left', 'Back', () => Go.back(context));
    final words = Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(dayOf(x.taken, now), maxLines: 1, overflow: TextOverflow.ellipsis, style: type(18, 700)), Text([x.album, _when(x)].where((s) => s.isNotEmpty).join(', '), maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 500, Hue.soft))]);
    Widget bar(bool top, List<Widget> l) => Align(alignment: top ? Alignment.topCenter : Alignment.bottomCenter, child: Container(
      decoration: BoxDecoration(gradient: LinearGradient(begin: top ? Alignment.topCenter : Alignment.bottomCenter, end: top ? Alignment.bottomCenter : Alignment.topCenter, colors: const [Color(0xB3000000), Color(0x00000000)])),
      padding: EdgeInsets.fromLTRB(20 + p.pad.left, top ? max(p.pad.top, 16) + 4 : 40, 20 + p.pad.right, top ? 40 : max(p.pad.bottom, 16) + 8), child: Row(spacing: 10, children: l)));
    return Scaffold(backgroundColor: const Color(0xFF000000), body: Focus(autofocus: true, onKeyEvent: _key, child: MouseRegion(
      onHover: (_) => _moved(), cursor: signs ? MouseCursor.defer : SystemMouseCursors.none,
      child: Stack(fit: StackFit.expand, children: [
        if (plays) GestureDetector(behavior: HitTestBehavior.opaque, onTap: _press, child: AnimatedSwitcher(duration: Duration(milliseconds: MediaQuery.disableAnimationsOf(context) ? 0 : 900), child: SizedBox.expand(key: ValueKey(x.id), child: _Large(x))))
        else Listener(
          onPointerDown: (e) { if (e.kind == PointerDeviceKind.touch) setState(() => fingers++); }, onPointerUp: (e) { if (e.kind == PointerDeviceKind.touch) setState(() => fingers = max(0, fingers - 1)); }, onPointerCancel: (e) { if (e.kind == PointerDeviceKind.touch) setState(() => fingers = max(0, fingers - 1)); },
          child: GestureDetector(
            onVerticalDragEnd: near || fingers > 1 ? null : (d) { if ((d.primaryVelocity ?? 0) > 500) Go.back(context); },
            child: PageView.builder(controller: pages, itemCount: feed.all.length, onPageChanged: _at, physics: near || fingers > 1 ? const NeverScrollableScrollPhysics() : const PageScrollPhysics(),
              itemBuilder: (_, i) => Zoom(key: ValueKey(feed.all[i].id), press: _press, near: (v) { if (i == at && v != near) setState(() => near = v); },
                child: Semantics(image: true, label: dayOf(feed.all[i].taken, now), child: Stack(fit: StackFit.expand, children: [_Large(feed.all[i]), if (feed.all[i].video) Center(child: Round('play', 'Play the video', _video, size: 76, inner: 34, color: Hue.shade))])))))),
        IgnorePointer(ignoring: !signs, child: ExcludeFocus(excluding: !signs, child: AnimatedOpacity(opacity: signs ? 1 : 0, duration: const Duration(milliseconds: 180), child: Stack(fit: StackFit.expand, children: [
          bar(true, p.tall ? [back, const Spacer(), heart, more] : [back, const SizedBox(width: 4), Expanded(child: words), show, save, heart, more]),
          if (p.tall) bar(false, [Expanded(child: words), show, save]),
          if (!Room.touch) for (final (left, can) in [(true, at > 0), (false, at < feed.all.length - 1)]) if (can) Align(alignment: left ? Alignment.centerLeft : Alignment.centerRight, child: Padding(padding: const EdgeInsets.all(20), child: Round(left ? 'left' : 'right', left ? 'The one before' : 'The next one', () => _go(left ? -1 : 1), color: Hue.shade))),
        ])))),
      ]))));
  }
}

/// The small picture at once, the large one over it when it is there.
class _Large extends StatelessWidget {
  const _Large(this.photo);
  final Photo photo;
  @override
  Widget build(BuildContext context) => Stack(fit: StackFit.expand, children: [
    if (photo.tag.isEmpty) const Center(child: Ic('image', size: 40, color: Hue.dim))
    else Image(image: picture(photo.picture(400)), fit: BoxFit.contain, excludeFromSemantics: true, gaplessPlayback: true, errorBuilder: (_, _, _) => const SizedBox.shrink()),
    if (photo.large.isNotEmpty) Image(image: picture(photo.large), fit: BoxFit.contain, excludeFromSemantics: true, gaplessPlayback: true, filterQuality: FilterQuality.medium,
      errorBuilder: (_, _, _) => const Center(child: Ic('image', size: 40, color: Hue.dim)), frameBuilder: (_, child, frame, now) => now ? child : AnimatedOpacity(opacity: frame == null ? 0 : 1, duration: const Duration(milliseconds: 160), child: child)),
  ]);
}

/// Two fingers, two presses or the wheel come nearer; one press is for the page.
class Zoom extends StatefulWidget {
  const Zoom({super.key, required this.press, required this.near, required this.child, this.wheel = true});
  final VoidCallback? press;

  /// The wheel comes nearer; else only with Ctrl, as the wheel turns pages there.
  final bool wheel;
  final ValueChanged<bool> near;
  final Widget child;
  @override
  State<Zoom> createState() => _ZoomState();
}

class _ZoomState extends State<Zoom> with SingleTickerProviderStateMixin {
  final view = TransformationController();
  late final AnimationController move = AnimationController(vsync: this, duration: const Duration(milliseconds: 220))..addListener(() { if (_way case final w?) view.value = w.evaluate(CurvedAnimation(parent: move, curve: Curves.easeOutCubic)); });
  Matrix4Tween? _way;
  Offset _where = Offset.zero;
  bool near = false;
  @override
  void initState() { super.initState(); view.addListener(() { final n = view.value.getMaxScaleOnAxis() > 1.02; if (n != near) { setState(() => near = n); widget.near(n); } }); }
  @override
  void dispose() { move.dispose(); view.dispose(); super.dispose(); }

  void _twice() {
    const s = 2.5;
    final to = near ? Matrix4.identity() : (Matrix4.identity()..translateByDouble(-_where.dx * (s - 1), -_where.dy * (s - 1), 0, 1)..scaleByDouble(s, s, 1, 1));
    _way = Matrix4Tween(begin: view.value, end: to);
    move.forward(from: 0);
  }

  @override
  Widget build(BuildContext context) => GestureDetector(
    onTap: widget.press, onDoubleTapDown: (d) => _where = d.localPosition, onDoubleTap: _twice,
    child: InteractiveViewer(transformationController: view, minScale: 1, maxScale: 8, panEnabled: near, scaleEnabled: true, scaleFactor: widget.wheel ? 200 : 1e9, child: widget.child));
}
