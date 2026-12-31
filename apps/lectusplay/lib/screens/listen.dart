import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../aloud.dart';
import '../casts.dart';
import '../data.dart';
import '../go.dart';
import '../light.dart' show Lit;
import '../look.dart';
import '../parts.dart';
import '../shelf.dart';
import '../sound.dart';
import 'books.dart' show BookCover;
import 'library.dart' show Choice, choose;
import 'music_now.dart' show raise;
import 'music_parts.dart' show Cover, tried;
import 'player_line.dart';
import 'whole.dart' show saveIt;

/// Opens the page of what is read aloud.
Future<void> openListen(BuildContext context) => raise(context, const ListenScreen());

/// Plays an audiobook or an episode where this person was, and opens its page. When it plays already, it only opens the page.
Future<void> hear(BuildContext context, AtHome home, Tale t, {Duration? from}) {
  final lib = LibraryOf.read(context), same = aloud.tale?.id == t.id && (aloud.fetching || aloud.on);
  if (!same || from != null) { unawaited(aloud.play(home, t, from: from, pace: double.tryParse(lib.choice('pace', '1')) ?? 1, page: openListen)); } else if (!aloud.playing && !aloud.waiting) { aloud.toggle(); }
  return openListen(context);
}

String paceOf(double v) => '${v.toStringAsFixed(2).replaceFirst(RegExp(r'\.?0+$'), '')} ×';

Future<void> askPace(BuildContext context) async {
  const all = [.7, .8, .9, 1.0, 1.1, 1.2, 1.3, 1.5, 1.7, 2.0, 2.5, 3.0];
  final n = await choose(context, title: 'Speed', on: all.indexOf(aloud.pace), choices: [for (final v in all) Choice(paceOf(v), note: v == 1 ? 'As it was recorded' : '')]);
  if (n == null || !context.mounted) return;
  LibraryOf.read(context).choose('pace', '${all[n]}'); aloud.speed(all[n]);
}

/// Asks when it becomes silent.
Future<void> askRest(BuildContext context) async {
  const minutes = [15, 30, 45, 60];
  final n = await choose(context, title: 'Stop by itself', choices: [Choice(aloud.chapters.length > 1 ? 'At the end of this chapter' : 'At the end', icon: 'list'), for (final m in minutes) Choice('In $m minutes', icon: 'moon'), if (aloud.sleeps) const Choice('Do not stop', icon: 'off')]);
  if (n == null) return;
  if (n == 0) { aloud.sleepAtEnd(); } else if (n <= minutes.length) { aloud.sleep(Duration(minutes: minutes[n - 1])); } else { aloud.sleep(null); }
}

/// The chapters of what is read aloud; the one that plays is lilac.
class ChapterList extends StatefulWidget {
  const ChapterList({super.key, this.onPick});
  final VoidCallback? onPick;
  @override
  State<ChapterList> createState() => _ChapterListState();
}

class _ChapterListState extends State<ChapterList> {
  ScrollController? _at;
  @override
  void dispose() { _at?.dispose(); super.dispose(); }
  @override
  Widget build(BuildContext context) {
    final l = aloud.chapters, here = aloud.chapter, high = MediaQuery.textScalerOf(context).scale(56).clamp(56, 96).toDouble();
    return ListView.builder(
      controller: _at ??= ScrollController(initialScrollOffset: high * (here - 1).clamp(0, l.length)), padding: EdgeInsets.zero, itemExtent: high, itemCount: l.length,
      itemBuilder: (_, i) => Press(label: '${l[i].$1}, ${spell(((aloud.end(i) - l[i].$2).inSeconds / 60).round())}', chosen: i == here, radius: 12, onTap: () { aloud.seek(l[i].$2); widget.onPick?.call(); }, child: Padding(padding: const EdgeInsets.symmetric(horizontal: 8), child: Row(children: [
        SizedBox(width: 24, child: i < here ? const Ic('check', size: 19, color: Hue.dim) : i == here ? const Ic('sound', size: 20, color: Hue.lilac) : null), const SizedBox(width: 14),
        Expanded(child: Text(l[i].$1, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600, i == here ? Hue.lilac : i < here ? Hue.soft : const Color(0xFFFFFFFF)))), const SizedBox(width: 12),
        Text(timeOf(aloud.end(i) - l[i].$2), style: type(15, 500, Hue.soft))]))));
  }
}

