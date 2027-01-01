import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../look.dart';
import '../parts.dart';

/// Black glass with a few choices: from the bottom on phones, beside the button ([beside]) on wide windows, or from the [left] edge.
Future<T?> panel<T>(BuildContext context, {required String label, required WidgetBuilder build, Rect? beside, bool left = false}) {
  final phone = Room.of(context) == Room.phone || (beside == null && !left);
  return showGeneralDialog<T>(
    context: context, useRootNavigator: true, barrierDismissible: true, barrierLabel: 'Close', barrierColor: beside != null ? const Color(0x33000000) : Hue.shade, transitionDuration: const Duration(milliseconds: 240),
    pageBuilder: (context, _, _) {
      final size = MediaQuery.sizeOf(context), safe = MediaQuery.paddingOf(context);
      Widget glass(BorderRadius radius, EdgeInsets pad, BoxConstraints room) => ClipRRect(borderRadius: radius, child: BackdropFilter(
        filter: ui.ImageFilter.blur(sigmaX: 24, sigmaY: 24),
        child: Container(color: const Color(0xD9000000), constraints: room, padding: pad, child: Semantics(scopesRoute: true, namesRoute: true, label: label, explicitChildNodes: true, child: Builder(builder: build)))));
      if (phone) {
        return Align(alignment: Alignment.bottomCenter, child: glass(const BorderRadius.vertical(top: Radius.circular(28)), EdgeInsets.fromLTRB(12, 14, 12, 14 + safe.bottom), BoxConstraints(minWidth: size.width.clamp(0, 520), maxWidth: 520, maxHeight: size.height * .84 - safe.top)));
      }
      if (left) {
        return Align(alignment: Alignment.centerLeft, child: glass(const BorderRadius.horizontal(right: Radius.circular(28)), EdgeInsets.fromLTRB(16 + safe.left, 28 + safe.top, 16, 16 + safe.bottom), BoxConstraints(minWidth: 340, maxWidth: 340, minHeight: size.height)));
      }
      return CustomSingleChildLayout(delegate: _Beside(beside!), child: glass(BorderRadius.circular(24), const EdgeInsets.all(12), BoxConstraints(minWidth: 320, maxWidth: 360, maxHeight: size.height * .7)));
    },
    transitionBuilder: (_, a, _, child) {
      final c = CurvedAnimation(parent: a, curve: Curves.easeOutCubic, reverseCurve: Curves.easeInCubic);
      return phone || left ? SlideTransition(position: Tween(begin: phone ? const Offset(0, 1) : const Offset(-1, 0), end: Offset.zero).animate(c), child: child) : FadeTransition(opacity: c, child: child);
    });
}

class _Beside extends SingleChildLayoutDelegate {
  const _Beside(this.button);
  final Rect button;
  @override
  BoxConstraints getConstraintsForChild(BoxConstraints b) => b.loosen();
  @override
  Offset getPositionForChild(Size size, Size child) => Offset((button.right - child.width).clamp(12, size.width - child.width - 12), button.center.dy > size.height / 2 ? button.top - child.height - 10 : button.bottom + 10);
  @override
  bool shouldRelayout(_Beside old) => old.button != button;
}

/// The title of a panel and what is below it, which scrolls when there is a lot.
class PanelList extends StatelessWidget {
  const PanelList(this.title, this.children, {super.key, this.mark});
  final String title;

  /// In front of the title.
  final Widget? mark;
  final List<Widget> children;
  @override
  Widget build(BuildContext context) => SingleChildScrollView(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    Padding(padding: const EdgeInsets.fromLTRB(14, 6, 14, 10), child: Row(children: [if (mark != null) Padding(padding: const EdgeInsets.only(right: 14), child: mark), Expanded(child: Semantics(header: true, child: Text(title, style: type(20, 700))))])),
    ...children,
  ]));
}

/// One choice of a panel; the chosen one is purple with a check.
class Choice extends StatelessWidget {
  const Choice(this.text, this.on, this.onTap, {super.key});
  final String text;
  final bool on;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) => Padding(padding: const EdgeInsets.only(bottom: 2), child: Press(
    label: text, chosen: on, onTap: onTap, radius: 16,
    child: Container(
      constraints: const BoxConstraints(minHeight: 50), padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6), decoration: BoxDecoration(color: on ? Hue.here : null, borderRadius: BorderRadius.circular(16)),
      child: Row(children: [Expanded(child: Text(text, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(17, 600))), if (on) const Ic('check', size: 20)]))));
}

