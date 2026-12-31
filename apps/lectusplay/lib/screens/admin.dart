import 'package:material_ui/material_ui.dart';

import '../care.dart';
import '../data.dart';
import '../faces.dart';
import '../go.dart';
import '../limits.dart';
import '../look.dart';
import '../parts.dart';
import '../people.dart' show People;
import '../setup.dart';
import '../shell.dart';
import '../strip.dart';
import 'care_guests.dart';
import 'care_parts.dart' show Further, askFirst, careWhy;
import 'lib_parts.dart' show many;
import 'devices.dart' show homeOf;
import 'kinds.dart';
import 'login.dart' show LoginNames;
import 'people.dart' show PersonEdit;
import 'pin.dart';
import 'services.dart';
import 'sign_in.dart' show Entry, Turning;
import 'time_up.dart' show askAdmin;

/// What only the admin has: everybody who watches here, and what each of them may see. The rules are in lib/limits.dart.

const _white = Color(0xFFFFFFFF), _clear = Color(0x00000000);

/// A row of these pages: a picture, a name with a line under it or a value at the right, and something at the end.
class _Row extends StatelessWidget {
  const _Row(this.pic, this.name, {this.value = '', this.under = '', this.end, this.on = false, this.high = 64, this.onTap, this.said, this.checked});
  final Widget pic;
  final String name, value, under;
  final Widget? end;
  final bool on;
  final bool? checked;
  final double high;
  final String? said;
  final VoidCallback? onTap;
  @override
  Widget build(BuildContext context) => Semantics(checked: checked, child: Press(label: said ?? [name, value, under].where((s) => s.isNotEmpty).join(', '), chosen: on ? true : null, radius: 16, onTap: onTap, child: Container(
    constraints: BoxConstraints(minHeight: high), padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 4), decoration: BoxDecoration(color: on ? Hue.here : _clear, borderRadius: BorderRadius.circular(16)),
    child: Row(children: [
      pic, const SizedBox(width: 16),
      Expanded(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, spacing: 2, children: [
        Text(name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(17, 600, _white, 22)),
        if (under.isNotEmpty) Text(under, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 500, on ? const Color(0xFFE4DAF8) : Hue.soft, 20)),
      ])),
      if (value.isNotEmpty) Padding(padding: const EdgeInsets.only(left: 14), child: ConstrainedBox(constraints: BoxConstraints(maxWidth: Room.of(context) == Room.phone ? 170 : 320), child: Text(value, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15.5, 500, Hue.soft)))),
      if (end != null) Padding(padding: const EdgeInsets.only(left: 14), child: end),
    ]))));
}

class _Switch extends StatelessWidget {
  const _Switch(this.on);
  final bool on;
  @override
  Widget build(BuildContext context) => AnimatedContainer(duration: const Duration(milliseconds: 160), curve: Curves.easeOut, width: 48, height: 29, padding: const EdgeInsets.all(3), alignment: on ? Alignment.centerRight : Alignment.centerLeft,
    decoration: BoxDecoration(color: on ? Hue.purple : const Color(0x33FFFFFF), borderRadius: BorderRadius.circular(15)), child: Container(width: 23, height: 23, decoration: BoxDecoration(color: on ? Hue.on : _white, shape: BoxShape.circle)));
}

class _Tick extends StatelessWidget {
  const _Tick(this.on);
  final bool on;
  @override
  Widget build(BuildContext context) => Container(width: 26, height: 26, alignment: Alignment.center, decoration: BoxDecoration(shape: BoxShape.circle, color: on ? Hue.purple : null, border: on ? null : Border.all(color: const Color(0xFF5A5068), width: 2)), child: on ? const Ic('check', size: 16, color: Hue.on) : null);
}

Widget _icon(String name) => name != 'record' ? Ic(name, size: 24, color: Hue.soft)
  : Container(width: 24, height: 24, alignment: Alignment.center, child: Container(width: 20, height: 20, alignment: Alignment.center, decoration: BoxDecoration(shape: BoxShape.circle, border: Border.all(color: Hue.soft, width: 2)), child: Container(width: 8, height: 8, decoration: const BoxDecoration(shape: BoxShape.circle, color: Hue.soft))));