/// Nothing but what is read aloud: its cover, the line of the chapter, speed, and a time to stop.
class ListenScreen extends StatefulWidget {
  const ListenScreen({super.key});
  @override
  State<ListenScreen> createState() => _ListenScreenState();
}

class _ListenScreenState extends State<ListenScreen> {
  double? drag;

  /// On a phone the chapters, or what it is about, stand in place of the cover.
  bool list = false;

  Future<void> _more() async {
    final t = aloud.tale!, h = aloud.home!, what = <(Choice, Future<void> Function())>[
      (const Choice('Begin again', icon: 'restart'), () async => aloud.seek(Duration.zero)),
      if (t.episode case final e?) (const Choice('Keep at home', icon: 'heart'), () async { if (await tried(context, () => h.keepEpisode(e.id, true)) && mounted) say(context, 'Home keeps ${e.name}.'); }),
      if (t.episode == null || aloud.on) (const Choice('Save on this device', icon: 'download'), () => saveIt(context, h, t.id)),
      (const Choice('Stop', icon: 'off'), () async { aloud.leave(); await sound.stop(); if (mounted) Go.back(context); }),
    ];
    final n = await choose(context, title: t.name, text: t.by, choices: [for (final w in what) w.$1]);
    if (n != null && mounted) await what[n].$2();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: Listenable.merge([aloud, sound]), builder: (context, _) {
    final t = aloud.tale;
    if (t == null) return const ColoredBox(color: Color(0xFF000000));
    final size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), tall = size.height > size.width;
    return Scaffold(backgroundColor: const Color(0xFF000000), body: Lit(t.cover, name: t.name, strength: .7, child: tall ? _tall(t, size, pad) : _wide(t, size, pad)));
  });

  // ---- its pieces

  Widget _cover(Tale t, double high) => t.book == null ? Cover(t.cover, high, name: t.name, radius: 16, icon: 'mic') : BookCover(t.book!, high / 1.5, badge: false);

  /// The chapter in large words, and what it is a chapter of.
  Widget _names(Tale t, double z, {bool middle = true}) {
    final n = aloud.chapter, many = aloud.chapters.length > 1, wrong = aloud.wrong;
    return Column(crossAxisAlignment: middle ? CrossAxisAlignment.center : CrossAxisAlignment.start, children: [
      Semantics(header: true, child: Text(many ? aloud.chapters[n].$1 : t.name, maxLines: 2, overflow: TextOverflow.ellipsis, textAlign: middle ? TextAlign.center : null, style: type(z, 700, const Color(0xFFFFFFFF), (z * 1.24).roundToDouble(), -z * .015))),
      const SizedBox(height: 4),
      Text(wrong ?? (many ? '${t.name}, chapter ${n + 1} of ${aloud.chapters.length}' : t.by), maxLines: 2, overflow: TextOverflow.ellipsis, textAlign: middle ? TextAlign.center : null, style: type((z * .62).clamp(15, 18).toDouble(), 500, wrong == null ? Hue.soft : Hue.bad)),
    ]);
  }

  Widget _line(double text) {
    if (aloud.fetching) {
      final p = aloud.part;
      return Column(children: [Padding(padding: const EdgeInsets.symmetric(vertical: 10), child: Far(p ?? 0, height: 4)), Text(p == null ? 'Home is fetching it' : 'Home is fetching it, ${(p * 100).floor()} %', style: type(text, 500, Hue.soft))]);
    }
    final n = aloud.chapter, from = n < 0 ? Duration.zero : aloud.chapters[n].$2, l = aloud.end(n) - from, at = drag != null ? l * drag! : aloud.at - from, left = l - at;
    return Column(children: [
      Line(label: n < 0 ? 'Place' : 'Place in the chapter', part: drag ?? (l > Duration.zero ? at.inMilliseconds / l.inMilliseconds : 0), now: timeOf(at), says: (v) => timeOf(l * v), dragged: drag != null,
        onMove: l > Duration.zero ? (v) => setState(() => drag = v) : null, onLand: l > Duration.zero ? (v) { aloud.seek(from + l * v); setState(() => drag = null); } : null),
      Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, children: [Text(timeOf(at), style: type(text, 600)), Text(l > Duration.zero ? leftOf(left) : '', style: type(text, 500, Hue.soft))]),
    ]);
  }

  Widget _buttons(double z, double gap) {
    final many = aloud.chapters.length > 1;
    Widget sign(String icon, String name, VoidCallback? tap, double z) => Round(icon, name, tap, color: const Color(0x00000000), inner: z, size: (z * 1.6).clamp(48, 84));
    return FittedBox(fit: BoxFit.scaleDown, child: Row(mainAxisSize: MainAxisSize.min, spacing: gap, children: [
      if (many) sign('previous', 'Chapter before', aloud.previous, z * .66),
      sign('back15', '15 seconds back', () => aloud.skip(-15), z * .86),
      if (aloud.waiting) SizedBox.square(dimension: (z * 1.6).clamp(48, 84), child: Center(child: Waiting(true, size: z))) else sign(aloud.playing ? 'pause' : 'play', aloud.playing ? 'Pause' : 'Play', aloud.toggle, z),
      sign('forward30', '30 seconds on', () => aloud.skip(30), z * .86),
      if (many) sign('next', 'Next chapter', aloud.chapter + 1 < aloud.chapters.length ? aloud.next : null, z * .66),
    ]));
  }

  Widget _signs(double h) => Row(mainAxisSize: MainAxisSize.min, spacing: 12, children: [
    Press(label: 'Speed, ${paceOf(aloud.pace)}', radius: h / 2, onTap: () => askPace(context), child: Container(height: h, padding: EdgeInsets.symmetric(horizontal: h * .42), alignment: Alignment.center, decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(h / 2)), child: Text(paceOf(aloud.pace), textScaler: TextScaler.noScaling, style: type(16, 600)))),
    Round('moon', aloud.sleeps ? 'It stops by itself' : 'Stop by itself', () => askRest(context), size: h, ink: aloud.sleeps ? Hue.lilac : const Color(0xFFFFFFFF)),
  ]);

  String get _about => (aloud.tale?.episode?.about ?? '').trim();
  Widget _beside({VoidCallback? onPick}) => aloud.chapters.length > 1 ? ChapterList(onPick: onPick) : SingleChildScrollView(padding: const EdgeInsets.symmetric(horizontal: 8), child: Text(_about, style: type(17, 500, Hue.bright, 27)));
  Widget? _row() {
    final many = aloud.chapters.length > 1, left = aloud.length - aloud.at;
    if (!many && _about.isEmpty) return null;
    return Press(label: many ? 'Chapters' : 'What it is about', radius: 14, onTap: () => setState(() => list = true), child: SizedBox(height: 58, child: Row(children: [
      const SizedBox(width: 8), Ic(many ? 'list' : 'info', size: 22, color: Hue.soft), const SizedBox(width: 16), Expanded(child: Text(many ? 'Chapters' : 'What it is about', maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600))),
      if (many && left > Duration.zero) Text(leftOf(left), style: type(15, 500, Hue.soft)), const SizedBox(width: 10), const Ic('right', size: 18, color: Hue.dim), const SizedBox(width: 6)])));
  }

  Widget _tall(Tale t, Size size, EdgeInsets pad) {
    final side = size.width < 600 ? 24.0 : 80.0, w = size.width - side * 2, big = size.width >= 600, row = _row();
    final foot = [_line(15), const SizedBox(height: 8), _buttons(big ? 52 : 44, big ? 18 : 6), const SizedBox(height: 14), _signs(48)];
    return GestureDetector(
      onVerticalDragEnd: list ? null : (d) { if ((d.primaryVelocity ?? 0) > 500) Go.back(context); },
      child: Padding(padding: EdgeInsets.fromLTRB(side, pad.top + 8, side, pad.bottom + 14), child: list
        ? Column(children: [
            Row(children: [_cover(t, 60), const SizedBox(width: 14), Expanded(child: _names(t, 17, middle: false)), Round('down', 'The cover', () => setState(() => list = false))]),
            const SizedBox(height: 14), Expanded(child: _beside()), const SizedBox(height: 12), ...foot])
        : Column(children: [
            Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, children: [Round('down', 'Smaller', () => Go.back(context)), Round('more', 'More', _more)]),
            Expanded(child: LayoutBuilder(builder: (_, b) => Center(child: _cover(t, (b.maxHeight - 36).clamp(60, t.book == null ? w - 30 : w * 1.05).toDouble())))),
            _names(t, big ? 28 : 24), const SizedBox(height: 16), ...foot, if (row != null) ...[const SizedBox(height: 10), row] else const SizedBox(height: 20)])));
  }

  Widget _wide(Tale t, Size size, EdgeInsets pad) {
    final flat = size.height < 560, edge = flat ? 20.0 : 40.0, more = aloud.chapters.length > 1 || _about.isNotEmpty;
    final head = Row(children: [Round('down', 'Smaller', () => Go.back(context)), const Spacer(), if (flat && more) Round(aloud.chapters.length > 1 ? 'list' : 'info', aloud.chapters.length > 1 ? 'Chapters' : 'What it is about', () => setState(() => list = !list)), const SizedBox(width: 10), Round('more', 'More', _more)]);
    final frame = EdgeInsets.fromLTRB(edge + pad.left, pad.top + (flat ? 10 : 36), edge + pad.right, pad.bottom + (flat ? 6 : 30));
    if (flat) {
      return Padding(padding: frame, child: Column(children: [head, Expanded(child: Row(children: [
        const SizedBox(width: 20), LayoutBuilder(builder: (_, b) => _cover(t, (b.maxHeight - 20).clamp(60, 300).toDouble())), const SizedBox(width: 36),
        Expanded(child: list ? _beside(onPick: () => setState(() => list = false)) : Center(child: SingleChildScrollView(child: Column(children: [_names(t, 21), const SizedBox(height: 6), _line(15), _buttons(38, 8), const SizedBox(height: 6), _signs(44)])))),
      ]))]));
    }
    final w = (size.width * .3).clamp(320, 560).toDouble(), high = (size.height * .42).clamp(180, t.book == null ? w : 760).toDouble();
    final left = SizedBox(width: w, child: SingleChildScrollView(clipBehavior: Clip.none, child: Column(children: [_cover(t, high), const SizedBox(height: 24), _names(t, 27), const SizedBox(height: 18), _line(16), const SizedBox(height: 10), _buttons(46, 12), const SizedBox(height: 16), _signs(46)])));
    return Padding(padding: frame, child: Column(children: [head, Expanded(child: !more ? Center(child: left) : Row(mainAxisAlignment: MainAxisAlignment.center, children: [
      Center(child: left), SizedBox(width: size.width * .08),
      SizedBox(width: (size.width * .4).clamp(320, 680).toDouble(), child: Padding(padding: EdgeInsets.symmetric(vertical: size.height * .05), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Padding(padding: const EdgeInsets.fromLTRB(8, 0, 8, 12), child: Text(aloud.chapters.length > 1 ? 'Chapters' : 'What it is about', style: type(20, 600))), Expanded(child: _beside())]))),
    ]))]));
  }
}
