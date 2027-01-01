import 'package:flutter/widgets.dart';

import '../data.dart';
import '../go.dart';
import '../group_book.dart';
import '../live_data.dart';
import '../look.dart';
import '../parts.dart';
import 'channel_own.dart';
import 'own_groups.dart';
import 'services.dart' show Line, typed;
import 'sign_in.dart' show Turning;

/// The groups of Live TV, or the categories of the service inside them: in which order they stand, what they are called, and which are shown.
class GroupsScreen extends StatefulWidget {
  const GroupsScreen({super.key, this.inside = false});
  final bool inside;
  @override
  State<GroupsScreen> createState() => _GroupsScreenState();
}

class _GroupsScreenState extends State<GroupsScreen> {
  late final Library lib = LibraryOf.read(context);
  late final book = GroupBook(lib, inside: widget.inside);
  List<String>? all;

  /// A category that was hidden here stays in its place, so that it can be shown again.
  final off = <String>{};

  @override
  void initState() { super.initState(); _load(); }
  Future<void> _load() async {
    final l = !widget.inside ? lib.groups('live').skip(2).toList() : lib is LiveLibrary ? [for (final g in await (lib as LiveLibrary).categories()) g.name] : <String>[];
    if (mounted) setState(() => all = book.sorted(l));
  }

  void _move(int from, int to) {
    setState(() => all!.insert(to, all!.removeAt(from)));
    book.put(all!);
  }

  Future<void> _turn(String g, bool show) async {
    if (!widget.inside) { setState(() => book.turn(g, show)); return; }
    final own = ownOf(lib)!;
    setState(() => show ? off.remove(g) : off.add(g));
    var code = g;
    if (show) { try { code = (await own.hidden()).groups.where((x) => x.name == g).firstOrNull?.code ?? g; } catch (_) {} }
    if (mounted && !await did(context, own.hideGroup(code, !show)) && mounted) setState(() => show ? off.add(g) : off.remove(g));
  }

  Future<void> _name(String g) => typed(context, 'Name', [('Name', book.names[g] ?? g, false)], (l) async { book.rename(g, l.first); if (mounted) setState(() {}); return null; }, words: 'Give two groups the same name and they become one.');

  @override
  Widget build(BuildContext context) {
    final l = all, names = book.names, out = widget.inside ? off : book.off, pad = MediaQuery.paddingOf(context).bottom;
    return OwnPage(widget.inside ? 'Categories' : 'Groups', face: myFace(LibraryOf.of(context), 44), right: [if (book.changed) Round('restart', 'As the service has them', () { book.clear(); _load(); })],
      child: Align(alignment: Alignment.topLeft, child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 640), child: l == null ? const Center(child: Turning()) : Ordered(names: l, onMove: _move, padding: EdgeInsets.only(bottom: 30 + pad),
        foot: widget.inside ? null : Padding(padding: const EdgeInsets.fromLTRB(10, 14, 0, 0), child: Line('layers', 'Categories of the service', onTap: () => Go.to(context, const GroupsScreen(inside: true)))),
        row: (i, grip) {
          final g = l[i], on = !out.contains(g), name = names[g];
          return ConstrainedBox(constraints: const BoxConstraints(minHeight: 56), child: Row(children: [grip, const SizedBox(width: 6),
            Expanded(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(name ?? g, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600, on ? const Color(0xFFFFFFFF) : Hue.dim)),
              if (name != null) Text(g, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(14, 500, Hue.dim)),
            ])),
            Round('pencil', 'Name of $g', () => _name(g), color: const Color(0x00000000), ink: Hue.soft, inner: 20),
            if (!widget.inside || ownOf(lib) != null) Round(on ? 'eye' : 'eye_off', on ? 'Hide $g' : 'Show $g', () => _turn(g, !on), color: const Color(0x00000000), ink: on ? const Color(0xFFFFFFFF) : Hue.dim, inner: 22)]));
        }))));
  }
}