/// Without a PIN everybody comes in as the admin, so the first limit asks for one.
Future<void> _set(BuildContext context, String who, Limit Function(Limit) to) async {
  final lib = LibraryOf.read(context) as Limits;
  if (!lib.hasPin && !await makePin(context)) return;
  lib.setLimit(who, to(lib.limitOf(who)));
}

/// The same for pages elsewhere.
Future<void> changeLimit(BuildContext context, String who, Limit Function(Limit) to) => _set(context, who, to);

/// Everybody, and Add: to stand inside Settings, or beside a person.
class PeopleList extends StatelessWidget {
  const PeopleList({super.key, this.chosen, this.onTap});
  final String? chosen;
  final ValueChanged<String>? onTap;
  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context) as Limits, all = lib.people;
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: 4, children: [
      for (final p in all) _Row(Face.of(p, size: 46), p.name, under: lib.noteOf(p), high: 70, on: p.id == chosen, onTap: () => onTap == null ? Go.to(context, PeopleScreen(who: p.id)) : onTap!(p.id)),
      if (all.length < People.most) _Row(Container(width: 46, height: 46, alignment: Alignment.center, decoration: BoxDecoration(shape: BoxShape.circle, border: Border.all(color: Hue.line, width: 2)), child: const Ic('plus', size: 20)), 'Add', high: 70, onTap: () => Go.to(context, const PersonEdit(null))),
    ]);
  }
}

/// Everybody by their faces, for Settings: five in a row, three on phones. One opens beside the subjects, or as a page.
class PeopleGrid extends StatelessWidget {
  const PeopleGrid({super.key});

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context) as Limits;
    return LayoutBuilder(builder: (context, box) {
      final n = box.maxWidth < 560 ? 3 : 5, w = (box.maxWidth - 16) / n, big = (w * .7).clamp(64, 104).toDouble();
      Widget one(String label, Widget face, String name, String note, bool admin, VoidCallback onTap) => SizedBox(width: w, child: Press(label: label, onTap: onTap, radius: 18, child: Padding(padding: const EdgeInsets.symmetric(vertical: 12, horizontal: 6), child: Column(children: [
        face, const SizedBox(height: 11), Text(name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600, _white, 23)),
        if (note.isNotEmpty) Text(note, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(14.5, 500, admin ? Hue.lilac : Hue.soft, 20))]))));
      return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Padding(padding: const EdgeInsets.symmetric(horizontal: 8), child: Wrap(runSpacing: 10, children: [
          for (final p in lib.people) one([p.name, if (p.id == lib.me.id) 'you', lib.noteOf(p)].where((s) => s.isNotEmpty).join(', '), Face.of(p, size: big), p.name, p.id == lib.me.id ? 'You' : lib.noteOf(p) == 'Everything' ? '' : lib.noteOf(p), p.admin && p.id != lib.me.id, () => Further.here(context) ? Further.to(context, '', PersonPane(p.id)) : Go.to(context, PeopleScreen(who: p.id))),
          if (lib.people.length < People.most) one('Add', Container(width: big, height: big, alignment: Alignment.center, decoration: const BoxDecoration(shape: BoxShape.circle, color: Color(0xFF131313)), child: const Ic('plus', size: 30)), 'Add', '', false, () => Go.to(context, const PersonEdit(null))),
        ])),
        if (mayCare(lib, homeOf(lib))) Padding(padding: const EdgeInsets.only(top: 22), child: _Row(_icon('link'), 'Links for guests', high: 60, end: const Ic('right', size: 20, color: Hue.dim), onTap: () => Further.to(context, 'Links for guests', const GuestsPane()))),
      ]);
    });
  }
}

/// One of them inside Settings.
class PersonPane extends StatelessWidget {
  const PersonPane(this.who, {super.key});
  final String who;
  @override
  Widget build(BuildContext context) {
    final p = LibraryOf.of(context).people.where((p) => p.id == who).firstOrNull;
    return p == null ? const SizedBox.shrink() : _Person(p, onGone: () => Further.back(context));
  }
}

/// Everybody at the left and the chosen one beside them; on phones and upright tablets only that one.
class PeopleScreen extends StatefulWidget {
  const PeopleScreen({super.key, this.who});
  final String? who;
  @override
  State<PeopleScreen> createState() => _PeopleState();
}

