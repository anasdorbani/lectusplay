import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data.dart' show span;
import '../go.dart';
import '../look.dart';
import '../music.dart';
import '../parts.dart';
import '../sound.dart';
import 'library.dart' show Choice, choose;
import 'music_bar.dart' show BarRoutes;
import 'music_parts.dart';
import 'music_words.dart';
import 'player_line.dart';

/// Opens the page of what plays; [part] is 'words' or 'queue', to begin with them.
void openNow(BuildContext context, {String part = ''}) => raise(context, NowScreen(part: part));

/// The page of what sounds comes up from the bottom, in place of the small bar.
Future<void> raise(BuildContext context, Widget page) => Navigator.of(context, rootNavigator: true).push(PageRouteBuilder<void>(
  settings: const RouteSettings(name: BarRoutes.now), pageBuilder: (_, _, _) => page, transitionDuration: const Duration(milliseconds: 260), reverseTransitionDuration: const Duration(milliseconds: 200),
  transitionsBuilder: (context, a, _, child) => MediaQuery.disableAnimationsOf(context) ? FadeTransition(opacity: a, child: child)
    : SlideTransition(position: Tween(begin: const Offset(0, 1), end: Offset.zero).animate(CurvedAnimation(parent: a, curve: Curves.easeOutCubic, reverseCurve: Curves.easeInCubic)), child: child)));

/// Asks how long it goes on.
Future<void> askSleep(BuildContext context) async {
  const minutes = [15, 30, 45, 60];
  final n = await choose(context, title: 'Stop by itself', choices: [for (final m in minutes) Choice('In $m minutes', icon: 'moon'), const Choice('At the end of this song', icon: 'music'), if (sound.sleeps) const Choice('Do not stop', icon: 'off')]);
  if (n == null) return;
  if (n < minutes.length) { sound.sleep(Duration(minutes: minutes[n])); } else if (n == minutes.length) { sound.sleepAt(sound.length); } else { sound.sleep(null); }
}

/// Nothing but the music: its cover, its light over the whole page, its words and what comes next.
class NowScreen extends StatefulWidget {
  const NowScreen({super.key, this.part = ''});
  final String part;
  @override
  State<NowScreen> createState() => _NowScreenState();
}

class _NowScreenState extends State<NowScreen> {
  late String part = widget.part;
  double? drag;
  final hearts = <String, bool>{};

  /// The words, by song.
  final said = <String, List<SungLine>>{};
  final asked = <String>{};

  @override
  void initState() { super.initState(); sound.addListener(_look); _look(); }
  @override
  void dispose() { sound.removeListener(_look); super.dispose(); }

