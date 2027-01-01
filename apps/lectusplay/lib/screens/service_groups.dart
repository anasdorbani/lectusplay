import 'package:flutter/widgets.dart';

import '../data.dart';
import '../look.dart';
import '../parts.dart';
import 'channel_own.dart';
import 'live_groups.dart' show groupsInOrder;
import 'own_groups.dart';

/// The groups that the service sends: in which order they stand in Live TV, and which are shown.
class GroupsScreen extends StatefulWidget {
  const GroupsScreen({super.key});
  @override
  State<GroupsScreen> createState() => _GroupsScreenState();
}

class _GroupsScreenState extends State<GroupsScreen> {
  late final Library lib = LibraryOf.read(context);
  late var all = groupsInOrder(lib).skip(2).toList();

  /// What was hidden here stays in its place, so that it can be shown again.
  final off = <String>{};

  void _move(int from, int to) {
    setState(() => all.insert(to, all.removeAt(from)));
    lib.choose('groups', all.join('\n'));
  }

  Future<void> _turn(String g) async {
    final own = ownOf(lib)!, hide = !off.contains(g);
    setState(() => hide ? off.add(g) : off.remove(g));
    var code = g;
    if (!hide) { try { code = (await own.hidden()).groups.where((x) => x.name == g).firstOrNull?.code ?? g; } catch (_) {} }
    if (mounted && !await did(context, own.hideGroup(code, hide)) && mounted) setState(() => hide ? off.remove(g) : off.add(g));
  }

  @override
  Widget build(BuildContext context) {
    final changed = lib.choice('groups', '').isNotEmpty;
    return OwnPage('Groups of the service', face: myFace(LibraryOf.of(context), 44), right: [if (changed) Round('restart', 'As the service has them', () { lib.choose('groups', ''); setState(() => all = [...lib.groups('live').skip(2), ...off]); })],
      child: Align(alignment: Alignment.topLeft, child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 640), child: Ordered(names: all, onMove: _move, padding: EdgeInsets.only(bottom: 30 + MediaQuery.paddingOf(context).bottom), row: (i, grip) {
        final g = all[i], on = !off.contains(g);
        return SizedBox(height: 56, child: Row(children: [grip, const SizedBox(width: 6), Expanded(child: Text(g, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600, on ? const Color(0xFFFFFFFF) : Hue.dim))),
          if (ownOf(lib) != null) Round(on ? 'eye' : 'eye_off', on ? 'Hide $g' : 'Show $g', () => _turn(g), color: const Color(0x00000000), ink: on ? const Color(0xFFFFFFFF) : Hue.dim, inner: 22)]));
      }))));
  }
}