class _PeopleState extends State<PeopleScreen> {
  late String? who = widget.who;
  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), room = Room.of(context), pad = MediaQuery.paddingOf(context), p = lib.people.where((p) => p.id == who).firstOrNull ?? lib.people.first, desk = room == Room.desk;
    if (room == Room.phone || !room.aside(MediaQuery.sizeOf(context))) return Scaffold(body: _Person(p, alone: true));
    return Scaffold(body: Beside(here: 'gear', child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
      SizedBox(width: pad.left + 90 + (desk ? 380 : 310), child: SingleChildScrollView(padding: EdgeInsets.fromLTRB(pad.left + 90, pad.top + 40, 0, pad.bottom + 28), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Padding(padding: const EdgeInsets.only(left: 14, bottom: 30), child: Semantics(header: true, child: Text('People', style: type(34, 700, _white, 46, -.5)))),
        PeopleList(chosen: p.id, onTap: (id) => setState(() => who = id)),
      ]))),
      SizedBox(width: desk ? 90 : 34),
      Expanded(child: SingleChildScrollView(key: ValueKey(p.id), padding: EdgeInsets.fromLTRB(0, pad.top + 100, pad.right + (desk ? 90 : 28), pad.bottom + 28), child: Align(alignment: Alignment.topLeft, child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 760), child: _Person(p))))),
    ])));
  }
}

/// All groups of the services that are on, by service. Asked once, and again when the services change.
mixin _Groups<T extends StatefulWidget> on State<T> {
  Map<int, List<Sort>>? groups;
  String _for = '';
  void load(Library lib) {
    final on = [for (final s in lib.services) if (s.on) s.id], now = on.join(',');
    if (now == _for) return;
    _for = now;
    Future.wait([for (final id in on) (lib as Setup).sorts(id).catchError((_) => const <Sort>[])]).then((l) { if (mounted && _for == now) setState(() => groups = {for (final (i, id) in on.indexed) id: l[i]}); });
  }

  /// Those the admin has, of the services this person has.
  List<Sort> seen(Limits lib, Limit l) => [for (final e in (groups ?? const <int, List<Sort>>{}).entries) if (l.uses(lib.sidOf(e.key))) for (final s in e.value) if (!s.adult && !(lib as Setup).leftOut.contains(s.key)) s];
}

class _Person extends StatefulWidget {
  const _Person(this.person, {this.alone = false, this.onGone});
  final Person person;
  final VoidCallback? onGone;
  final bool alone;
  @override
  State<_Person> createState() => _PersonState();
}

class _PersonState extends State<_Person> with _Groups, LoginNames {
  Person get p => widget.person;
  @override
  void initState() { super.initState(); loadLogins(); }

  /// With a home: how this person signs in there. The admin says so again before the login of somebody else changes.
  List<Widget> _signs(Limits lib) => [if (signs case final l?) _Row(_icon('key'), 'Password', high: 67, value: l[p.id] == null ? 'Not set' : 'Set', onTap: () async { if ((p.id == lib.me.id || await askAdmin(context)) && mounted) await editLogin(p); })];

  void _as() {
    (LibraryOf.read(context) as Limits).see(p.id);
    Shell.to(context, 0);
  }

  Future<void> _remove() async {
    final lib = LibraryOf.read(context);
    if (!await sure(context, 'Remove ${p.name}?', 'Their list, history and favourites are deleted too.', 'Remove') || !mounted) return;
    lib.removePerson(p.id);
    if (widget.onGone case final f?) { f(); } else if (widget.alone) { Navigator.of(context).maybePop(); }
  }

