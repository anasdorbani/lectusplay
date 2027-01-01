import 'dart:math';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'data.dart';
import 'look.dart';
import 'parts.dart';

/// What the name of a version says, taken apart: "French with subtitles, Full HD HDR, dubbed" is French, Full HD, and "HDR, dubbed, subtitles".
class VersionWords {
  VersionWords._(this.version, this.edition, this.language, this.quality, this.more);
  factory VersionWords(Version v) {
    final parts = v.name.split(', ');
    var language = '', quality = '';
    final more = <String>[];
    const subs = ' with subtitles';
    final first = parts.first.endsWith(subs) ? parts.first.substring(0, parts.first.length - subs.length) : parts.first;
    if (_languages.contains(first)) {
      language = first; parts.removeAt(0);
      if (first.length < v.name.split(', ').first.length) more.add('subtitles');
    }
    for (final p in parts) {
      if (v.edition.isNotEmpty && p.toLowerCase() == v.edition.toLowerCase()) continue;
      final q = quality.isNotEmpty ? null : const ['4K', 'Full HD', 'HD', 'Standard'].where((q) => p == q || p.startsWith('$q ')).firstOrNull;
      if (q == null) { more.add(p); continue; }
      quality = q;
      if (p.length > q.length) more.insert(0, p.substring(q.length + 1));
    }
    var s = more.join(', ');
    if (s.isNotEmpty) s = s[0].toUpperCase() + s.substring(1);
    if (quality.isEmpty) { quality = s.isEmpty ? (language.isEmpty ? v.name : 'Standard') : s; s = ''; }
    return VersionWords._(v, cut(v.edition), language, quality, s);
  }

  final Version version;

  /// [language] is '' when all versions have the same one. [quality] is never empty: the most important word.
  final String language, quality, more;

  /// "Director’s cut", "As in cinemas", or whatever somebody called it; '' when it has none.
  final String edition;

  /// What is worth a mark beside the facts: "4K", "HDR", "Dolby Vision", "3D".
  static List<String> marks(Version? v) {
    final s = v?.name ?? '';
    return [for (final (word, sign) in const [('4K', r'\b4K\b'), ('Dolby Vision', r'\bDolby Vision\b'), ('HDR', r'\bHDR\b'), ('3D', r'\b3D\b')]) if (RegExp(sign).hasMatch(s)) word];
  }

  /// For the button: "English, 4K", or "Director’s cut, 4K".
  String get short => [if (edition.isNotEmpty) edition else if (language.isNotEmpty) language, quality].join(', ');

  /// The name of an edition in plain words.
  static String cut(String s) {
    final t = s.trim().replaceAll("'", '’');
    if (t.isEmpty) return '';
    if (RegExp(r'^(the )?theatrical( (cut|edition|version|release))?$', caseSensitive: false).hasMatch(t)) return 'As in cinemas';
    // "Director’s Cut" and "EXTENDED EDITION" are written as sentences are; a name that somebody made up stays.
    return RegExp(r'^[\p{L}’]+( (cut|edition|version))?$', caseSensitive: false, unicode: true).hasMatch(t) && t != 'IMAX' ? t[0].toUpperCase() + t.substring(1).toLowerCase() : t;
  }

  static const _languages = {'Unknown language', 'Many languages', 'With subtitles', 'English', 'French', 'Arabic', 'Spanish', 'German', 'Italian', 'Portuguese', 'Dutch', 'Turkish', 'Polish', 'Russian', 'Romanian', 'Greek', 'Swedish', 'Norwegian', 'Danish', 'Finnish', 'Hindi', 'Persian', 'Kurdish', 'Albanian', 'Serbian and Croatian', 'Bulgarian', 'Hungarian', 'Czech', 'Hebrew', 'Chinese', 'Japanese', 'Korean', 'Urdu', 'Tamil', 'Punjabi', 'Bengali', 'Vietnamese', 'Thai'};
}

