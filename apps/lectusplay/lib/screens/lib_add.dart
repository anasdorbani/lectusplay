import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../go.dart';
import '../library_admin.dart';
import '../look.dart';
import '../parts.dart';
import 'care_parts.dart';
import 'lib_parts.dart';
import 'services.dart';
import 'sign_in.dart' show Turning;

/// Adding a folder: what is in it, then where it is. Nothing else is asked.
Future<void> addFolder(BuildContext context) => Go.to(context, const KindScreen());

class KindScreen extends StatelessWidget {
  const KindScreen({super.key});
  @override
  Widget build(BuildContext context) {
    final big = LibPage.big(context);
    return LibPage('What is in the folder?', [Tiles([for (final k in FolderKind.values) (Ic(k.icon, size: big ? 36 : 30), k.title)], columns: big ? 4 : 2, high: big ? 160 : 118, (i) async {
      final kind = FolderKind.values[i], path = await Navigator.of(context, rootNavigator: true).push(MaterialPageRoute<String>(builder: (_) => PlaceScreen(kind, use: (path) => adminOf(context).add(_named(path, kind), path, kind))));
      if (path == null || !context.mounted) return;
      say(context, 'Added. Home looks through it now');
      Navigator.pop(context);
    })]);
  }

  /// A folder is called as on the disk; "movies" becomes "Movies".
  static String _named(String path, FolderKind kind) {
    final n = _last(path);
    return n.isEmpty ? kind.title : n == n.toLowerCase() ? n[0].toUpperCase() + n.substring(1) : n;
  }
}

String _last(String path) => path.split(RegExp(r'[/\\]')).where((x) => x.isNotEmpty).lastOrNull ?? '';

/// Where it is on the computer of Home: a press goes in, the button takes the one that is open. Gives its path back, after [use] was glad with it.
class PlaceScreen extends StatefulWidget {
  const PlaceScreen(this.kind, {super.key, this.from = '', this.use});
  final FolderKind kind;
  final String from;
  final Future<void> Function(String path)? use;
  @override
  State<PlaceScreen> createState() => _PlaceState();
}

class _PlaceState extends State<PlaceScreen> {
  Places? at;
  String wrong = '';
  bool busy = false;
  int asked = 0;

  @override
  void initState() { super.initState(); unawaited(_go(widget.from)); }

  Future<void> _go(String path) async {
    final n = ++asked;
    try {
      final p = await adminOf(context).places(path);
      if (mounted && n == asked) setState(() { at = p; wrong = ''; });
    } catch (e) {
      if (!mounted || n != asked) return;
      // One that is not there any more: from the top.
      if (at == null && path.isNotEmpty) return _go('');
      setState(() => wrong = careWhy(e));
    }
  }

  Future<void> _use(String path) async {
    setState(() => busy = true);
    try { await widget.use?.call(path); } catch (e) { if (mounted) setState(() { busy = false; wrong = careWhy(e); }); return; }
    if (mounted) Navigator.pop(context, path);
  }

  /// The way from the top: each with its path. A Windows path begins with its drive.
  static List<(String, String)> _way(String path) {
    final back = path.contains(r'\'), sign = back ? r'\' : '/', l = <(String, String)>[('This computer', '')];
    var so = back ? '' : '/';
    for (final x in path.split(sign).where((x) => x.isNotEmpty)) { so = so.isEmpty || so.endsWith(sign) ? '$so$x' : '$so$sign$x'; l.add((x, back && so.length == 2 ? '$so$sign' : so)); }
    return l;
  }

  @override
  Widget build(BuildContext context) {
    final p = at, path = p == null || p.path == '/' ? '' : p.path, way = _way(path), name = _last(path), take = p == null || name.isEmpty || busy ? null : () => _use(path), big = LibPage.big(context);
    final button = busy ? const SizedBox(height: 50, width: 50, child: Center(child: Turning())) : name.isEmpty ? null : primary('Use “$name”', take, height: big ? 50 : 56);
    final crumbs = Wrap(spacing: 4, runSpacing: 4, crossAxisAlignment: WrapCrossAlignment.center, children: [for (final (i, (n, to)) in (!big && way.length > 3 ? way.sublist(way.length - 3) : way).indexed) ...[
      if (i > 0) const Ic('right', size: 16, color: Hue.dim),
      Press(label: n, space: 6, onTap: to == path ? null : () => _go(to), child: Padding(padding: const EdgeInsets.symmetric(vertical: 8, horizontal: 4), child: Text(n, style: type(17, 600, to == path ? careWhite : Hue.soft, 22)))),
    ]]);
    return LibPage(widget.kind.where, most: 892, button: big ? null : button, [
      Row(crossAxisAlignment: CrossAxisAlignment.start, children: [Expanded(child: crumbs), if (big && button != null) Padding(padding: const EdgeInsets.only(left: 18), child: button)]),
      if (wrong.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 12), child: Semantics(liveRegion: true, child: Text(wrong, style: type(15, 600, Hue.bad, 20)))),
      const SizedBox(height: 14),
      if (p == null && wrong.isEmpty) const Padding(padding: EdgeInsets.only(top: 40), child: Center(child: Turning())),
      if (p != null) ...[
        if (path.isNotEmpty) Line('left', 'One up', onTap: () => _go(p.up)),
        for (final (n, to) in p.folders) Line(null, n, lead: const Ic('folder', size: 26, color: Hue.lilac), onTap: () => _go(to), end: const Ic('right', size: 20, color: Hue.dim)),
        if (p.folders.isEmpty) Padding(padding: const EdgeInsets.symmetric(vertical: 18), child: Words(path.isEmpty ? 'Home sees no folder of its computer. In Docker it only sees what it was given.' : 'There are no folders in here.', dim: true)),
      ],
    ]);
  }
}