  void _edit() => Go.to(context, PersonEdit(p));

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context) as Limits;
    load(lib);
    final rows = Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: 4, children: p.admin ? _admin(lib) : _rows(lib));
    if (widget.alone) {
      return SafeArea(bottom: false, child: SingleChildScrollView(padding: EdgeInsets.fromLTRB(4, Room.of(context).big ? 20 : 0, 4, 28 + MediaQuery.paddingOf(context).bottom), child: Center(child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 640), child: Column(children: [
        Padding(padding: const EdgeInsets.symmetric(horizontal: 16), child: Row(spacing: 10, children: [Round('left', 'Back', () => Go.back(context)), const Spacer(), if (!p.admin) Round('eye', 'See it as ${p.name}', _as), if (!p.admin) Round('trash', 'Remove ${p.name}', _remove) else Round('pencil', 'Name and picture', _edit)])),
        const SizedBox(height: 14),
        // On a phone the picture itself is the way to change it.
        Press(label: 'Name and picture of ${p.name}', radius: 60, onTap: _edit, child: Column(children: [Face.of(p, size: 112), const SizedBox(height: 12), Text(p.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(32, 700, _white, 43, -.4))])),
        const SizedBox(height: 16), rows,
      ])))));
    }
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Padding(padding: const EdgeInsets.fromLTRB(16, 4, 16, 17), child: Row(children: [
        Face.of(p, size: 88), const SizedBox(width: 21),
        Expanded(child: Semantics(header: true, child: Text(p.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(34, 700, _white, 46, -.4)))),
        if (!p.admin) Round('eye', 'See it as ${p.name}', _as, size: 48), const SizedBox(width: 21), Round('pencil', 'Name and picture', _edit, size: 48),
        if (!p.admin) ...[const SizedBox(width: 21), Round('trash', 'Remove ${p.name}', _remove, size: 48)],
      ])), rows,
    ]);
  }

  // ---- what a person may

  List<Widget> _rows(Limits lib) {
    final l = lib.limitOf(p.id), mine = seen(lib, l), ok = mine.where((s) => l.allows(lib.sidOf(s.service), s)).length;
    Widget turn(String icon, String name, bool on, String field) => _Row(_icon(icon), name, high: 67, said: '$name, ${on ? 'on' : 'off'}', end: _Switch(on), onTap: () => _set(context, p.id, (l) => l.but(field, on ? false : null)));
    return [
      _Row(_icon('server'), 'TV services', high: 67, value: lib.servicesWords(l), onTap: _services),
      _Row(_icon('list'), 'What ${p.name} sees', high: 67, value: groups == null ? '' : l.groups.isEmpty ? 'All' : '$ok of ${mine.length} groups', onTap: () => Go.to(context, SeesScreen(p.id))),
      _Row(_icon('user'), 'Age', high: 67, value: lib.ageWords(l.age), onTap: _age),
      _Row(_icon('timer'), 'Time', high: 67, value: lib.timeWords(l).isEmpty ? 'No limit' : lib.timeWords(l), onTap: _time),
      _Row(_icon('padlock'), 'PIN to come in', high: 67, value: lib.pinOf(p.id) ? 'On' : 'Off', onTap: _pin),
      ..._signs(lib),
      turn('record', 'Recording', l.record, 'record'),
      turn('gear', 'May change settings', l.settings, 'settings'),
      if (!p.kids) ...mayCare(lib, homeOf(lib)) ? [_right()] : [_Row(_icon('key'), 'Make admin', high: 67, onTap: _handOver)],
    ];
  }

  List<Widget> _admin(Limits lib) {
    final asks = lib.choice('askwho', 'true') == 'true', adult = lib.choice('adult', 'false') == 'true';
    return [
      _Row(_icon('padlock'), 'PIN', high: 67, value: lib.hasPin ? 'On' : 'Off', onTap: _pin),
      ..._signs(lib),
      if (p.id != lib.me.id && mayCare(lib, homeOf(lib))) _right(),
      if (p.id == lib.me.id && lib.people.length > 1) _Row(_icon('users'), 'Ask who’s watching at the start', high: 67, said: 'Ask who’s watching at the start, ${asks ? 'on' : 'off'}', end: _Switch(asks), onTap: () => lib.choose('askwho', '${!asks}')),
      if (p.id == lib.me.id) _Row(_icon('eye_off'), 'Adult titles', high: 67, value: adult ? 'After the PIN' : 'Hidden', said: 'Adult titles, ${adult ? 'on' : 'off'}', end: _Switch(adult), onTap: () async {
        if (!adult && !await (lib.hasPin ? askPin(context) : makePin(context))) return;
        lib.choose('adult', '${!adult}');
      }),
    ];
  }

  /// At a Home several people can be admin. Home itself keeps the last one.
  Widget _right() => _Row(_icon('users'), 'Admin', high: 67, value: 'May change everything here', said: 'Admin, may change everything here, ${p.admin ? 'on' : 'off'}', end: _Switch(p.admin), onTap: _busy ? null : () async {
    final lib = LibraryOf.read(context) as Limits;
    if (!await askFirst(context, p.admin ? 'Take the right from ${p.name}?' : 'Make ${p.name} an admin, too?', p.admin ? '${p.name} keeps everything of their own, and changes nothing here any more.' : '${p.name} may then change services, people and Home itself, like you.${lib.pinOf(p.id) ? '' : ' Without a PIN anybody here can come in as ${p.name}.'}', p.admin ? 'Take it' : 'Make admin') || !mounted || !await _again(lib) || !mounted) return;
    setState(() => _busy = true);
    try { await Care(homeOf(lib)).setAdmin(p.id, !p.admin); } catch (e) { if (mounted) say(context, careWhy(e)); }
    if (mounted) setState(() => _busy = false);
  });
  bool _busy = false;

  /// The PIN is changed only by who knows the admin's, also when that was typed a while ago.
  Future<bool> _again(Limits lib) async => !lib.hasPin || (await Navigator.of(context, rootNavigator: true).push(MaterialPageRoute<bool>(builder: (_) => PinPage(check: lib.unlock))) ?? false);
  Future<void> _new(Limits lib) async { await Navigator.of(context, rootNavigator: true).push(MaterialPageRoute<bool>(builder: (_) => PinPage(keep: (d) => lib.setPinOf(p.id, d)))); }
  Future<void> _pin() async {
    final lib = LibraryOf.read(context) as Limits;
    if (!lib.pinOf(p.id)) return _new(lib);
    final v = await panel<int>(context, 'PIN', (c) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Line('lock', 'Change it', onTap: () => Navigator.pop(c, 0)), Line('trash', 'Remove it', value: p.admin ? 'Also hides adult titles' : '', onTap: () => Navigator.pop(c, 1))]));
    if (v == null || !mounted || p.admin && !await _again(lib) || !mounted) return;
    if (v == 0) return _new(lib);
    lib.setPinOf(p.id, null);
    if (p.admin) lib.choose('adult', 'false');
  }

  Future<void> _handOver() async {
    final lib = LibraryOf.read(context) as Limits;
    if (!await sure(context, 'Make ${p.name} the admin?', 'Only they manage services, devices and people then.', 'Make admin') || !mounted || !await _again(lib) || !mounted) return;
    // From now on this page is no longer for who watches here.
    Navigator.of(context, rootNavigator: true).popUntil((r) => r.isFirst);
    lib.handOver(p.id);
  }

  void _services() => panel<void>(context, 'TV services', (c) {
    final lib = LibraryOf.of(c) as Limits, l = lib.limitOf(p.id), all = [for (final s in lib.services) lib.sidOf(s.id)];
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      for (final s in lib.services) if (lib.sidOf(s.id) case final sid) Line(s.icon, s.name, said: '${s.name}, ${l.uses(sid) ? 'on' : 'off'}', end: _Switch(l.uses(sid)), onTap: () => _set(c, p.id, (l) => useService(l, all, sid, !l.uses(sid)))),
      if (lib.services.isEmpty) Text('Add one first.', style: type(16, 500, Hue.soft)),
    ]);
  });

  void _age() {
    final unknown = (LibraryOf.read(context) as Limits).unknownAges();
    panel<void>(context, 'Age', (c) {
      final lib = LibraryOf.of(c) as Limits, l = lib.limitOf(p.id);
      return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        for (final a in [null, ...Limit.ages]) Line(null, lib.ageWords(a), chosen: a == l.age, end: a == l.age ? const Ic('check', size: 22, color: Hue.lilac) : null, onTap: () => _set(c, p.id, (l) => l.but('age', a))),
        if (l.age != null) ...[
          const Rule(8, 8),
          FutureBuilder(future: unknown, builder: (c, n) => Line(null, 'Titles of unknown age', value: n.data == null ? '' : '${thousands(n.data!.$1)} of ${thousands(n.data!.$2)}', said: 'Titles of unknown age, ${l.unrated ? 'shown' : 'hidden'}', end: _Switch(l.unrated), onTap: () => _set(c, p.id, (l) => l.but('unrated', l.unrated ? false : null)))),
        ],
      ]);
    });
  }

  void _time() => panel<void>(context, 'Time', (c) {
    final lib = LibraryOf.of(c) as Limits, l = lib.limitOf(p.id), today = lib.watchedToday(p.id).inMinutes;
    Widget head(String s) => Padding(padding: const EdgeInsets.only(top: 14, bottom: 12), child: Text(s, style: type(16, 600, Hue.soft)));
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      head('A day'),
      Wrap(spacing: 8, runSpacing: 8, children: [for (final m in const [null, 30, 60, 90, 120, 180, 240]) Pill(m == null ? 'No limit' : spell(m), () => _set(c, p.id, (l) => l.but('minutes', m)), on: m == l.minutes)]),
      head('Until'),
      Wrap(spacing: 8, runSpacing: 8, children: [for (final u in const [null, '18:00', '19:00', '19:30', '20:00', '20:30', '21:00', '22:00', '23:00']) Pill(u ?? 'No limit', () => _set(c, p.id, (l) => l.but('until', u)), on: u == l.until)]),
      const SizedBox(height: 10),
      Line('clock', 'Watched today', value: spell(today)),
    ]);
  });
}

