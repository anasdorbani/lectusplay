import 'dart:math';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../browse.dart';
import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../strip.dart';
import 'options.dart';
import 'services.dart' show sure;

/// What was watched: the last first, by day, with how far it was. Each service has a section of its own when there are several.
class HistoryScreen extends StatefulWidget {
  const HistoryScreen({super.key});
  @override
  State<HistoryScreen> createState() => _HistoryScreenState();
}

class _HistoryScreenState extends State<HistoryScreen> {
  final field = TextEditingController();
  final typing = FocusNode();
  int? service;
  Been? lit;
  @override
  void dispose() { field.dispose(); typing.dispose(); super.dispose(); }

  static int _of(Been b) => int.tryParse(b.item.id.split(':').first) ?? 0;

  static String _day(DateTime t, DateTime now) {
    final d = DateTime(now.year, now.month, now.day).difference(DateTime(t.year, t.month, t.day)).inHours;
    return d < 12 ? 'Today' : d < 36 ? 'Yesterday' : d < 24 * 6.5 ? const ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'][t.weekday - 1] : day(t);
  }

  Future<void> _clear() async {
    final lib = LibraryOf.read(context), name = lib.services.where((s) => s.id == service).firstOrNull?.name;
    if (!await sure(context, 'Clear history?', name == null ? 'Everything you watched is forgotten, and Continue is empty.' : 'What you watched with $name is forgotten.', 'Clear')) return;
    name == null ? lib.clearHistory() : lib.pages.clearService(service!);
  }

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), room = Room.of(context), size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), side = room.aside(size) && room != Room.phone;
    final left = side ? (room == Room.desk ? 104.0 : 100.0) + pad.left : room.side + pad.left, right = room.side + pad.right;
    final all = lib.pages.history, own = {for (final b in all) _of(b)}, names = {for (final s in lib.services) if (own.contains(s.id)) s.id: s.name};
    if (service != null && !names.containsKey(service)) service = null;
    final q = field.text.trim().toLowerCase(), l = [for (final b in all) if ((service == null || _of(b) == service) && (q.isEmpty || b.item.name.toLowerCase().contains(q))) b];
    final wide = min(size.width - left - right, 1180.0), columns = max(1, wide ~/ 440), high = MediaQuery.textScalerOf(context).scale(104);
    final days = <String, List<Been>>{};
    for (final b in l) { (days[_day(b.when, lib.now)] ??= []).add(b); }

    final page = Lit((lit ?? l.firstOrNull)?.item.poster ?? '', strength: .55, child: SafeArea(top: false, bottom: false, left: false, right: false, child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Padding(padding: EdgeInsets.fromLTRB(left, side ? pad.top + 32 : max(pad.top, 12), right, 14), child: Row(spacing: 10, children: [
        if (!side) Round('left', 'Back', () => Go.back(context), inner: 22),
        Expanded(child: Row(children: [
          Flexible(child: FittedBox(fit: BoxFit.scaleDown, alignment: Alignment.centerLeft, child: Semantics(header: true, child: Text('History', style: type(34, 700, const Color(0xFFFFFFFF), 42, -.5))))),
          if (all.isNotEmpty && size.width > 600) ...[const SizedBox(width: 24), SizedBox(width: 280, child: _find())],
        ])),
        if (all.isNotEmpty) Round('trash', 'Clear history', _clear, inner: 22),
      ])),
      if (all.isNotEmpty && size.width <= 600) Padding(padding: EdgeInsets.fromLTRB(left, 0, right, 14), child: _find()),
      if (names.length > 1) SizedBox(height: 58, child: ListView(scrollDirection: Axis.horizontal, padding: EdgeInsets.fromLTRB(left, 0, right, 14), children: [
        for (final MapEntry(:key, :value) in {null: 'All', ...names}.entries) Padding(padding: const EdgeInsets.only(right: 8), child: Pill(value, () => setState(() => service = key), on: key == service)),
      ])),
      Expanded(child: l.isEmpty
        ? Align(alignment: const Alignment(0, -.35), child: Padding(padding: EdgeInsets.only(left: side ? left : 24, right: 24), child: Column(mainAxisSize: MainAxisSize.min, children: [const Ic('clock', size: 48, color: Hue.lilac), const SizedBox(height: 16), Text(q.isEmpty ? 'What you watch appears here.' : 'Nothing called “${field.text.trim()}” was watched.', textAlign: TextAlign.center, style: type(17, 500, Hue.soft, 24))])))
        : CustomScrollView(primary: false, keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag, slivers: [
            for (final MapEntry(:key, :value) in days.entries) ...[
              SliverPadding(padding: EdgeInsets.fromLTRB(left, 10, right, 10), sliver: SliverToBoxAdapter(child: Heading(key, size: 18))),
              SliverPadding(padding: EdgeInsets.fromLTRB(left - 10, 0, right + max(0, size.width - left - right - wide), 16), sliver: SliverGrid.builder(
                gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(crossAxisCount: columns, mainAxisExtent: high, crossAxisSpacing: 14, mainAxisSpacing: 4), itemCount: value.length,
                itemBuilder: (_, i) => _Line(value[i], key: ValueKey(value[i].item.id), high: high, onLit: (on) { if (on && lit != value[i]) setState(() => lit = value[i]); }))),
            ],
            SliverToBoxAdapter(child: SizedBox(height: pad.bottom + 28)),
          ])),
    ])));
    return Scaffold(body: Beside(here: 'clock', child: page));
  }

  Widget _find() => Container(
    height: 44, padding: const EdgeInsets.only(left: 16, right: 4), decoration: BoxDecoration(color: const Color(0x1FFFFFFF), borderRadius: BorderRadius.circular(22)),
    child: Row(children: [
      const Ic('search', size: 18, color: Hue.soft), const SizedBox(width: 10),
      Expanded(child: TextField(controller: field, focusNode: typing, autocorrect: false, onChanged: (_) => setState(() {}), cursorColor: Hue.lilac, style: type(16, 600), decoration: InputDecoration.collapsed(hintText: 'In what you watched', hintStyle: type(16, 500, Hue.dim)))),
      if (field.text.isNotEmpty) Round('remove', 'Clear', () { field.clear(); setState(() {}); typing.requestFocus(); }, size: 36, inner: 16, color: const Color(0x00000000)),
    ]));
}

