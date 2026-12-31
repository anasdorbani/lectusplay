import 'package:material_ui/material_ui.dart';

import '../care.dart';
import '../data.dart';
import '../look.dart';
import '../parts.dart';
import 'care_parts.dart';
import 'services.dart' show Dot;

String diskName(String place) => switch (place) { 'data' => 'LectusPlay Home', 'backups' => 'Copies', 'recordings' => 'Recordings', _ => place };

/// How full the disks are.
class DisksPane extends StatelessWidget {
  const DisksPane({super.key});
  @override
  Widget build(BuildContext context) => CarePane<List<DiskOf>>(ask: (c) => c.disks(), every: const Duration(seconds: 30), build: (context, all, _) => Inside(gap: 30, [
    for (final d in all) MergeSemantics(child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Row(children: [Expanded(child: Text(diskName(d.place), style: type(18, 600))), Dot(d.good ? Health.good : d.state == 'full' ? Health.bad : Health.wait), const SizedBox(width: 10), Text(d.good ? 'Enough room' : d.state == 'full' ? 'Full' : 'Nearly full', style: type(15, 500, Hue.soft))]),
      const SizedBox(height: 12),
      Far(d.all <= 0 ? 0 : 1 - d.free / d.all, height: 8, color: d.good ? Hue.purple : d.state == 'full' ? Hue.bad : Hue.wait),
      const SizedBox(height: 10),
      Text('${bytesWords(d.free)} of ${bytesWords(d.all)} free', style: type(15, 500, Hue.soft)),
      if (!d.good) Padding(padding: const EdgeInsets.only(top: 6), child: Words(d.place == 'recordings' ? 'Delete recordings you have seen, or choose a folder on another disk.' : 'Make some room on it. With a full disk nothing can be saved.', dim: true)),
    ])),
    if (all.isEmpty) const Words('Home does not know its disks.'),
    if (all.length == 1) const Words('Everything lies on this one disk.', dim: true),
  ]));
}
