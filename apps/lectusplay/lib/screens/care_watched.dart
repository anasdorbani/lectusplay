import 'package:material_ui/material_ui.dart';

import '../care.dart';
import '../data.dart';
import '../faces.dart';
import '../look.dart';
import '../parts.dart';
import 'care_parts.dart';
import 'services.dart' show Line, Rule, Toggle;

DateTime _dayOf(DateTime now, int ago) => DateTime(now.year, now.month, now.day - ago);

/// Hours a day as one plain chart, their sum beside it, and how much each person had.
class WeekChart extends StatelessWidget {
  const WeekChart(this.seen, this.open, {super.key});
  final Watching seen;
  final VoidCallback open;

  static const high = 118.0;

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), days = [for (var i = 6; i >= 0; i--) _dayOf(lib.now, i)], each = [for (final d in days) seen.minutes(d)], most = each.fold(0, (a, b) => a > b ? a : b), all = each.fold(0, (a, b) => a + b);
    final before = [for (var i = 13; i >= 7; i--) seen.minutes(_dayOf(lib.now, i))].fold(0, (a, b) => a + b), who = <String, int>{};
    for (final d in days) { for (final p in seen.days[d] ?? const <DayOf>[]) { who[p.who] = (who[p.who] ?? 0) + p.minutes; } }
    final people = [for (final p in lib.people) if ((who[p.id] ?? 0) > 0) p]..sort((a, b) => who[b.id]!.compareTo(who[a.id]!));
    if (all == 0) return Press(label: 'Nothing was watched, more', onTap: open, radius: 12, child: const SizedBox(height: 48, child: Align(alignment: Alignment.centerLeft, child: Words('Nothing was watched.', dim: true))));
    final more = all - before, than = before == 0 ? '' : more.abs() < 30 ? 'As much as the 7 days before' : '${hoursWords(more.abs())} ${more > 0 ? 'more' : 'less'} than the 7 days before';
    final scale = MediaQuery.textScalerOf(context);
    final chart = SizedBox(height: high + scale.scale(44), child: Row(crossAxisAlignment: CrossAxisAlignment.end, children: [
      for (final (i, d) in days.indexed) Expanded(child: Column(mainAxisAlignment: MainAxisAlignment.end, children: [
        Text(each[i] == 0 ? '' : each[i] < 15 ? '${each[i]} m' : hours(each[i]), maxLines: 1, style: type(14, 600, careWhite, 20)), const SizedBox(height: 4),
        Container(height: each[i] == 0 ? 2 : (each[i] / most * high * .84).clamp(4, high).toDouble(), constraints: const BoxConstraints(maxWidth: 44), margin: const EdgeInsets.symmetric(horizontal: 6),
          decoration: BoxDecoration(color: each[i] == 0 ? Hue.rule : Hue.purple, borderRadius: const BorderRadius.vertical(top: Radius.circular(6), bottom: Radius.circular(3)))),
        const SizedBox(height: 6), Text(shortDay(d), maxLines: 1, style: type(13, 500, Hue.soft, 18)),
      ])),
    ]));
    final sum = Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisSize: MainAxisSize.min, children: [
      Text(hoursWords(all), style: type(28, 700, careWhite, 36, -.3)), if (than.isNotEmpty) Text(than, style: type(15, 500, Hue.soft, 20)), const SizedBox(height: 14),
      Wrap(spacing: 18, runSpacing: 10, children: [for (final p in people.take(8)) Row(mainAxisSize: MainAxisSize.min, spacing: 8, children: [Face.of(p, size: 30), Text(who[p.id]! < 60 ? '${who[p.id]} min' : '${hours(who[p.id]!)} h', style: type(15, 600))])]),
    ]);
    final said = [hoursWords(all), if (than.isNotEmpty) than, for (final p in people) '${p.name} ${hoursWords(who[p.id]!)}'].join(', ');
    return LayoutBuilder(builder: (context, box) => Press(label: 'The last 7 days: $said', onTap: open, radius: 16, space: 8, child: box.maxWidth >= 600
      ? Row(crossAxisAlignment: CrossAxisAlignment.end, children: [Expanded(flex: 58, child: chart), const SizedBox(width: 34), Expanded(flex: 42, child: Padding(padding: const EdgeInsets.only(bottom: 20), child: sum))])
      : Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: 20, children: [chart, sum])));
  }
}

/// Day by day, by person; and whose watching is not kept.
class WatchedPane extends StatefulWidget {
  const WatchedPane({super.key});
  @override
  State<WatchedPane> createState() => _WatchedState();
}

class _WatchedState extends State<WatchedPane> {
  int days = 30;
  String who = '';

  @override
  Widget build(BuildContext context) => CarePane<Watching>(ask: (c) => c.watched(days: days), build: (context, w, now) {
    final lib = LibraryOf.of(context), here = [for (final p in lib.people) if (w.days.values.any((l) => l.any((d) => d.who == p.id))) p], only = here.any((p) => p.id == who) ? who : '';
    final all = [for (final MapEntry(key: d, value: l) in w.days.entries) if ([for (final p in l) if (only.isEmpty || p.who == only) p] case final mine when mine.isNotEmpty) (d, mine)];
    return Inside([
      if (here.length > 1) Padding(padding: const EdgeInsets.only(bottom: 6), child: Wrap(spacing: 8, runSpacing: 8, children: [Pill('Everybody', () => setState(() => who = ''), on: only.isEmpty), for (final p in here) Pill(p.name, () => setState(() => who = p.id), on: only == p.id)])),
      if (all.isEmpty) const Padding(padding: EdgeInsets.only(top: 12), child: Words('Nothing was watched yet.')),
      for (final (d, l) in all) ...[
        Over(dayWords(d, lib.now)),
        for (final p in l) for (final (i, t) in p.titles.indexed) Two(
          i > 0 ? const SizedBox(width: 34) : switch (lib.people.where((x) => x.id == p.who).firstOrNull) { final x? => Face.of(x, size: 34), _ => const SizedBox(width: 34, child: Ic('user', color: Hue.soft)) },
          t.name, t.sub, end: Text(spell(t.minutes), style: type(15, 500, Hue.dim))),
      ],
      if (days < 366 && w.days.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 14), child: Align(alignment: Alignment.centerLeft, child: Pill('Earlier', () { days = 366; now.again(); }))),
      const Rule(26, 6),
      const Over('Keep what was watched by', above: 14),
      for (final p in lib.people) Line(null, p.name, lead: Face.of(p, size: 34), said: '${p.name}, ${w.off.contains(p.id) ? 'off' : 'on'}', end: Toggle(!w.off.contains(p.id)), onTap: now.busy ? null : () async {
        final out = w.off.contains(p.id);
        if (!out && !await askFirst(context, 'Not for ${p.name}?', 'What ${p.name} watched so far is deleted here, and nothing more is kept. Their own list and history stay.', 'Do not keep it')) return;
        await now.does((c) => c.leaveOut(out ? ({...w.off}..remove(p.id)) : {...w.off, p.id}));
      }),
      const SizedBox(height: 8),
      Line('trash', 'Forget all of it', onTap: now.busy || w.days.isEmpty ? null : () async {
        if (await askFirst(context, 'Forget what was watched?', 'The days and hours here are deleted for everybody. Lists and history of each person stay.', 'Forget it')) await now.does((c) => c.forgetWatched());
      }),
      const SizedBox(height: 10),
      const Words('Only admins see this. It is kept for a year.', dim: true),
    ]);
  });
}
