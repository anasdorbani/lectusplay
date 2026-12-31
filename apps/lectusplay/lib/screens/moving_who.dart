import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../faces.dart';
import '../library_admin.dart';
import '../look.dart';
import '../moving.dart';
import '../parts.dart';
import 'care_parts.dart';
import 'devices.dart' show homeOf;
import 'lib_parts.dart';
import 'services.dart';
import 'sign_in.dart' show Turning;

/// "Who is who?": everybody there, and who that is here. People with the same name are matched already. True comes back when it began.
class WhoScreen extends StatefulWidget {
  const WhoScreen({super.key});
  @override
  State<WhoScreen> createState() => _WhoState();
}

class _WhoState extends State<WhoScreen> {
  late final m = Moving(homeOf(LibraryOf.read(context)));
  OldHouse? house;
  String wrong = '';
  final who = <String, Object?>{}, pictures = <String, Uint8List>{};

  @override
  void initState() { super.initState(); unawaited(_load()); }

  Future<void> _load() async {
    setState(() => wrong = '');
    final lib = LibraryOf.read(context);
    try {
      final h = await m.people(), had = h.unfinished?['people'];
      if (!mounted) return;
      final free = [for (final f in faces) if (!lib.people.any((p) => faceOf(p) == f)) f], hues = [for (final c in colors) if (!lib.people.any((p) => colorOf(p) == c)) c];
      var n = 0;
      for (final p in h.people) {
        // One that began goes on with what was chosen then.
        final c = had is Map ? had[p.id] ?? 'leave' : p.choice;
        if (c case {'new': final Map x} when had is! Map) {
          who[p.id] = {'new': {...x, 'face': (free.isEmpty ? faces : free)[n % (free.isEmpty ? faces : free).length], 'color': (hues.isEmpty ? colors : hues)[n % (hues.isEmpty ? colors : hues).length]}};
          n++;
        } else { who[p.id] = c; }
      }
      setState(() => house = h);
      for (final p in h.people) { if (p.picture) unawaited(_picture(p.id)); }
    } catch (e) { if (mounted) setState(() => wrong = careWhy(e)); }
  }

  Future<void> _picture(String id) async {
    try {
      final a = rowOf(await homeOf(LibraryOf.read(context)).request('GET', '/v1/moving/picture/$id')), b = base64Decode('${a['data']}');
      if (mounted) setState(() => pictures[id] = b);
    } catch (_) { /* its first letter stands there */ }
  }