/// All of them again is no limit: then later ones are there, too.
Limit useService(Limit l, List<String> all, String sid, bool on) {
  final now = [for (final s in all) if (s == sid ? on : l.uses(s)) s];
  return l.but('services', now.length == all.length ? null : now);
}

/// One tick for each group of channels, movies and shows.
class SeesScreen extends StatefulWidget {
  const SeesScreen(this.who, {super.key});
  final String who;
  @override
  State<SeesScreen> createState() => _SeesState();
}

class _SeesState extends State<SeesScreen> with _Groups {
  final find = TextEditingController();
  String words = '';
  int? chosen;
  @override
  void dispose() { find.dispose(); super.dispose(); }

  void _allow(Limits lib, Iterable<Sort> of, bool on) => _set(context, widget.who, (l) {
    final by = <(int, int), List<Sort>>{};
    for (final s in of) { (by[(s.service, s.kind)] ??= []).add(s); }
    for (final MapEntry(key: (service, kind), value: list) in by.entries) {
      final sid = lib.sidOf(service), r = l.rule(sid, kind), only = r?.only ?? false, ids = {...?r?.ids};
      for (final s in list) { on == only ? ids.add(s.id) : ids.remove(s.id); }
      l = l.withRule(sid, kind, only, ids);
    }
    return l;
  });