/// The version in use, and a press opens the list of all of them. Nothing where there is only one.
/// The player has its own button: it calls [VersionPick.open].
class VersionPick extends StatefulWidget {
  const VersionPick({super.key, required this.versions, required this.chosen, required this.onPick, this.height = 50, this.width});
  final List<Version> versions;
  final Version? chosen;
  final ValueChanged<Version> onPick;
  final double height;
  final double? width;

  /// Shows the list under [beside] (above it where there is more room), on phones as a sheet from the bottom. Gives the version that was chosen, or null.
  static Future<Version?> open(BuildContext context, {required List<Version> versions, Version? chosen, Rect? beside}) {
    final own = LibraryOf.read(context).choice('language', 'Any');
    final list = _List(versions, chosen, own == 'Any' ? _mine[View.of(context).platformDispatcher.locale.languageCode] ?? '' : own);
    if (Room.of(context) == Room.phone || beside == null) {
      return showGeneralDialog<Version>(
        context: context, useRootNavigator: true, barrierDismissible: true, barrierLabel: 'Close', barrierColor: const Color(0x8C000000), transitionDuration: const Duration(milliseconds: 260),
        pageBuilder: (c, _, _) {
          final size = MediaQuery.sizeOf(c), safe = MediaQuery.paddingOf(c);
          return Align(alignment: Alignment.bottomCenter, child: _Pull(child: Container(
            constraints: BoxConstraints(maxWidth: 560, maxHeight: size.height * (size.width > size.height ? .9 : .72)), padding: EdgeInsets.only(bottom: safe.bottom),
            decoration: const BoxDecoration(color: Hue.sheet, borderRadius: BorderRadius.vertical(top: Radius.circular(28))),
            child: Column(mainAxisSize: MainAxisSize.min, children: [
              Container(width: 40, height: 5, margin: const EdgeInsets.only(top: 12, bottom: 6), decoration: BoxDecoration(color: const Color(0x4DFFFFFF), borderRadius: BorderRadius.circular(3))),
              Flexible(child: list),
            ]))));
        },
        transitionBuilder: (_, a, _, child) => SlideTransition(position: CurvedAnimation(parent: a, curve: Curves.easeOutCubic, reverseCurve: Curves.easeInCubic).drive(Tween(begin: const Offset(0, 1), end: Offset.zero)), child: child));
    }
    return showGeneralDialog<Version>(
      context: context, useRootNavigator: true, barrierDismissible: true, barrierLabel: 'Close', barrierColor: const Color(0x00000000), transitionDuration: const Duration(milliseconds: 160),
      pageBuilder: (c, _, _) => CustomSingleChildLayout(delegate: _Under(beside), child: DecoratedBox(
        decoration: BoxDecoration(color: const Color(0xF71A1522), borderRadius: BorderRadius.circular(22), boxShadow: const [BoxShadow(color: Color(0x99000000), blurRadius: 40, offset: Offset(0, 14))]),
        child: Padding(padding: const EdgeInsets.symmetric(vertical: 4), child: list))),
      transitionBuilder: (_, a, _, child) => FadeTransition(opacity: CurvedAnimation(parent: a, curve: Curves.easeOut), child: child));
  }

  static const _mine = {'en': 'English', 'fr': 'French', 'ar': 'Arabic', 'es': 'Spanish', 'de': 'German', 'it': 'Italian', 'pt': 'Portuguese', 'nl': 'Dutch', 'tr': 'Turkish', 'pl': 'Polish', 'ru': 'Russian'};
  @override
  State<VersionPick> createState() => _VersionPickState();
}

class _VersionPickState extends State<VersionPick> {
  bool open = false;
  Future<void> _open() async {
    final box = context.findRenderObject()! as RenderBox;
    setState(() => open = true);
    final v = await VersionPick.open(context, versions: widget.versions, chosen: widget.chosen, beside: box.localToGlobal(Offset.zero) & box.size);
    if (!mounted) return;
    setState(() => open = false);
    if (v != null && v.id != widget.chosen?.id) widget.onPick(v);
  }

