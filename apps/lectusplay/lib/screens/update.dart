import 'dart:math';

import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../look.dart';
import '../parts.dart';
import '../shell.dart';
import 'services.dart';

/// The sheet (phones) or corner card (tablets, computers) that says a new version is ready.
class UpdateNotice extends StatefulWidget {
  const UpdateNotice({super.key});
  @override
  State<UpdateNotice> createState() => _UpdateState();
}

class _UpdateState extends State<UpdateNotice> with SingleTickerProviderStateMixin {
  late final up = AnimationController(vsync: this, duration: const Duration(milliseconds: 320), reverseDuration: const Duration(milliseconds: 220))..forward();
  final sheet = GlobalKey();
  double? part; // how far the update is, null when it is not running
  bool failed = false, open = false, leaving = false;

  @override
  void dispose() { up.dispose(); super.dispose(); }

  Future<void> install() async {
    setState(() { part = 0; failed = false; });
    try {
      await LibraryOf.read(context).install((p) { if (mounted) setState(() => part = p); });
    } catch (_) {
      failed = true;
    }
    if (mounted) setState(() => part = null);
  }

  Future<void> later() async {
    if (part != null || leaving) return;
    leaving = true;
    final lib = LibraryOf.read(context);
    await up.reverse().orCancel.catchError((_) {});
    if (mounted) lib.later();
  }

  @override
  Widget build(BuildContext context) {
    final f = LibraryOf.of(context).fresh;
    if (f == null) return const SizedBox.shrink();
    return Room.of(context).big ? _card(context, f) : _sheet(context, f);
  }

  Widget _error() => Semantics(liveRegion: true, child: Text('The update did not work. Try again.', style: type(14, 600, Hue.bad, 18)));
  Widget _tile(double s) => Container(width: s, height: s, alignment: Alignment.center, decoration: BoxDecoration(color: Hue.tile, borderRadius: BorderRadius.circular((s * .23).roundToDouble())), child: ExcludeSemantics(child: Logo(name: false, height: (s * .48).roundToDouble())));
  Widget _news(Fresh f) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: 12, children: [
    for (final n in f.news) Row(crossAxisAlignment: CrossAxisAlignment.start, children: [const Ic('check', size: 20, color: Hue.lilac), const SizedBox(width: 12), Expanded(child: Text(n, style: type(16, 500, Hue.bright, 22)))])]);

  /// The button, which becomes the line that fills.
  Widget _button(String text, {double height = 56, double size = 17}) => _Fill(part, height: height, child: primary(text, install, height: height, size: size));

  Widget _sheet(BuildContext context, Fresh f) {
    final pad = MediaQuery.paddingOf(context);
    double tall() => sheet.currentContext?.size?.height ?? 400;
    return PopScope(canPop: false, onPopInvokedWithResult: (_, _) => later(), child: AnimatedBuilder(
      animation: up,
      builder: (_, child) => Stack(fit: StackFit.expand, children: [
        Semantics(label: 'Later', button: true, child: GestureDetector(behavior: HitTestBehavior.opaque, onTap: later, child: ColoredBox(color: Color.fromRGBO(0, 0, 0, .55 * up.value)))),
        Align(alignment: Alignment.bottomCenter, child: FractionalTranslation(translation: Offset(0, 1 - (up.status == AnimationStatus.forward ? Curves.easeOutCubic.transform(up.value) : up.value)), child: child)),
      ]),
      child: GestureDetector(
        onVerticalDragUpdate: part != null ? null : (d) => up.value -= d.primaryDelta! / tall(),
        onVerticalDragEnd: part != null ? null : (d) => (d.primaryVelocity ?? 0) > 600 || up.value < .7 ? later() : up.animateTo(1, duration: const Duration(milliseconds: 180), curve: Curves.easeOut),
        child: Semantics(scopesRoute: true, namesRoute: true, explicitChildNodes: true, label: 'New version', child: Container(
          key: sheet, constraints: BoxConstraints(maxWidth: 560, maxHeight: MediaQuery.sizeOf(context).height - max(pad.top, 12)), clipBehavior: Clip.antiAlias,
          decoration: const BoxDecoration(color: Hue.sheet, borderRadius: BorderRadius.vertical(top: Radius.circular(32))),
          child: SingleChildScrollView(padding: EdgeInsets.fromLTRB(24, 28, 24, max(34, pad.bottom + 8)), child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            Row(children: [_tile(64), const SizedBox(width: 16), Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Semantics(header: true, child: Text('LectusPlay ${f.version} is ready', style: type(24, 700, const Color(0xFFFFFFFF), 30))),
              if (!f.store && f.bytes > 0) Text('${(f.bytes / 1e6).round()} MB', style: type(14, 500, Hue.dim)),
            ]))]),
            const SizedBox(height: 24), _news(f),
            Container(constraints: const BoxConstraints(minHeight: 50), alignment: Alignment.center, padding: const EdgeInsets.symmetric(vertical: 14), child: failed ? _error() : null),
            _button(f.store ? 'Open the store' : 'Update now'), const SizedBox(height: 6), Quiet('Later', part == null ? later : null),
          ])))))));
  }

  Widget _card(BuildContext context, Fresh f) {
    final room = Room.of(context);
    return Align(alignment: Alignment.bottomRight, child: Padding(
      padding: EdgeInsets.fromLTRB(24, 24, 32, room == Room.upright ? barSpace(context).bottom + 12 : 28 + MediaQuery.paddingOf(context).bottom),
      child: FadeTransition(opacity: up, child: Semantics(container: true, explicitChildNodes: true, child: Container(
        width: f.store ? 424 : 372, padding: const EdgeInsets.all(18), decoration: BoxDecoration(color: const Color(0xFF1C1526), borderRadius: BorderRadius.circular(24)),
        child: AnimatedSize(duration: const Duration(milliseconds: 220), curve: Curves.easeOut, alignment: Alignment.bottomCenter, child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Row(children: [
            _tile(52), const SizedBox(width: 16),
            Expanded(child: Press(label: 'LectusPlay ${f.version} is ready, what’s new', radius: 8, onTap: () => setState(() => open = !open), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text('LectusPlay ${f.version} is ready', style: type(17, 700, const Color(0xFFFFFFFF), 22)), Text('What’s new', style: type(14, 500, Hue.lilac))]))),
            const SizedBox(width: 12),
            _button(f.store ? 'Open the store' : room == Room.desk ? 'Restart' : 'Update', height: 44, size: 15),
          ]),
          if (failed) Padding(padding: const EdgeInsets.only(top: 14), child: _error()),
          if (open) ...[const SizedBox(height: 18), _news(f), const SizedBox(height: 8), Quiet('Later', part == null ? later : null)],
        ])))))));
  }
}

/// Shows [child], or in its place a thin line filled up to [part].
class _Fill extends StatelessWidget {
  const _Fill(this.part, {required this.height, required this.child});
  final double? part;
  final double height;
  final Widget child;
  @override
  Widget build(BuildContext context) => Semantics(label: part == null ? null : 'Updating', value: part == null ? null : '${(part! * 100).round()}%', child: Stack(alignment: Alignment.center, fit: StackFit.passthrough, children: [
    Visibility.maintain(visible: part == null, child: child),
    if (part != null) Positioned.fill(child: Center(child: TweenAnimationBuilder(tween: Tween(begin: height, end: 6.0), duration: const Duration(milliseconds: 260), curve: Curves.easeOutCubic, builder: (_, h, _) => Far(part!, height: h, color: Hue.purple)))),
  ]));
}
