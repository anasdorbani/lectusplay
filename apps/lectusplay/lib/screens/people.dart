import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../faces.dart';
import 'login.dart' show LoginNames;
import 'services.dart';
import 'sign_in.dart' show Entry;

/// A person's name, picture, colour, and whether it is a child. Somebody new when there is none.
class PersonEdit extends StatefulWidget {
  const PersonEdit(this.person, {super.key});
  final Person? person;
  @override
  State<PersonEdit> createState() => _EditState();
}

class _EditState extends State<PersonEdit> with LoginNames {
  late Person p;
  late final TextEditingController name;
  final row = ScrollController();
  bool missing = false;

  @override
  void initState() {
    super.initState();
    loadLogins();
    final all = LibraryOf.read(context).people, seen = {for (final x in all) faceOf(x)}, had = {for (final x in all) colorOf(x)};
    // Somebody new starts with a picture and a colour that nobody has.
    p = widget.person ?? Person(name: '', face: faces.where((f) => !seen.contains(f)).firstOrNull ?? '', color: colors.where((c) => !had.contains(c)).firstOrNull ?? '');
    p = p.but(face: faceOf(p), color: colorOf(p));
    name = TextEditingController(text: p.name);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!row.hasClients) return;
      final m = row.position;
      row.jumpTo((colors.indexOf(p.color) * _step + _step / 2 - m.viewportDimension / 2).clamp(0.0, m.maxScrollExtent));
    });
  }

  static const _step = 58.0;
  @override
  void dispose() { name.dispose(); row.dispose(); super.dispose(); }

  void _save() {
    final n = name.text.trim().isEmpty && p.kids ? 'Kids' : name.text.trim();
    if (n.isEmpty) return setState(() => missing = true);
    LibraryOf.read(context).savePerson(p.but(name: n));
    Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) {
    final old = widget.person, lib = LibraryOf.of(context);
    return Plain(old == null ? 'Somebody new' : old.name, children: [
      Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Row(children: [
          Face(p.face, color: p.color, size: 96), const SizedBox(width: 20),
          Expanded(child: Entry('Name', name, named: false, error: missing ? 'Type a name' : null, keyboard: TextInputType.name, last: true, onChanged: (_) { if (missing) setState(() => missing = false); }, onDone: _save)),
        ]),
        const SizedBox(height: 20),
      ])),
      SingleChildScrollView(controller: row, scrollDirection: Axis.horizontal, clipBehavior: Clip.none, padding: const EdgeInsets.fromLTRB(20, 6, 20, 6), child: Row(spacing: _step - 44, children: [
        for (final c in colors) RoundChoice(label: c, size: 44, chosen: c == p.color, onTap: () => setState(() => p = p.but(color: c)), child: (on) => Tint(c, size: 44, on: on))])),
      Padding(padding: const EdgeInsets.fromLTRB(20, 20, 20, 0), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        LayoutBuilder(builder: (_, box) {
          final across = box.maxWidth < 480 ? 4 : 6, size = ((box.maxWidth - (across - 1) * 16) / across).floorToDouble();
          return Wrap(spacing: 16, runSpacing: 16, children: [for (final f in faces) RoundChoice(label: '${f[0].toUpperCase()}${f.substring(1)}', size: size, chosen: f == p.face, onTap: () => setState(() => p = p.but(face: f)), child: (on) => Face(f, color: p.color, size: size, on: on))]);
        }),
        const SizedBox(height: 18),
        if (lib.me.admin && !p.admin) Line('user', 'For a child', said: 'For a child, ${p.kids ? 'on' : 'off'}', end: Toggle(p.kids), onTap: () => setState(() => p = p.but(kids: !p.kids))),
        // Everybody can change their own password; the admin has a row for each person.
        if (signs case final l? when old != null && old.id == lib.me.id && !old.admin) Line('key', 'Password', value: l[old.id] == null ? 'Not set' : 'Set', onTap: () => editLogin(old)),
        const SizedBox(height: 18),
        primary(old == null ? 'Add' : 'Save', _save),
        if (old != null && !old.admin && lib.me.admin) Quiet('Remove', () async {
          if (!await sure(context, 'Remove ${old.name}?', 'Their list, history and favourites are deleted too.', 'Remove') || !context.mounted) return;
          lib.removePerson(old.id);
          Navigator.pop(context);
        }),
      ])),
    ]);
  }
}
