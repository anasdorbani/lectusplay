import 'package:flutter/widgets.dart';

import '../data.dart';
import '../live_data.dart';
import '../look.dart';
import '../parts.dart';
import '../record.dart';
import 'live_guide.dart';
import 'player_panel.dart';

/// One thing that can be done.
class Deed extends StatelessWidget {
  const Deed(this.icon, this.text, this.onTap, {super.key, this.note = '', this.ink = const Color(0xFFFFFFFF)});
  final String icon, text, note;
  final Color ink;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) => Press(label: [text, if (note.isNotEmpty) note].join(', '), onTap: () { Navigator.of(context).pop(); onTap(); }, radius: 16, child: Container(
    constraints: const BoxConstraints(minHeight: 50), padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6),
    child: Row(children: [Ic(icon, size: 22, color: ink), const SizedBox(width: 16), Expanded(child: Text(text, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(17, 600))), if (note.isNotEmpty) Text(note, style: type(14, 500, Hue.dim))])));
}

/// What can be done with a channel, or with one of its programmes, as on the TV. Beside the pointer at [at], from the bottom on a phone.
Future<void> more(BuildContext context, Library lib, Channel c, {Programme? programme, required Guides guides, Offset? at,
  required VoidCallback watch, required void Function(Programme) replay, required VoidCallback earlier, required VoidCallback several}) async {
  await guides.load(c).timeout(const Duration(milliseconds: 400), onTimeout: () {});
  if (!context.mounted) return;
  final now = lib.now, p = programme ?? guides.got(c)?.where((p) => p.on(now)).firstOrNull, on = p != null && p.on(now), later = p != null && p.start.isAfter(now), past = p != null && !p.end.isAfter(now);
  final set = p == null || past ? null : plans.of(c, p), taping = plans.recording(c), saved = lib.saved(c.id);
  final screens = lib is LiveLibrary ? (lib as LiveLibrary).screens(c.id) : 0;
  await panel<void>(context, label: 'Options', beside: at == null ? null : at + const Offset(372, 0) & Size.zero, build: (_) => PanelList(programme?.name ?? c.name, [
    if (programme != null) Padding(padding: const EdgeInsets.fromLTRB(14, 0, 14, 8), child: Text('${c.name}, ${whenOn(programme, now)}', style: type(15, 500, Hue.soft))),
    if (past && canReplay(lib, c, p)) Deed('restart', 'Watch again', () => replay(p)),
    if (!past && !later) Deed('play', 'Watch', watch),
    if (on && canRestart(lib, c, p)) Deed('restart', 'From the start', () => replay(p)),
    if (taping != null && !later) Deed('record', 'Stop recording', () => plans.cancel(taping), ink: Hue.bad)
    else if (set != null && set.record) Deed('record', 'Don’t record', () => plans.cancel(set), ink: Hue.bad)
    else if (plans.canRecord && !past) Deed('record', 'Record', () { plans.record(c, p); say(context, later ? 'It will be recorded while LectusPlay is open' : 'Recording'); }),
    if (later && set?.record != true) Deed('bell', set == null ? 'Remind me' : 'Don’t remind me', () => plans.remind(c, p, set == null)),
    if (later) Deed('play', 'Watch the channel', watch),
    if (c.replayDays > 0 && lib is Replays) Deed('history', 'Earlier programmes', earlier),
    Deed(saved ? 'heart_full' : 'heart', saved ? 'Remove from favourites' : 'Add to favourites', () => lib.save(c.id, !saved)),
    if (screens != 1) Deed('grid', screens == 2 || screens == 3 ? 'Watch 2 channels' : 'Watch 2 or 4 channels', several),
  ]));
}