  void _look() {
    final s = sound.song;
    if (s == null) { WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted && (ModalRoute.of(context)?.isCurrent ?? false)) Navigator.of(context).pop(); }); return; }
    if (s.words && asked.add(s.id)) unawaited(music.words(s).then((l) { if (mounted) setState(() => said[s.id] = l); }, onError: (_) => asked.remove(s.id)));
  }

  void _show(String p) => setState(() => part = part == p ? '' : p);

  Future<void> _love(Song s) async {
    final v = !(hearts[s.id] ?? s.loved);
    setState(() => hearts[s.id] = v);
    if (!await tried(context, () => music.love(s.id, v)) && mounted) setState(() => hearts[s.id] = !v);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: sound, builder: (context, _) {
    final s = sound.song;
    if (s == null) return const ColoredBox(color: Color(0xFF000000));
    final size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), tall = size.height > size.width;
    return Scaffold(backgroundColor: const Color(0xFF000000), body: Lit(s.cover, name: s.album.isEmpty ? s.name : s.album, strength: .9, child: tall ? _tall(context, s, size, pad) : _wide(context, s, size, pad)));
  });

  // ---- its pieces

  Widget _plain(String icon, String name, VoidCallback? tap, double z, {bool on = false, Color? ink}) => Round(icon, name, tap, color: const Color(0x00000000), ink: ink ?? (on ? Hue.lilac : const Color(0xFFFFFFFF)), inner: z, size: (z * 1.7).clamp(48, 80));

  Widget _line(double text) {
    final l = sound.length, at = drag != null ? l * drag! : sound.position;
    return Column(children: [
      Line(label: 'Place in the song', part: drag ?? (l > Duration.zero ? sound.position.inMilliseconds / l.inMilliseconds : 0), now: span(at), says: (v) => span(l * v), color: const Color(0xFFFFFFFF), dragged: drag != null,
        onMove: (v) => setState(() => drag = v), onLand: (v) { sound.seek(l * v); setState(() => drag = null); }),
      Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, children: [Text(span(at), style: type(text, 600)), Text(span(l), style: type(text, 500, Hue.soft))]),
    ]);
  }

  Widget _buttons(double z, double gap) => FittedBox(fit: BoxFit.scaleDown, child: Row(mainAxisSize: MainAxisSize.min, spacing: gap, children: [
    _plain('shuffle', sound.mixed ? 'In order' : 'Mixed', () => sound.mix(!sound.mixed), z * .6, on: sound.mixed), _plain('previous', 'Previous', sound.previous, z * .8),
    if (sound.waiting) SizedBox.square(dimension: (z * 1.7).clamp(48, 80), child: Center(child: Waiting(true, size: z))) else _plain(sound.playing ? 'pause' : 'play', sound.playing ? 'Pause' : 'Play', sound.toggle, z),
    _plain('next', 'Next', sound.hasNext ? sound.next : null, z * .8),
    _plain(sound.again == Again.one ? 'again_one' : 'again', switch (sound.again) { Again.off => 'Again and again', Again.all => 'Only this song again', Again.one => 'Not again' }, () => sound.repeat(Again.values[(sound.again.index + 1) % 3]), z * .6, on: sound.again != Again.off),
  ]));

  Widget _names(Song s, double z) => Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
    Semantics(header: true, child: Text(s.name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(z, 700, const Color(0xFFFFFFFF), (z * 1.22).roundToDouble(), -z * .015))),
    Text(sound.problem ?? s.artist, maxLines: 1, overflow: TextOverflow.ellipsis, style: type((z * .77).roundToDouble(), 500, sound.problem == null ? const Color(0xFFDAD5E4) : Hue.bad)),
  ]);

  Widget _heart(Song s, {double size = 48}) { final on = hearts[s.id] ?? s.loved; return Round(on ? 'heart_full' : 'heart', on ? 'Not a favourite any more' : 'Favourite', () => _love(s), size: size); }

  /// Words, the time to stop, and the queue.
  List<Widget> _signs(Song s) => [
    if (s.words) _plain('words', 'Words', () => _show('words'), 24, on: part == 'words'),
    _plain('moon', sound.sleeps ? 'It stops by itself' : 'Stop by itself', () => askSleep(context), 24, on: sound.sleeps),
    _plain('queue', 'Queue', () => _show('queue'), 24, on: part == 'queue'),
  ];

  Widget _part(Song s, double text) => switch (part) {
    'queue' => const QueueList(),
    _ => SungWords(said[s.id] ?? const [], key: ValueKey(s.id), size: text, length: s.length, wait: s.words && !said.containsKey(s.id)),
  };

  Round _down() => Round('down', 'Smaller', () => Go.back(context));
  Round _more(Song s) => Round('more', 'More', () => songMenu(context, s, queued: true));

  Widget _tall(BuildContext context, Song s, Size size, EdgeInsets pad) {
    final side = size.width < 600 ? 20.0 : 60.0, open = part == 'queue' || part == 'words', w = size.width - side * 2;
    final foot = [_line(15), const SizedBox(height: 10), _buttons(size.width < 600 ? 38 : 46, size.width < 600 ? 8 : 20)];
    return GestureDetector(
      onVerticalDragEnd: open ? null : (d) { if ((d.primaryVelocity ?? 0) > 500) Go.back(context); },
      child: Padding(padding: EdgeInsets.fromLTRB(side, pad.top + 8, side, pad.bottom + 14), child: open
        ? Column(children: [
            Row(children: [Cover(s.cover, 52, name: s.album, radius: 9), const SizedBox(width: 14), Expanded(child: _names(s, 17)), Round('down', 'The cover', () => setState(() => part = ''))]),
            const SizedBox(height: 14), Expanded(child: _part(s, size.width < 600 ? 28 : 34)), const SizedBox(height: 12), ...foot, Row(mainAxisAlignment: MainAxisAlignment.spaceEvenly, children: _signs(s))])
        : Column(children: [
            Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, children: [_down(), _more(s)]),
            Expanded(child: LayoutBuilder(builder: (_, b) { final z = (b.maxHeight - 32).clamp(80.0, w - 20).toDouble(); return Center(child: DecoratedBox(decoration: const BoxDecoration(boxShadow: [BoxShadow(color: Color(0x66000000), blurRadius: 60, offset: Offset(0, 24))]), child: Cover(s.cover, z, name: s.album, radius: 18))); })),
            Row(children: [Expanded(child: _names(s, 22)), const SizedBox(width: 12), _heart(s)]), const SizedBox(height: 14),
            ...foot, const SizedBox(height: 6), Row(mainAxisAlignment: MainAxisAlignment.spaceEvenly, children: _signs(s))])));
  }

  Widget _wide(BuildContext context, Song s, Size size, EdgeInsets pad) {
    final flat = size.height < 560, edge = flat ? 20.0 : 40.0, z = flat ? (size.height - pad.vertical - 90).clamp(100, 300).toDouble() : (size.height * .46).clamp(220, 620).toDouble();
    final left = Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.start, children: [
      DecoratedBox(decoration: const BoxDecoration(boxShadow: [BoxShadow(color: Color(0x66000000), blurRadius: 80, offset: Offset(0, 30))]), child: Cover(s.cover, z, name: s.album, radius: 20)),
      if (!flat) ...[const SizedBox(height: 26), Row(children: [Expanded(child: _names(s, 27)), const SizedBox(width: 12), _heart(s)]), const SizedBox(height: 16), _line(16), const SizedBox(height: 12), Center(child: _buttons(44, 14))],
    ]);
    // A phone on its side: the buttons are more important than the words, which come when asked for.
    final small = Column(mainAxisAlignment: MainAxisAlignment.center, children: [Row(children: [Expanded(child: _names(s, 22)), _heart(s)]), const SizedBox(height: 8), _line(15), _buttons(36, 8)]);
    if (!flat && part.isEmpty && !s.words) part = 'queue';
    return Padding(padding: EdgeInsets.fromLTRB(edge + pad.left, pad.top + (flat ? 10 : 36), edge + pad.right, pad.bottom + (flat ? 8 : 30)), child: Column(children: [
      Row(children: [_down(), const Spacer(), ..._signs(s), const SizedBox(width: 8), _more(s)]),
      Expanded(child: Row(children: [
        SizedBox(width: flat ? 20 : size.width * .06), SizedBox(width: z, child: SingleChildScrollView(clipBehavior: Clip.none, child: left)), SizedBox(width: flat ? 32 : size.width * .07),
        Expanded(child: flat && part.isEmpty ? SingleChildScrollView(child: small) : _part(s, flat ? 24 : (size.height * .042).clamp(28, 52).toDouble())),
      ])),
    ]));
  }
}