  @override
  Widget build(BuildContext context) {
    if (widget.versions.length < 2) return const SizedBox.shrink();
    final v = VersionWords(widget.chosen ?? widget.versions.first), ink = open ? Hue.ink : const Color(0xFFFFFFFF);
    return Press(label: 'Version: ${v.short}', onTap: _open, radius: widget.height / 2, child: AnimatedContainer(
      duration: const Duration(milliseconds: 120), height: widget.height, width: widget.width, padding: const EdgeInsets.symmetric(horizontal: 18),
      decoration: BoxDecoration(color: open ? const Color(0xFFFFFFFF) : Hue.glass, borderRadius: BorderRadius.circular(widget.height / 2)),
      child: Row(mainAxisSize: MainAxisSize.min, mainAxisAlignment: MainAxisAlignment.center, children: [
        Flexible(child: Text(v.short, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 600, ink))), const SizedBox(width: 10), Ic('down', size: 18, color: ink),
      ])));
  }
}

/// Under the button, with its left edge; above it when there is more room there. At most 60 % of the window high.
class _Under extends SingleChildLayoutDelegate {
  const _Under(this.button);
  final Rect button;
  static const _gap = 10.0, _edge = 12.0;
  bool _above(Size s) => s.height - button.bottom < 300 && button.top > s.height - button.bottom;
  @override
  BoxConstraints getConstraintsForChild(BoxConstraints b) {
    final room = (_above(b.biggest) ? button.top : b.maxHeight - button.bottom) - _gap - _edge;
    return BoxConstraints(minWidth: 300, maxWidth: min(380, b.maxWidth - 2 * _edge), maxHeight: max(120, min(room, b.maxHeight * .6)));
  }

  @override
  Offset getPositionForChild(Size s, Size c) => Offset(
    (button.left + c.width > s.width - _edge ? button.right - c.width : button.left).clamp(_edge, max(_edge, s.width - c.width - _edge)).toDouble(),
    (_above(s) ? button.top - _gap - c.height : button.bottom + _gap).clamp(_edge, max(_edge, s.height - c.height - _edge)).toDouble());
  @override
  bool shouldRelayout(_Under old) => old.button != button;
}

/// A sheet that follows the finger down and closes.
class _Pull extends StatefulWidget {
  const _Pull({required this.child});
  final Widget child;
  @override
  State<_Pull> createState() => _PullState();
}

class _PullState extends State<_Pull> {
  double y = 0;
  @override
  Widget build(BuildContext context) => GestureDetector(
    onVerticalDragUpdate: (d) => setState(() => y = max(0, y + d.delta.dy)),
    onVerticalDragEnd: (d) { if (y > 90 || (d.primaryVelocity ?? 0) > 600) { Navigator.of(context).pop(); } else { setState(() => y = 0); } },
    child: Transform.translate(offset: Offset(0, y), child: widget.child));
}

class _List extends StatefulWidget {
  const _List(this.versions, this.chosen, this.own);
  final List<Version> versions;
  final Version? chosen;
  final String own;
  @override
  State<_List> createState() => _ListState();
}

class _ListState extends State<_List> {
  static const _row = 46.0, _head = 38.0, _many = 12;
  late final all = [for (final v in widget.versions) VersionWords(v)];

  /// The editions, those with a name first; empty when it makes no difference.
  late final List<String> cuts = () {
    final l = {for (final t in all) t.edition}.toList();
    if (l.length < 2) return const <String>[];
    if (l.remove('')) l.add('');
    return l;
  }();
  late String cut = cuts.isEmpty ? '' : all.firstWhere((t) => t.version.id == widget.chosen?.id, orElse: () => all.first).edition;
  List<VersionWords> get mine => cuts.isEmpty ? all : [for (final t in all) if (t.edition == cut) t];
  List<String> get languages {
    final l = {for (final t in mine) t.language}.toList();
    if (l.remove(widget.own)) l.insert(0, widget.own);
    return l;
  }
  String? only; // one language, or all
  late List<VersionWords> shown = _pick();
  late int at = max(0, shown.indexWhere((t) => t.version.id == widget.chosen?.id));
  late final scroll = ScrollController(initialScrollOffset: max(0, _top(at) - _row * 2.5));
  final node = FocusNode();
  String typed = '';
  DateTime last = DateTime(0);