  Future<void> _pick(OldPerson p) async {
    final lib = LibraryOf.read(context), now = who[p.id];
    final to = await panel<Object>(context, 'Who is ${p.name.isEmpty ? 'this' : p.name}?', (c) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      for (final x in lib.people) Line(null, x.name, lead: Face.of(x, size: 36), chosen: _is(now) == x.id, end: _is(now) == x.id ? const Ic('check', size: 22, color: Hue.lilac) : null, onTap: () => Navigator.pop(c, {'is': {'who': x.id}})),
      Line('plus', p.name.isEmpty ? 'Somebody new' : '${p.name}, new here', chosen: _new(now) != null, end: _new(now) != null ? const Ic('check', size: 22, color: Hue.lilac) : null, onTap: () => Navigator.pop(c, _made(p, now))),
      Line('off', 'Leave out', chosen: now == 'leave', end: now == 'leave' ? const Ic('check', size: 22, color: Hue.lilac) : null, onTap: () => Navigator.pop(c, 'leave')),
    ]));
    if (to != null && mounted) setState(() => who[p.id] = to);
  }

  Future<void> _on(OldHouse h) async {
    final began = await Navigator.of(context).push(MaterialPageRoute<bool>(builder: (_) => WhatScreen(h, {...who})));
    if (began == true && mounted) Navigator.pop(context, true);
  }

  Object _made(OldPerson p, Object? now) => _new(now) != null ? now! : {'new': {'name': p.name.isEmpty ? 'Somebody' : p.name, 'face': faces.isEmpty ? '' : faces[p.id.hashCode.abs() % faces.length], 'color': colors.isEmpty ? '' : colors[p.id.hashCode.abs() % colors.length], 'kids': false}};
  static String? _is(Object? c) => c is Map && c['is'] is Map ? '${(c['is'] as Map)['who']}' : null;
  static Map<Object?, Object?>? _new(Object? c) => c is Map ? c['new'] as Map? : null;

  /// Who that will be here: somebody, somebody new, or nobody.
  static Person? chosen(Library lib, Object? c) {
    if (_new(c) case final n?) return Person(id: 'new', name: '${n['name']}', face: '${n['face']}', color: '${n['color']}');
    final id = _is(c);
    return id == null ? null : lib.people.where((p) => p.id == id).firstOrNull;
  }

  static String _saw(OldPerson p) => [if (p.films > 0) many(p.films, 'movie'), if (p.episodes > 0) many(p.episodes, 'episode')].join(', ');

  @override
  Widget build(BuildContext context) {
    final h = house, lib = LibraryOf.of(context), big = LibPage.big(context);
    if (h == null) return LibPage('Who is who?', glow: true, [wrong.isEmpty ? const Padding(padding: EdgeInsets.only(top: 60), child: Center(child: Turning())) : Column(crossAxisAlignment: CrossAxisAlignment.start, spacing: 16, children: [Words(wrong), Pill('Try again', _load)])]);
    final any = who.values.any((c) => c != 'leave');
    return LibPage('Who is who?', glow: true, most: 780, button: primary('Go on', any ? () => _on(h) : null, height: big ? 52 : 56), [
      if (h.unfinished != null) const Padding(padding: EdgeInsets.only(bottom: 16), child: Words('It did not come to its end the last time. It goes on where it was.')),
      for (final p in h.people) _row(lib, p, big),
    ]);
  }

  Widget _row(Library lib, OldPerson p, bool big) {
    final to = chosen(lib, who[p.id]), name = p.name.isEmpty ? 'Somebody' : p.name, made = _new(who[p.id]) != null, saw = _saw(p), under = saw.isNotEmpty ? '$saw seen' : p.last.isNotEmpty ? 'Last: ${p.last}' : 'Nothing seen';
    final face = to == null ? Container(width: 44, height: 44, decoration: BoxDecoration(shape: BoxShape.circle, border: Border.all(color: Hue.line, width: 2))) : Face.of(to, size: 44);
    final said = '$name, $under. Here: ${to == null ? 'left out' : '${to.name}${made ? ', new' : ''}'}';
    return Padding(padding: const EdgeInsets.symmetric(vertical: 8), child: Row(children: [
      ExcludeSemantics(child: Container(width: 44, height: 44, clipBehavior: Clip.antiAlias, alignment: Alignment.center, decoration: const BoxDecoration(shape: BoxShape.circle, color: Color(0xFF2A2140)), child: pictures[p.id] == null ? Text(name.characters.first.toUpperCase(), style: type(16, 600, Hue.soft)) : Image.memory(pictures[p.id]!, width: 44, height: 44, fit: BoxFit.cover, errorBuilder: (_, _, _) => Text(name.characters.first.toUpperCase(), style: type(16, 600, Hue.soft))))),
      const SizedBox(width: 14),
      Expanded(child: ExcludeSemantics(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Text(name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600, careWhite, 22)), Text(under, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(14, 500, Hue.soft, 19))]))),
      const SizedBox(width: 12), const Ic('right', size: 20, color: Hue.dim), const SizedBox(width: 14),
      Press(label: said, radius: 30, onTap: () => _pick(p), child: Container(width: big ? 330 : null, constraints: const BoxConstraints(minHeight: 60), padding: const EdgeInsets.fromLTRB(8, 8, 16, 8), decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(30)), child: Row(mainAxisSize: MainAxisSize.min, children: [
        face, const SizedBox(width: 12),
        if (big) Expanded(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [Text(to?.name ?? 'Leave out', maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 600, to == null ? Hue.soft : careWhite, 21)), if (made) Text('New', style: type(13, 500, Hue.soft, 17))])),
        const Ic('down', size: 20, color: Hue.soft),
      ]))),
    ]));
  }
}

/// "What comes along": everything is ticked.
class WhatScreen extends StatefulWidget {
  const WhatScreen(this.house, this.who, {super.key});
  final OldHouse house;
  final Map<String, Object?> who;
  @override
  State<WhatScreen> createState() => _WhatState();
}

