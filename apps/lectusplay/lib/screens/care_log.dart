import 'package:material_ui/material_ui.dart';

import '../care.dart';
import '../data.dart';
import '../look.dart';
import '../parts.dart';
import 'care_parts.dart';
import 'devices.dart' show homeOf;
import 'services.dart';

/// What happened, day by day, and what to do about it.
class LogPane extends StatefulWidget {
  const LogPane({super.key});
  @override
  State<LogPane> createState() => _LogState();
}

class _LogState extends State<LogPane> {
  static const _kinds = [('', 'Everything'), ('bad', 'Problems'), ('people', 'People')];
  String kind = '';
  int count = 60;

  @override
  Widget build(BuildContext context) => CarePane<(List<Happened>, bool)>(ask: (c) => c.log(kind: kind, count: count), every: const Duration(seconds: 30), build: (context, l, now) {
    final lib = LibraryOf.of(context), days = <String, List<Happened>>{};
    for (final e in l.$1) { (days[dayWords(e.at, lib.now)] ??= []).add(e); }
    return Inside([
      Wrap(spacing: 8, runSpacing: 8, children: [for (final (id, name) in _kinds) Pill(name, () { setState(() { kind = id; count = 60; }); now.again(); }, on: kind == id)]),
      if (l.$1.isEmpty) Padding(padding: const EdgeInsets.only(top: 22), child: Words(kind == 'bad' ? 'There were no problems.' : 'Nothing happened yet.')),
      for (final MapEntry(key: day, value: all) in days.entries) ...[Over(day), for (final e in all) _Entry(e)],
      if (l.$2 && count < 500) Padding(padding: const EdgeInsets.only(top: 14), child: Align(alignment: Alignment.centerLeft, child: Pill('Earlier', () { setState(() => count = 500); now.again(); }))),
    ]);
  });
}

class _Entry extends StatelessWidget {
  const _Entry(this.e);
  final Happened e;
  @override
  Widget build(BuildContext context) => MergeSemantics(child: Padding(padding: const EdgeInsets.symmetric(vertical: 9), child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
    ConstrainedBox(constraints: const BoxConstraints(minWidth: 48), child: Text(clock(e.at), style: type(15, 500, Hue.dim, 22))),
    Padding(padding: const EdgeInsets.fromLTRB(10, 6, 16, 0), child: e.bad ? Semantics(label: 'Problem', child: const Dot(Health.wait)) : const SizedBox(width: 10)),
    Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, spacing: 3, children: [Text(e.words, style: type(16, 500, careWhite, 22)), if (e.todo.isNotEmpty) Text(e.todo, style: type(15, 500, Hue.soft, 21))])),
  ])));
}

/// A text for whoever helps, at the top of the page.
class HelpButton extends StatelessWidget {
  const HelpButton({super.key});

  Future<void> _open(BuildContext context) async {
    final (String, String) t;
    try { t = await Care(homeOf(LibraryOf.read(context))).help(); } catch (e) { if (context.mounted) say(context, careWhy(e)); return; }
    if (!context.mounted) return;
    await panel<void>(context, 'A text for whoever helps', (c) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      const Words('It says how LectusPlay Home stands and what went wrong. Names, titles, folders, addresses and keys are not in it.'), const SizedBox(height: 16),
      Container(constraints: const BoxConstraints(maxHeight: 200), padding: const EdgeInsets.all(16), decoration: BoxDecoration(color: Hue.field, borderRadius: BorderRadius.circular(14)), child: SingleChildScrollView(child: SelectableText(t.$2, style: type(13, 500, Hue.bright, 19)))),
      const SizedBox(height: 22),
      primary('Save it', () async {
        try { if (await CareFiles.saveText(t.$1, t.$2) && c.mounted) Navigator.pop(c); } catch (_) { if (c.mounted) say(c, 'It could not be saved there.'); }
      }, icon: 'download'),
      const SizedBox(height: 6), Quiet('Copy', () => copy(c, t.$2)),
    ]));
  }

  @override
  Widget build(BuildContext context) => Round('download', 'A text for whoever helps', () => _open(context));
}