class _Line extends StatelessWidget {
  const _Line(this.b, {super.key, required this.high, required this.onLit});
  final Been b;
  final double high;
  final ValueChanged<bool> onLit;
  @override
  Widget build(BuildContext context) {
    final e = b.episode, lib = LibraryOf.read(context), item = b.item, poster = high - 20;
    final where = [if (e != null) 'S${e.season} E${e.number}, ${e.name}' else item.facts(rated: false).split(', ').take(2).join(', ')].join();
    final far = b.done ? 'Watched' : b.left > 0 ? '${spell(b.left)} left' : '', at = clock(b.when);
    return CallbackShortcuts(
      bindings: {const SingleActivator(LogicalKeyboardKey.delete): () => lib.pages.forgetTitle(item.id), const SingleActivator(LogicalKeyboardKey.contextMenu): () => options(context, item)},
      child: Row(children: [
        Expanded(child: Press(
          label: [item.name, where, far, at].where((s) => s.isNotEmpty).join(', '), radius: 16, onTap: () => b.done ? Go.title(context, item) : playItem(context, item), hold: () => options(context, item), lit: onLit,
          child: Padding(padding: const EdgeInsets.all(10), child: Row(children: [
            ClipRRect(borderRadius: BorderRadius.circular(8), child: SizedBox(width: poster * 2 / 3, height: poster, child: Pic(item.poster, width: poster * 2 / 3, other: ColoredBox(color: tone(item.name))))),
            const SizedBox(width: 16),
            Expanded(child: Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(item.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600)),
              if (where.isNotEmpty) Text(where, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(14, 500, Hue.soft)),
              const SizedBox(height: 3),
              Row(children: [if (b.done) ...[const Ic('check', size: 14, color: Hue.good), const SizedBox(width: 6)], Flexible(child: Text([if (far.isNotEmpty) far, at].join(', '), maxLines: 1, overflow: TextOverflow.ellipsis, style: type(13, 500, Hue.dim)))]),
              if (!b.done && b.part > 0) Padding(padding: const EdgeInsets.only(top: 7), child: SizedBox(width: 180, child: Far(b.part))),
            ])),
          ])))),
        Round('remove', 'Remove from history', () => lib.pages.forgetTitle(item.id), size: 44, inner: 16, color: const Color(0x00000000), named: true),
      ]));
  }
}
