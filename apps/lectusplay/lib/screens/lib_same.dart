import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../library_admin.dart';
import '../look.dart';
import '../parts.dart';
import 'care_guests.dart' show sharedOf;
import 'care_parts.dart';
import 'lib_parts.dart';
import 'services.dart';
import 'sign_in.dart' show Entry, Turning;

/// "Which are the same?": several entries become one title. True when it was done.
Future<bool> joinWith(BuildContext context, Item item, String id) async => await panel<bool>(context, 'Which are the same?', (_) => _Join(item, id)) ?? false;

class _Join extends StatefulWidget {
  const _Join(this.item, this.id);
  final Item item;
  final String id;
  @override
  State<_Join> createState() => _JoinState();
}

class _JoinState extends State<_Join> {
  late final words = TextEditingController(text: widget.item.name);
  /// What was found, by the numbers of Home, and what is ticked.
  Map<String, Item> all = const {};
  final on = <String, Item>{};
  Timer? soon;
  int asked = 0;
  bool busy = false, looking = false;

  @override
  void initState() { super.initState(); unawaited(_look()); }
  @override
  void dispose() { soon?.cancel(); words.dispose(); super.dispose(); }

  Future<void> _look() async {
    final n = ++asked, lib = LibraryOf.read(context), w = words.text.trim();
    if (w.isEmpty) { setState(() => all = const {}); return; }
    setState(() => looking = true);
    Found? f;
    try { f = await lib.find(w); } catch (_) {}
    if (!mounted || n != asked) return;
    final l = f == null ? const <Item>[] : widget.item.kind == Kind.show ? f.shows : f.movies;
    setState(() { looking = false; all = {for (final x in l) if (sharedOf(lib, x) case final id? when id != widget.id) id: x}; });
  }

  Future<void> _join() async {
    setState(() => busy = true);
    final ok = await doing(context, adminOf(context).join([widget.id, ...on.keys]), done: 'They are one title now');
    if (!mounted) return;
    ok ? Navigator.pop(context, true) : setState(() => busy = false);
  }

  Widget _row(Item x, bool on, VoidCallback? tap) => Semantics(checked: on, child: Two(ClipRRect(borderRadius: BorderRadius.circular(6), child: SizedBox(width: 40, height: 60, child: Pic(x.poster, width: 40, other: const ColoredBox(color: Color(0xFF221B2E))))), x.name, [if (x.year != null) '${x.year}', if (x.versions.length == 1 && x.versions.first.name.isNotEmpty) x.versions.first.name].join(', '), end: Tick(on), onTap: tap));

  @override
  Widget build(BuildContext context) => Padding(padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(context).bottom), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    Entry('Name', words, named: false, last: true, button: const Padding(padding: EdgeInsets.only(right: 14), child: Ic('search', size: 22, color: Hue.soft)), onDone: _look, onChanged: (_) { soon?.cancel(); soon = Timer(const Duration(milliseconds: 500), _look); }),
    const SizedBox(height: 12),
    _row(widget.item, true, null),
    for (final e in {...on, ...all}.entries.take(8 + on.length)) _row(e.value, on.containsKey(e.key), () => setState(() => on.containsKey(e.key) ? on.remove(e.key) : on[e.key] = e.value)),
    if (looking && all.isEmpty) const Padding(padding: EdgeInsets.all(16), child: Center(child: Turning())) else if (all.isEmpty && on.isEmpty) const Padding(padding: EdgeInsets.symmetric(vertical: 14), child: Words('Nothing else is called like that.', dim: true)),
    const SizedBox(height: 18),
    busy ? const SizedBox(height: 56, child: Center(child: Turning())) : primary(on.isEmpty ? 'Join' : 'Join ${on.length + 1} titles', on.isEmpty ? null : _join),
  ]));
}

/// "Which does not belong here?": the ticked files get a title of their own. True when it was done.
Future<bool> takeApart(BuildContext context, Known title) async => await panel<bool>(context, 'Which does not belong here?', (_) => _Part(title)) ?? false;

class _Part extends StatefulWidget {
  const _Part(this.title);
  final Known title;
  @override
  State<_Part> createState() => _PartState();
}

class _PartState extends State<_Part> {
  final on = <String>{};
  bool busy = false;

  Future<void> _part() async {
    setState(() => busy = true);
    final ok = await doing(context, adminOf(context).part(widget.title.id, on.toList()), done: on.length == 1 ? 'It has its own title now' : 'They have titles of their own now');
    if (!mounted) return;
    ok ? Navigator.pop(context, true) : setState(() => busy = false);
  }

  @override
  Widget build(BuildContext context) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    for (final f in widget.title.files) Semantics(checked: on.contains(f.id), child: Two(const Ic('film', color: Hue.soft), [f.edition, f.label].where((x) => x.isNotEmpty).firstOrNull ?? f.name, [if (f.edition.isNotEmpty || f.label.isNotEmpty) f.name, if (f.size > 0) bytesWords(f.size)].join(', '), end: Tick(on.contains(f.id)), onTap: () => setState(() => on.contains(f.id) ? on.remove(f.id) : on.add(f.id)))),
    const SizedBox(height: 18),
    // One has to stay, or nothing leaves.
    busy ? const SizedBox(height: 56, child: Center(child: Turning())) : primary(on.length > 1 ? 'Give them their own titles' : 'Give it its own title', on.isEmpty || on.length == widget.title.files.length ? null : _part),
  ]);
}
