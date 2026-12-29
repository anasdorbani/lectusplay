import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../browse.dart';
import '../data.dart';
import '../look.dart';
import '../parts.dart';
import 'services.dart' show thousands;

/// Kind, service, category, language, quality, year, rating and order, in a panel that slides in from the right (from below on phones). The page behind changes with each choice.
Future<void> openFilter(BuildContext context, {required Kind kind, required Ask ask, required ValueChanged<Ask> onChange}) {
  final size = MediaQuery.sizeOf(context), low = size.width < 640 && size.height > size.width;
  return showGeneralDialog<void>(
    context: context, useRootNavigator: true, barrierDismissible: true, barrierLabel: 'Close', barrierColor: Color(low ? 0x8C000000 : 0x40000000), transitionDuration: const Duration(milliseconds: 240),
    pageBuilder: (_, _, _) => Align(alignment: low ? Alignment.bottomCenter : Alignment.centerRight, child: Container(
      width: low ? double.infinity : 400, height: low ? size.height * .82 : double.infinity, clipBehavior: Clip.antiAlias,
      decoration: BoxDecoration(color: Hue.sheet, borderRadius: low ? const BorderRadius.vertical(top: Radius.circular(28)) : const BorderRadius.horizontal(left: Radius.circular(28))), child: FilterPanel(kind, ask, onChange))),
    transitionBuilder: (_, a, _, child) => SlideTransition(position: CurvedAnimation(parent: a, curve: Curves.easeOutCubic, reverseCurve: Curves.easeInCubic).drive(Tween(begin: low ? const Offset(0, 1) : const Offset(1, 0), end: Offset.zero)), child: child));
}

class FilterPanel extends StatefulWidget {
  const FilterPanel(this.kind, this.ask, this.onChange, {super.key});
  final Kind kind;
  final Ask ask;
  final ValueChanged<Ask> onChange;
  @override
  State<FilterPanel> createState() => _FilterPanelState();
}

class _FilterPanelState extends State<FilterPanel> {
  late Ask ask = widget.ask;
  Choices all = const Choices();
  int? count;
  String? open; // the line whose choices are shown
  int turn = 0;

  @override
  void initState() {
    super.initState();
    LibraryOf.read(context).pages.choices(widget.kind).then((c) { if (mounted) setState(() => all = c); }, onError: (_) {});
    _count();
  }

  Future<void> _count() async {
    final mine = ++turn;
    try { final p = await LibraryOf.read(context).pages.page(widget.kind, ask, count: 1); if (mounted && mine == turn) setState(() => count = p.count); } catch (_) {}
  }

  void _set(Ask a) { setState(() { ask = a; open = null; }); widget.onChange(a); _count(); }