  @override
  void dispose() { scroll.dispose(); node.dispose(); super.dispose(); }

  List<VersionWords> _pick() => [for (final l in languages) if (only == null || only == l) ...mine.where((t) => t.language == l)];
  bool _headed(int i) => shown[i].language.isNotEmpty && (i == 0 || shown[i - 1].language != shown[i].language);
  double _top(int i) { var y = 0.0; for (var n = 0; n <= i && n < shown.length; n++) { if (_headed(n)) y += _head; if (n < i) y += _row; } return y; }

  void _to(int i) {
    setState(() => at = i.clamp(0, shown.length - 1));
    if (!scroll.hasClients) return;
    final y = _top(at), p = scroll.position, from = _headed(at) ? y - _head : y;
    final to = from < p.pixels ? from : y + _row + 8 > p.pixels + p.viewportDimension ? y + _row + 8 - p.viewportDimension : p.pixels;
    if (to != p.pixels) scroll.animateTo(to.clamp(0, p.maxScrollExtent).toDouble(), duration: const Duration(milliseconds: 120), curve: Curves.easeOut);
  }

  void _only(String? l) => setState(() {
    final now = shown[at].version.id;
    only = l; shown = _pick(); at = max(0, shown.indexWhere((t) => t.version.id == now));
    if (scroll.hasClients) scroll.jumpTo(0);
  });

  void _cut(String c) => setState(() {
    cut = c; only = null; shown = _pick(); at = max(0, shown.indexWhere((t) => t.version.id == widget.chosen?.id));
    if (scroll.hasClients) scroll.jumpTo(0);
  });

  KeyEventResult _key(FocusNode _, KeyEvent k) {
    if (k is KeyUpEvent) return KeyEventResult.ignored;
    final key = k.logicalKey;
    if (key == LogicalKeyboardKey.arrowDown) { _to(at + 1); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.arrowUp) { _to(at - 1); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.home) { _to(0); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.end) { _to(shown.length - 1); return KeyEventResult.handled; }
    if (key == LogicalKeyboardKey.arrowLeft || key == LogicalKeyboardKey.arrowRight) {
      if (cuts.isNotEmpty) { final n = cuts.indexOf(cut) + (key == LogicalKeyboardKey.arrowRight ? 1 : -1); if (n >= 0 && n < cuts.length) _cut(cuts[n]); }
      else if (_chips) { final l = [null, ...languages], n = l.indexOf(only) + (key == LogicalKeyboardKey.arrowRight ? 1 : -1); if (n >= 0 && n < l.length) _only(l[n]); }
      return KeyEventResult.handled;
    }
    if (key == LogicalKeyboardKey.enter || key == LogicalKeyboardKey.numpadEnter || key == LogicalKeyboardKey.select || key == LogicalKeyboardKey.space && typed.isEmpty) { if (k is KeyDownEvent) Navigator.of(context).pop(shown[at].version); return KeyEventResult.handled; }
    final c = k.character, now = DateTime.now();
    if (c == null || c.isEmpty || c.codeUnitAt(0) < 32) return KeyEventResult.ignored;
    if (now.difference(last).inMilliseconds > 900) typed = '';
    last = now; typed += c.toLowerCase();
    // The first letters of the language, or of the quality.
    for (final f in <String Function(VersionWords)>[(t) => '${t.language} ${t.quality} ${t.more}'.trim(), (t) => t.quality, (t) => t.more]) {
      final i = shown.indexWhere((t) => f(t).toLowerCase().startsWith(typed));
      if (i >= 0) { _to(i); break; }
    }
    return KeyEventResult.handled;
  }