  /// The same groups stay; only what comes later changes.
  void _later(Limits lib, bool show) => _set(context, widget.who, (l) {
    for (final MapEntry(key: service, value: list) in groups!.entries) {
      final sid = lib.sidOf(service);
      if (!l.uses(sid)) continue;
      for (var kind = 0; kind < 3; kind++) {
        final r = l.rule(sid, kind);
        if ((r?.only ?? false) != show) continue;
        l = l.withRule(sid, kind, !show, [for (final s in list) if (s.kind == kind && (r == null || r.ids.contains(s.id) == r.only) != show) s.id]);
      }
    }
    return l;
  });

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context) as Limits, p = lib.people.where((p) => p.id == widget.who).firstOrNull;
    load(lib);
    if (p == null) return const Scaffold(body: SizedBox.expand());
    final room = Room.of(context), size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), phone = room == Room.phone, side = !phone && room.aside(size), desk = room == Room.desk;
    final l = lib.limitOf(p.id), all = seen(lib, l), kinds = {for (final s in all) s.kind}.toList()..sort(), kind = kinds.contains(chosen) ? chosen! : kinds.contains(1) && chosen == null && !kinds.contains(0) ? 1 : kinds.firstOrNull ?? 0;
    final here = [for (final s in all) if (s.kind == kind) s], list = words.isEmpty ? here : [for (final s in here) if (s.name.toLowerCase().contains(words)) s], long = here.length > 14, many = {for (final s in all) s.service}.length > 1;
    final cols = size.width - (side ? 200 : 40) >= 720 ? 2 : 1, left = side ? 90.0 + pad.left : 4.0 + pad.left, right = side ? (desk ? 90.0 : 28.0) + pad.right : 4.0 + pad.right;
    final only = [for (final id in {for (final s in all) s.service}) for (var k = 0; k < 3; k++) l.rule(lib.sidOf(id), k)?.only ?? false], show = !only.contains(true);
    Widget chip(int k) { final on = k == kind; return Press(label: const ['Channels', 'Movies', 'Shows'][k], chosen: on, radius: 22, onTap: () => setState(() => chosen = k), child: Container(height: 44, padding: const EdgeInsets.symmetric(horizontal: 18), decoration: BoxDecoration(color: on ? _white : Hue.glass, borderRadius: BorderRadius.circular(22)), child: Center(widthFactor: 1, child: Text(const ['Channels', 'Movies', 'Shows'][k], maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 600, on ? const Color(0xFF000000) : _white))))); }
    Widget tick(Sort s) {
      final on = l.allows(lib.sidOf(s.service), s);
      return _Row(_Tick(on), s.name, high: 58, checked: on, value: thousands(s.count), under: many ? lib.services.firstWhere((x) => x.id == s.service).name : '', onTap: () => _allow(lib, [s], !on));
    }
    final chips = Row(mainAxisSize: MainAxisSize.min, spacing: 8, children: [for (final k in kinds) Flexible(child: chip(k))]);
    // Groups for adults are not in the list, as the PIN guards them, but none is none.
    final whole = [...list, if (words.isEmpty) for (final e in (groups ?? const <int, List<Sort>>{}).entries) if (l.uses(lib.sidOf(e.key))) for (final s in e.value) if (s.adult && s.kind == kind) s];
    final both = [Pill('All', () => _allow(lib, whole, true)), Pill('None', () => _allow(lib, whole, false))];
    final search = Entry('Search', find, named: false, button: const Padding(padding: EdgeInsets.only(right: 12), child: Ic('search', size: 22, color: Hue.soft)), onChanged: (v) => setState(() => words = v.trim().toLowerCase()));
    final later = groups == null || all.isEmpty ? null : _Row(_icon('plus'), 'New groups', under: show ? 'Shown at once' : 'Hidden until you allow them', high: 66, said: 'New groups, ${show ? 'on' : 'off'}', end: _Switch(show), onTap: () => _later(lib, !show));
    final title = Semantics(header: true, child: Text('What ${p.name} sees', maxLines: 2, overflow: TextOverflow.ellipsis, style: type(side ? 34 : 30, 700, _white, side ? 46 : 40, -.5))), rows = (list.length / cols).ceil(), low = long || cols == 1;
    final page = Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Expanded(child: CustomScrollView(slivers: [
        SliverPadding(padding: EdgeInsets.fromLTRB(left, pad.top + (side ? 36 : phone ? 0 : 20), right, 0), sliver: SliverList.list(children: [
          if (side) Padding(padding: const EdgeInsets.fromLTRB(14, 0, 0, 28), child: Row(children: [Expanded(child: title), Face.of(p, size: 63)]))
          else ...[Padding(padding: const EdgeInsets.symmetric(horizontal: 16), child: Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, children: [Round('left', 'Back', () => Go.back(context)), Face.of(p, size: 44)])), Padding(padding: const EdgeInsets.fromLTRB(16, 14, 16, 18), child: title)],
          if (groups == null) const Padding(padding: EdgeInsets.only(top: 40), child: Center(child: Turning()))
          else if (all.isEmpty) Padding(padding: const EdgeInsets.all(16), child: Text('There are no groups.', style: type(16, 500, Hue.soft)))
          else ...[
            if (long && cols == 2) Padding(padding: EdgeInsets.only(left: side ? 0 : 16, right: 16, bottom: 16), child: Row(spacing: 8, children: [chips, const SizedBox(width: 12), Expanded(child: search), ...both]))
            else Padding(padding: EdgeInsets.only(left: side ? 0 : 16, right: 16, bottom: 16), child: Align(alignment: Alignment.centerLeft, child: chips)),
            if (long && cols == 1) Padding(padding: const EdgeInsets.fromLTRB(16, 0, 16, 10), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: 10, children: [search, Row(spacing: 8, children: both)])),
          ],
        ])),
        // There can be thousands.
        SliverPadding(padding: EdgeInsets.fromLTRB(left, 0, right, 16), sliver: SliverList.builder(itemCount: rows, itemBuilder: (_, y) => cols == 1 ? tick(list[y]) : Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Expanded(child: tick(list[y * 2])), const SizedBox(width: 24), Expanded(child: y * 2 + 1 < list.length ? tick(list[y * 2 + 1]) : const SizedBox())]))),
        if (!low && later != null) SliverPadding(padding: EdgeInsets.fromLTRB(left, 4, right, 28 + pad.bottom), sliver: SliverToBoxAdapter(child: later)),
      ])),
      if (low && later != null) Container(padding: EdgeInsets.fromLTRB(left, 10, right, pad.bottom > 0 ? pad.bottom : 10), decoration: const BoxDecoration(color: Color(0xFF000000), border: Border(top: BorderSide(color: Hue.rule))), child: later),
    ]);
    return Scaffold(body: side ? Beside(here: 'gear', child: page) : page);
  }
}