/// A row of short choices under a small heading.
class PanelPills<T> extends StatelessWidget {
  const PanelPills(this.title, this.all, this.chosen, this.onTap, {super.key});
  final String title;
  final Map<T, String> all;
  final T chosen;
  final ValueChanged<T> onTap;
  @override
  Widget build(BuildContext context) => Padding(padding: const EdgeInsets.fromLTRB(14, 10, 14, 6), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
    Text(title, style: type(14, 500, Hue.soft)), const SizedBox(height: 8),
    Wrap(spacing: 8, runSpacing: 8, children: [for (final e in all.entries) Pill(e.value, () => onTap(e.key), on: e.key == chosen)]),
  ]));
}

/// One page of the player's side panel. Its [rows] are asked for again whenever something changes.
class SidePage {
  const SidePage(this.title, this.rows, {this.note = ''});
  final String title, note;
  final List<Widget> Function(BuildContext context) rows;
}

/// Slides in from the right over the running picture, as on the TV; from the bottom where the window is narrow. Back goes up one page, then out.
Future<void> sidePanel(BuildContext context, SidePage first, {required Listenable news}) => showGeneralDialog<void>(
  context: context, useRootNavigator: true, barrierDismissible: true, barrierLabel: 'Close', barrierColor: const Color(0x00000000), transitionDuration: const Duration(milliseconds: 220),
  pageBuilder: (_, _, _) => SidePanel(first, news: news),
  transitionBuilder: (context, a, _, child) {
    final c = CurvedAnimation(parent: a, curve: Curves.easeOutCubic, reverseCurve: Curves.easeInCubic), low = SidePanel.low(context);
    return FadeTransition(opacity: c, child: SlideTransition(position: Tween(begin: low ? const Offset(0, .12) : const Offset(.08, 0), end: Offset.zero).animate(c), child: child));
  });

class SidePanel extends StatefulWidget {
  const SidePanel(this.first, {super.key, required this.news});
  final SidePage first;
  final Listenable news;
  static bool low(BuildContext context) => MediaQuery.sizeOf(context).width < 600;
  static SidePanelState of(BuildContext context) => context.findAncestorStateOfType<SidePanelState>()!;
  @override
  State<SidePanel> createState() => SidePanelState();
}

class SidePanelState extends State<SidePanel> {
  late final pages = [widget.first];
  void open(SidePage p) => setState(() => pages.add(p));
  void up() => pages.length > 1 ? setState(pages.removeLast) : close();
  void close() { if (mounted) Navigator.of(context).pop(); }

  /// Something changed that nobody else tells of.
  void again() { if (mounted) setState(() {}); }

  @override
  Widget build(BuildContext context) {
    final size = MediaQuery.sizeOf(context), safe = MediaQuery.viewPaddingOf(context), low = SidePanel.low(context), small = size.height < 500, page = pages.last;
    final wide = low ? size.width : math.min(small ? 460.0 : 620.0, size.width * .62), into = low ? 20.0 : wide * (small ? .2 : .25), end = low ? 20.0 : math.max(small ? 24.0 : 40.0, safe.right);
    const black = Color(0xFF000000);
    return PopScope(canPop: pages.length < 2, onPopInvokedWithResult: (gone, _) { if (!gone) up(); }, child: Align(
      alignment: low ? Alignment.bottomCenter : Alignment.centerRight,
      child: Semantics(scopesRoute: true, namesRoute: true, label: page.title, explicitChildNodes: true, child: SizedBox(width: wide, height: low ? size.height * .72 : size.height, child: Stack(fit: StackFit.expand, children: [
        IgnorePointer(child: Fade(LinearGradient(begin: low ? Alignment.topCenter : Alignment.centerLeft, end: low ? Alignment.bottomCenter : Alignment.centerRight, colors: const [Color(0x00000000), Color(0xA0000000), Color(0xF2000000), black, black], stops: low ? const [0, .06, .14, .3, 1] : const [0, .12, .26, .5, 1]))),
        // The room before the words is still the picture: a press there closes.
        Padding(padding: EdgeInsets.only(left: into, right: end, top: low ? 64 : 0), child: AnimatedSwitcher(
          duration: const Duration(milliseconds: 160), layoutBuilder: (now, before) => Stack(fit: StackFit.expand, children: [...before, ?now]),
          child: ListenableBuilder(key: ObjectKey(page), listenable: widget.news, builder: (context, _) => ListView(
            padding: EdgeInsets.fromLTRB(0, low ? 0 : math.max(small ? 18.0 : 56.0, safe.top), 0, 24 + safe.bottom),
            children: [
              Row(children: [
                if (pages.length > 1) Padding(padding: const EdgeInsets.only(left: 4, right: 4), child: Round('left', 'Back', up, inner: 22, color: const Color(0x00000000))) else const SizedBox(width: 14),
                Expanded(child: Semantics(header: true, child: Text(page.title, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(small || low ? 22 : 30, 700)))),
                Round('remove', 'Close', close, inner: 20, color: const Color(0x00000000)),
              ]),
              if (page.note.isNotEmpty) Padding(padding: const EdgeInsets.fromLTRB(14, 2, 14, 0), child: Text(page.note, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(small ? 14 : 16, 500, Hue.dim))),
              SizedBox(height: small ? 8 : 18),
              ...page.rows(context),
            ])))),
      ])))));
  }
}