class _WhatState extends State<WhatScreen> {
  late final m = Moving(homeOf(LibraryOf.read(context)));
  late final on = {for (final k in const ['seen', 'hearts', 'lists', 'collections', 'limits']) if (widget.house.unfinished?[k] != false) k, if (widget.house.unfinished?['hand'] == true) 'hand', 'folders'};
  (int, int, int)? amounts;
  bool busy = false;

  /// Those Home sees and does not have yet, those it has, and those it cannot see.
  late final add = [for (final f in widget.house.folders) if (f.have.isEmpty && f.there && f.kind != null) f], have = [for (final f in widget.house.folders) if (f.have.isNotEmpty) f], not = [for (final f in widget.house.folders) if (f.have.isEmpty && !(f.there && f.kind != null)) f];

  @override
  void initState() {
    super.initState();
    unawaited(m.amounts().then((a) { if (mounted) setState(() => amounts = a); }, onError: (_) {}));
  }

  Future<void> _start() async {
    setState(() => busy = true);
    final a = adminOf(context);
    try {
      if (on.contains('folders')) {
        final had = {for (final f in (await a.now()).folders) f.path};
        for (final f in add) { for (final (i, p) in f.paths.indexed) { if (!had.contains(p)) await a.add(i == 0 ? f.name : '${f.name} ${i + 1}', p, f.kind!); } }
      }
      await m.start({
        'people': widget.who, for (final k in const ['seen', 'hearts', 'lists', 'collections', 'limits', 'hand']) k: on.contains(k), 'stars': widget.house.unfinished?['stars'] == true,
        'folders': {...rowOf(widget.house.unfinished?['folders']), for (final f in have) f.id: f.have},
      });
      if (mounted) Navigator.pop(context, true);
    } catch (e) { if (mounted) { say(context, careWhy(e)); setState(() => busy = false); } }
  }

  @override
  Widget build(BuildContext context) {
    final h = widget.house, going = {for (final e in widget.who.entries) if (e.value != 'leave') e.key}, films = h.people.where((p) => going.contains(p.id)).fold(0, (a, p) => a + p.films), parts = h.people.where((p) => going.contains(p.id)).fold(0, (a, p) => a + p.episodes), a = amounts, big = LibPage.big(context);
    String names(List<OldFolder> l) => l.map((f) => '“${f.name}”').join(', ');
    Widget row(String icon, String what, String name, String under) => Semantics(checked: on.contains(what), child: Two(Ic(icon, color: Hue.soft), name, under, end: Tick(on.contains(what)), onTap: busy ? null : () => setState(() => on.contains(what) ? on.remove(what) : on.add(what))));
    final folders = [if (have.isNotEmpty) '${have.length} ${have.length == 1 ? 'is' : 'are'} here already', if (add.isNotEmpty) '${names(add)} ${add.length == 1 ? 'is' : 'are'} added', if (not.isNotEmpty) 'Home cannot see ${names(not)}'].join('. ');
    return LibPage('What comes along', glow: true, most: 720, button: busy ? SizedBox(height: big ? 52 : 56, width: 120, child: const Center(child: Turning())) : primary('Bring it all', on.isEmpty ? null : _start, height: big ? 52 : 56), [
      row('clock', 'seen', 'What everybody saw', [if (films > 0) many(films, 'movie'), if (parts > 0) many(parts, 'episode')].join(' and ')),
      if (a == null || a.$1 > 0) row('heart', 'hearts', 'Favourites, into My list', a == null ? '' : many(a.$1, 'title')),
      if (a == null || a.$2 > 0) row('list', 'lists', 'Playlists', a == null ? '' : thousands(a.$2)),
      if (a == null || a.$3 > 0) row('layers', 'collections', 'Collections', a == null ? '' : thousands(a.$3)),
      row('lock', 'limits', 'Limits of children', 'For whoever has none here yet'),
      row('pencil', 'hand', 'What was changed by hand', 'Names and stories'),
      if (add.isNotEmpty || have.isNotEmpty) row('folder', 'folders', 'Folders', '$folders.') else if (not.isNotEmpty) Two(const Ic('folder', color: Hue.soft), 'Folders', '$folders. Add them in Library when they are there.'),
      if (h.cannot.isNotEmpty) ...[const Over('What cannot come', above: 22), for (final c in h.cannot) Padding(padding: const EdgeInsets.only(bottom: 8), child: Words(c))],
    ]);
  }
}