  bool get _chips => mine.length >= _many && languages.length > 1;

  @override
  Widget build(BuildContext context) => Semantics(scopesRoute: true, namesRoute: true, label: 'Versions', explicitChildNodes: true, child: Focus(
    focusNode: node, autofocus: true, onKeyEvent: _key,
    child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      if (cuts.isNotEmpty) SizedBox(height: 50, child: ExcludeFocus(child: ListView(scrollDirection: Axis.horizontal, padding: const EdgeInsets.fromLTRB(28, 6, 16, 0), children: [
        for (final c in cuts) Padding(padding: const EdgeInsets.only(right: 22), child: Press(label: c.isEmpty ? 'Other' : c, chosen: c == cut, radius: 10, space: 2, onTap: () => _cut(c), child: Center(child: Text(c.isEmpty ? 'Other' : c, style: type(17, 700, c == cut ? const Color(0xFFFFFFFF) : Hue.dim))))),
      ]))),
      if (_chips) SizedBox(height: 52, child: ExcludeFocus(child: ListView(scrollDirection: Axis.horizontal, padding: const EdgeInsets.fromLTRB(12, 10, 12, 6), children: [
        for (final l in [null, ...languages]) Padding(padding: const EdgeInsets.only(right: 6), child: Press(label: l ?? 'All languages', chosen: l == only, radius: 18, onTap: () => _only(l), child: Container(
          height: 36, alignment: Alignment.center, padding: const EdgeInsets.symmetric(horizontal: 14), decoration: BoxDecoration(color: l == only ? Hue.here : Hue.glass, borderRadius: BorderRadius.circular(18)),
          child: Text(l == null ? 'All' : l.isEmpty ? 'Other' : l, style: type(14, 600))))),
      ]))),
      Flexible(child: ListView.builder(
        controller: scroll, shrinkWrap: true, padding: const EdgeInsets.symmetric(vertical: 4), itemCount: shown.length, itemExtentBuilder: (i, _) => i >= shown.length ? null : _row + (_headed(i) ? _head : 0),
        itemBuilder: (_, i) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          if (_headed(i)) SizedBox(height: _head, child: Padding(padding: const EdgeInsets.fromLTRB(28, 12, 28, 0), child: Semantics(header: true, child: Text(shown[i].language, style: type(14, 600, Hue.dim))))),
          _line(i),
        ]))),
    ])));

  Widget _line(int i) {
    final t = shown[i], on = t.version.id == widget.chosen?.id;
    return Semantics(button: true, selected: on, label: [if (t.language.isNotEmpty) t.language, t.quality, if (t.more.isNotEmpty) t.more].join(', '), excludeSemantics: true, onTap: () => Navigator.of(context).pop(t.version), child: MouseRegion(
      cursor: SystemMouseCursors.click, onHover: (_) { if (at != i) setState(() => at = i); },
      child: GestureDetector(behavior: HitTestBehavior.opaque, onTap: () => Navigator.of(context).pop(t.version), child: Container(
        key: ValueKey('version ${t.version.id}'), height: _row, margin: const EdgeInsets.symmetric(horizontal: 12), padding: const EdgeInsets.symmetric(horizontal: 16),
        decoration: BoxDecoration(color: on ? Hue.here : i == at && !Room.touch ? const Color(0x1FFFFFFF) : null, borderRadius: BorderRadius.circular(14), border: i == at && !Room.touch ? Border.all(color: on ? const Color(0xB3FFFFFF) : const Color(0x33FFFFFF), width: 1.5) : null),
        child: Row(children: [
          Flexible(flex: 0, child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 210), child: Text(t.quality, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 700)))),
          if (t.more.isNotEmpty) ...[const SizedBox(width: 10), Expanded(child: Text(t.more, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 500, Hue.soft)))] else const Spacer(),
          if (on) const Padding(padding: EdgeInsets.only(left: 10), child: Ic('check', size: 20)),
        ])))));
  }
}