/// The TV services with the faces of who sees each one. Without others it is the page of the services itself.
class ServicesSeen extends StatelessWidget {
  const ServicesSeen({super.key});
  @override
  Widget build(BuildContext context) {
    final l = LibraryOf.of(context);
    if (l is! Limits || l.people.length < 2 || l.services.isEmpty) return const ServicesPane();
    final phone = Room.of(context) == Room.phone;
    String facts(Service s) => !s.on ? 'Off' : [if (s.channels > 0) many(s.channels, 'channel'), if (s.movies > 0) many(s.movies, 'film'), if (s.shows > 0) many(s.shows, 'show')].join(', ');
    return Padding(padding: EdgeInsets.symmetric(horizontal: phone ? 4 : 0), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: 8, children: [
      for (final s in l.services) Row(children: [
        Expanded(child: _Row(Ic(s.icon, size: 28), s.name, under: facts(s).isEmpty ? s.what : facts(s), high: 78, said: '${s.name}, seen by ${[for (final p in l.people) if (l.limitOf(p.id).uses(l.sidOf(s.id))) p.name].join(', ')}',
          end: FacesOf([for (final p in l.people) if (l.limitOf(p.id).uses(l.sidOf(s.id))) p], phone ? 28 : 34), onTap: () => Go.to(context, _ServicePage(s.id)))),
        Press(label: 'Use ${s.name}, ${s.on ? 'on' : 'off'}', radius: 18, onTap: () => l.use(s.id, !s.on), child: Padding(padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10), child: _Switch(s.on))),
      ]),
    ]));
  }
}