  KeyEventResult _key(FocusNode _, KeyEvent k) {
    if (k is KeyUpEvent) return KeyEventResult.ignored;
    if (open != null && (k.logicalKey == LogicalKeyboardKey.escape || k.logicalKey == LogicalKeyboardKey.arrowLeft)) { setState(() => open = null); return KeyEventResult.handled; }
    final f = FocusManager.instance.primaryFocus;
    if (k.logicalKey == LogicalKeyboardKey.arrowDown) { f is FocusScopeNode ? f.nextFocus() : f?.focusInDirection(TraversalDirection.down); return KeyEventResult.handled; }
    if (k.logicalKey == LogicalKeyboardKey.arrowUp) { f?.focusInDirection(TraversalDirection.up); return KeyEventResult.handled; }
    return KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) {
    // Name of the line, what is chosen, all choices with how many titles, and what a choice does.
    Group? none() => null;
    (String, String, String, List<(String, int, bool, Ask)>) groups(String icon, String name, Group? now, List<Group> l, Ask Function(Group?) to) =>
      (icon, name, now?.name ?? 'Any', [('Any', 0, now == null, to(none())), for (final g in l) (g.name, g.count, g.code == now?.code, to(g))]);
    (String, String, String, List<(String, int, bool, Ask)>) few(String icon, String name, int now, List<String> l, Ask Function(int) to) => (icon, name, l[now], [for (final (i, s) in l.indexed) (s, 0, i == now, to(i))]);
    final lines = [
      if (all.kinds.isNotEmpty) groups('grid', 'Kind', ask.kind, all.kinds, (g) => ask.but(kind: () => g)),
      if (all.apps.isNotEmpty) groups('layers', 'Service', ask.app, all.apps, (g) => ask.but(app: () => g)),
      if (all.categories.isNotEmpty) groups('list', 'Category', ask.category, all.categories, (g) => ask.but(category: () => g)),
      if (all.languages.length > 1) groups('languages', 'Language', ask.language, all.languages, (g) => ask.but(language: () => g)),
      few('version', 'Quality', ask.quality, Ask.qualities, (i) => ask.but(quality: i)),
      few('calendar', 'Year', ask.year, Ask.years, (i) => ask.but(year: i)),
      few('star', 'Rating', ask.rating, Ask.ratings, (i) => ask.but(rating: i)),
      few('order', 'Sort by', ask.sort, Ask.sorts, (i) => ask.but(sort: i)),
    ];
    final line = lines.where((l) => l.$2 == open).firstOrNull, pad = MediaQuery.paddingOf(context), what = widget.kind == Kind.movie ? 'movie' : 'show';
    return Semantics(scopesRoute: true, namesRoute: true, label: 'Filter', explicitChildNodes: true, child: FocusScope(autofocus: true, onKeyEvent: _key, child: SafeArea(left: false, top: Room.of(context) != Room.phone || MediaQuery.sizeOf(context).width > 600, child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Padding(padding: EdgeInsets.fromLTRB(line == null ? 28 : 14, 20 + (pad.top > 0 ? 0 : 6), 14, 10), child: Row(children: [
        if (line != null) ...[Round('left', 'Back', () => setState(() => open = null), inner: 22, color: const Color(0x00000000)), const SizedBox(width: 6)],
        Expanded(child: Semantics(header: true, child: Text(line?.$2 ?? 'Filter', style: type(24, 700, const Color(0xFFFFFFFF), 32)))),
        Round('remove', 'Close', () => Navigator.of(context).pop(), inner: 20, color: const Color(0x00000000)),
      ])),
      Expanded(child: line == null
        ? ListView(padding: const EdgeInsets.fromLTRB(14, 0, 14, 12), children: [for (final l in lines) _row(l.$1, l.$2, l.$3, set: l.$3 != 'Any' && !(l.$2 == 'Sort by' && ask.sort == 0), onTap: () => setState(() => open = l.$2))])
        // Some services have hundreds of categories.
        : ListView.builder(key: ValueKey(open), padding: const EdgeInsets.fromLTRB(14, 0, 14, 12), itemCount: line.$4.length, itemBuilder: (_, i) {
            final (name, n, on, to) = line.$4[i];
            return Press(label: [name, if (n > 0) '$n'].join(', '), chosen: on, radius: 14, autofocus: on, onTap: () => _set(to), child: Container(
              constraints: const BoxConstraints(minHeight: 50), padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 6), decoration: BoxDecoration(color: on ? Hue.here : null, borderRadius: BorderRadius.circular(14)),
              child: Row(children: [Expanded(child: Text(name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(17, 600))), if (n > 0) Text(thousands(n), style: type(14, 500, on ? Hue.soft : Hue.dim)), if (on) const Padding(padding: EdgeInsets.only(left: 12), child: Ic('check', size: 20))])));
          })),
      Padding(padding: const EdgeInsets.fromLTRB(20, 8, 20, 16), child: Row(children: [
        Expanded(child: MainButton(count == null ? 'Show' : 'Show ${thousands(count!)} $what${count == 1 ? '' : 's'}', () => Navigator.of(context).pop(), icon: null, height: 50)),
        if (ask.words.isNotEmpty || ask.sort > 0) ...[const SizedBox(width: 10), Round('erase', 'Clear all', () => _set(const Ask(all: true)), size: 50, inner: 22)],
      ])),
    ]))));
  }

  Widget _row(String icon, String name, String value, {required bool set, required VoidCallback onTap}) => Press(label: '$name, $value', radius: 14, onTap: onTap, child: Container(
    constraints: const BoxConstraints(minHeight: 54), padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6),
    child: Row(children: [
      Ic(icon, size: 22, color: set ? Hue.lilac : Hue.soft), const SizedBox(width: 16), Text(name, style: type(17, 600)), const SizedBox(width: 16),
      Expanded(child: Text(value, textAlign: TextAlign.right, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 500, set ? Hue.lilac : Hue.dim))), const SizedBox(width: 8), const Ic('right', size: 16, color: Hue.dim),
    ])));
}