/// One line of the side panel: a choice with a tick, or something with an icon and what it is now.
class SideRow extends StatefulWidget {
  const SideRow(this.text, this.onTap, {super.key, this.icon, this.value = '', this.tone, this.on, this.lead, this.end});
  final String text, value;
  final String? icon;

  /// Null when it is no choice.
  final bool? on;

  /// A small picture before the words.
  final Widget? lead;
  final Widget? end;

  /// Of the value.
  final Color? tone;
  final VoidCallback? onTap;
  @override
  State<SideRow> createState() => _SideRowState();
}

class _SideRowState extends State<SideRow> {
  bool over = false;
  @override
  Widget build(BuildContext context) {
    final w = widget;
    return MouseRegion(onEnter: (_) => setState(() => over = true), onExit: (_) => setState(() => over = false), child: Press(
      label: [w.text, if (w.value.isNotEmpty) w.value].join(', '), chosen: w.on, onTap: w.onTap, radius: 14,
      child: AnimatedContainer(
        duration: const Duration(milliseconds: 100), constraints: const BoxConstraints(minHeight: 52), padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6), decoration: BoxDecoration(color: over && w.onTap != null ? const Color(0x24FFFFFF) : const Color(0x00FFFFFF), borderRadius: BorderRadius.circular(14)),
        child: Row(children: [
          if (w.on != null || w.icon != null) ...[SizedBox(width: 22, child: w.on == false ? null : Ic(w.on == true ? 'check' : w.icon!, size: 22, color: w.on == true ? Hue.lilac : const Color(0xFFFFFFFF))), const SizedBox(width: 16)],
          if (w.lead != null) ...[ExcludeSemantics(child: w.lead!), const SizedBox(width: 14)],
          Expanded(child: Text(w.text, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(17, 600))),
          if (w.value.isNotEmpty) Padding(padding: const EdgeInsets.only(left: 14), child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 170), child: Text(w.value, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 500, w.tone ?? Hue.soft)))),
          ?w.end,
        ]))));
  }
}

/// A value that goes one step down or up.
class SideShift extends StatelessWidget {
  const SideShift(this.text, this.value, this.by, {super.key, this.wide = 92});
  final double wide;
  final String text, value;
  final void Function(int step) by;
  @override
  Widget build(BuildContext context) => Focus(
    canRequestFocus: false, skipTraversal: true,
    onKeyEvent: (_, k) {
      final step = k.logicalKey == LogicalKeyboardKey.arrowLeft ? -1 : k.logicalKey == LogicalKeyboardKey.arrowRight ? 1 : 0;
      if (step == 0 || k is KeyUpEvent) return KeyEventResult.ignored;
      by(step);
      return KeyEventResult.handled;
    },
    child: Semantics(container: true, label: '$text, $value', explicitChildNodes: true, child: SizedBox(height: 52, child: Row(children: [
      const SizedBox(width: 14), Expanded(child: ExcludeSemantics(child: Text(text, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600)))),
      Round('left', '$text, less', () => by(-1), size: 40, inner: 18, color: const Color(0x00000000)),
      SizedBox(width: wide, child: ExcludeSemantics(child: Text(value, maxLines: 1, overflow: TextOverflow.ellipsis, textAlign: TextAlign.center, style: type(15, 600)))),
      Round('right', '$text, more', () => by(1), size: 40, inner: 18, color: const Color(0x00000000)),
    ]))));
}

/// A small heading between rows.
class SideHead extends StatelessWidget {
  const SideHead(this.text, {super.key});
  final String text;
  @override
  Widget build(BuildContext context) => Padding(padding: const EdgeInsets.fromLTRB(14, 16, 14, 6), child: Semantics(header: true, child: Text(text, style: type(14, 600, Hue.dim))));
}

/// On or off.
class Switched extends StatelessWidget {
  const Switched(this.on, {super.key});
  final bool on;
  @override
  Widget build(BuildContext context) => AnimatedContainer(
    duration: const Duration(milliseconds: 140), width: 46, height: 28, padding: const EdgeInsets.all(3), alignment: on ? Alignment.centerRight : Alignment.centerLeft, decoration: BoxDecoration(color: on ? Hue.purple : const Color(0x33FFFFFF), borderRadius: BorderRadius.circular(14)),
    child: Container(width: 22, height: 22, decoration: const BoxDecoration(color: Color(0xFFFFFFFF), shape: BoxShape.circle)));
}