/// Some people in one row, each a little over the one before.
class FacesOf extends StatelessWidget {
  const FacesOf(this.people, this.size, {super.key});
  final List<Person> people;
  final double size;
  @override
  Widget build(BuildContext context) => ExcludeSemantics(child: SizedBox(width: people.isEmpty ? 0 : size + (people.length - 1) * (size - 8), height: size, child: Stack(clipBehavior: Clip.none, children: [
    for (final (i, p) in people.indexed) Positioned(left: i * (size - 8), child: DecoratedBox(decoration: const BoxDecoration(shape: BoxShape.circle, boxShadow: [BoxShadow(spreadRadius: 2)]), child: Face.of(p, size: size)))])));
}

/// One service: who sees it, and all that can be done to it.
class _ServicePage extends StatelessWidget {
  const _ServicePage(this.id);
  final int id;
  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context) as Limits, s = lib.services.where((s) => s.id == id).firstOrNull;
    if (s == null) { WidgetsBinding.instance.addPostFrameCallback((_) { if (context.mounted && (ModalRoute.of(context)?.isCurrent ?? false)) Navigator.pop(context); }); return const Scaffold(body: SizedBox.expand()); }
    final sid = lib.sidOf(id), all = [for (final s in lib.services) lib.sidOf(s.id)];
    return Plain('TV service', children: [
      ServicesPane(only: id), const Rule(20, 14),
      Padding(padding: const EdgeInsets.symmetric(horizontal: 4), child: Column(children: [
        for (final p in lib.people) if (!p.admin) if (lib.limitOf(p.id).uses(sid) case final on) _Row(Face.of(p, size: 40), p.name, said: '${p.name} sees it, ${on ? 'on' : 'off'}', end: _Switch(on), onTap: () => _set(context, p.id, (l) => useService(l, all, sid, !on)))])),
    ]);
  }
}
