import 'package:flutter/semantics.dart' show CustomSemanticsAction;
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../channels.dart';
import '../data.dart';
import '../look.dart';
import '../parts.dart';
import '../strip.dart';
import 'care_parts.dart' show Tick, careWhite;
import 'channel_own.dart';
import 'lib_parts.dart' show many;
import 'live_guide.dart';
import 'services.dart' show sure, typed;

/// Asks for a name and makes a group with these channels. Gives its id.
Future<String?> newGroup(BuildContext context, Library lib, List<String> channels) async {
  String? id;
  await typed(context, 'New group', [('Name', '', false)], (l) async {
    if (l.first.isEmpty) return 'Give it a name.';
    id = await ownOf(lib)!.putGroup(null, l.first, channels);
    return null;
  }, mark: myFace(lib, 30));
  return id;
}

/// A list that is put in order by hand: held and pulled by the sign of a row, or picked up with Enter, moved with the arrows and put down.
class Ordered extends StatefulWidget {
  const Ordered({super.key, required this.names, required this.row, required this.onMove, this.foot, this.padding = EdgeInsets.zero, this.scroll = true});
  final List<String> names;

  /// The row without its sign, which it gets.
  final Widget Function(int i, Widget grip) row;
  final void Function(int from, int to) onMove;
  final Widget? foot;
  final EdgeInsets padding;
  final bool scroll;
  @override
  State<Ordered> createState() => _OrderedState();
}

class _OrderedState extends State<Ordered> {
  int? held;
  bool _by(int by) {
    final from = held, to = (from ?? 0) + by;
    if (from == null || to < 0 || to >= widget.names.length) return from != null;
    setState(() => held = to);
    widget.onMove(from, to);
    return true;
  }

  Widget _grip(int i) => ReorderableDragStartListener(index: i, child: Semantics(
    customSemanticsActions: {
      if (i > 0) const CustomSemanticsAction(label: 'Move up'): () => widget.onMove(i, i - 1),
      if (i < widget.names.length - 1) const CustomSemanticsAction(label: 'Move down'): () => widget.onMove(i, i + 1),
    },
    child: Press(label: held == i ? 'Put ${widget.names[i]} down' : 'Move ${widget.names[i]}', radius: 12, onTap: () => setState(() => held = held == i ? null : i),
      child: SizedBox.square(dimension: 44, child: Center(child: Ic('grip', size: 20, color: held == i ? careWhite : Hue.dim))))));

  @override
  Widget build(BuildContext context) => Focus(
    canRequestFocus: false, skipTraversal: true,
    onKeyEvent: (_, e) {
      if (held == null || e is KeyUpEvent) return KeyEventResult.ignored;
      if (e.logicalKey == LogicalKeyboardKey.escape) { setState(() => held = null); return KeyEventResult.handled; }
      final by = switch (e.logicalKey) { LogicalKeyboardKey.arrowUp => -1, LogicalKeyboardKey.arrowDown => 1, _ => 0 };
      return by != 0 && _by(by) ? KeyEventResult.handled : KeyEventResult.ignored;
    },
    child: ReorderableListView.builder(
      buildDefaultDragHandles: false, padding: widget.padding, shrinkWrap: !widget.scroll, physics: widget.scroll ? null : const NeverScrollableScrollPhysics(), itemCount: widget.names.length, footer: widget.foot,
      proxyDecorator: (child, _, _) => Material(color: const Color(0xFF2D2440), borderRadius: BorderRadius.circular(18), child: child),
      onReorderItem: (from, to) { setState(() => held = null); if (from != to) widget.onMove(from, to); },
      // The sign keeps the keyboard while its row moves: the key is the name with how often it came before.
      itemBuilder: (_, i) => AnimatedContainer(key: ValueKey('${widget.names[i]} ${widget.names.take(i).where((n) => n == widget.names[i]).length}'), duration: const Duration(milliseconds: 140),
        decoration: BoxDecoration(color: held == i ? const Color(0xFF2D2440) : const Color(0x002D2440), borderRadius: BorderRadius.circular(18)), child: widget.row(i, _grip(i)))));
}

/// Back, a title with one's face, and a list that takes the rest of the window: these can be as long as a service.
class OwnPage extends StatelessWidget {
  const OwnPage(this.title, {super.key, required this.child, this.right = const [], this.face});
  final String title;
  final Widget child;
  final List<Widget> right;
  final Widget? face;
  @override
  Widget build(BuildContext context) {
    final room = Room.of(context), size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), side = room.aside(size), big = room.big;
    final left = pad.left + (side ? 104 : 20), end = pad.right + (side ? 28 : 20);
    final page = Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      SizedBox(height: big ? 40 + pad.top : pad.top + 12),
      Padding(padding: EdgeInsets.only(left: left, right: end), child: Row(spacing: 12, children: [Round('left', 'Back', () => Navigator.of(context).maybePop(), size: big ? 46 : 44), const Spacer(), ...right, if (!big) ?face])),
      Padding(padding: EdgeInsets.fromLTRB(left, big ? 24 : 14, end, big ? 26 : 14), child: Row(children: [
        Flexible(child: Semantics(header: true, child: Text(title, maxLines: 1, overflow: TextOverflow.ellipsis, style: big ? type(44, 700, careWhite, 52, -.7) : type(30, 700, careWhite, 38, -.4)))), if (big && face != null) ...[const SizedBox(width: 16), face!]])),
      Expanded(child: Padding(padding: EdgeInsets.only(left: left - 10, right: end - 10), child: child)),
    ]);
    return Scaffold(body: side ? Beside(here: 'tv', child: page) : page);
  }
}

/// The groups of one's own: their order, and what is in them. On wide windows all of it is one page.
class OwnGroupsScreen extends StatefulWidget {
  const OwnGroupsScreen({super.key, this.open = ''});

  /// The group to begin with.
  final String open;
  @override
  State<OwnGroupsScreen> createState() => _OwnGroupsScreenState();
}

class _OwnGroupsScreenState extends State<OwnGroupsScreen> {
  late final Library lib = LibraryOf.read(context);
  late String at = widget.open;

  /// While an order is on its way to the library.
  List<OwnGroup>? moved;

  void _move(List<OwnGroup> l, int from, int to) async {
    final now = [...l]..removeAt(from)..insert(to, l[from]);
    setState(() => moved = now);
    await did(context, ownOf(lib)!.orderGroups([for (final g in now) g.id]));
    if (mounted && identical(moved, now)) setState(() => moved = null);
  }

  Future<void> _new(bool broad) async {
    final id = await newGroup(context, lib, const []);
    if (id == null || !mounted) return;
    if (broad) { setState(() => at = id); } else { await Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => OwnGroupScreen(id))); }
  }

  @override
  Widget build(BuildContext context) {
    final own = ownOf(LibraryOf.of(context))!, all = moved ?? own.ownGroups, size = MediaQuery.sizeOf(context), broad = size.width >= 1000, now = all.where((g) => g.id == at).firstOrNull ?? all.firstOrNull;
    final list = Ordered(
      names: [for (final g in all) g.name], onMove: (a, b) => _move(all, a, b), padding: const EdgeInsets.only(bottom: 30),
      foot: Press(label: 'New group', onTap: () => _new(broad), radius: 18, child: SizedBox(height: 60, child: Row(children: [const SizedBox(width: 44, child: Center(child: Ic('plus', size: 20))), const SizedBox(width: 6), Expanded(child: Text('New group', style: type(17, 600)))]))),
      row: (i, grip) => Container(decoration: BoxDecoration(color: broad && all[i].id == now?.id ? Hue.here : null, borderRadius: BorderRadius.circular(18)), child: Row(children: [grip, const SizedBox(width: 6), Expanded(child: Press(
        label: '${all[i].name}, ${many(all[i].count, 'channel')}', chosen: broad ? all[i].id == now?.id : null, radius: 14, onTap: () => broad ? setState(() => at = all[i].id) : Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => OwnGroupScreen(all[i].id))),
        child: SizedBox(height: 60, child: Row(children: [
          Expanded(child: Text(all[i].name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600))), const SizedBox(width: 10),
          Text(many(all[i].count, 'channel'), style: type(15, 500, Hue.soft)), const SizedBox(width: 10), const Ic('right', size: 20, color: Hue.dim), const SizedBox(width: 10)]))))])));
    return OwnPage('Your groups', face: myFace(lib, broad ? 48 : 44), child: !broad ? list : Row(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Expanded(flex: 10, child: list),
      if (now != null) ...[
        const SizedBox(width: 44), Expanded(flex: 12, child: GroupFill(now.id, key: ValueKey('fill ${now.id}'))),
        const SizedBox(width: 44), Expanded(flex: 12, child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          SizedBox(height: 52, child: Row(spacing: 10, children: [const SizedBox(width: 0), Expanded(child: Text(now.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(19, 700))), ...groupTools(context, lib, now, () {})])),
          const SizedBox(height: 10), Expanded(child: GroupOrder(now.id, key: ValueKey('order ${now.id}')))])),
      ],
    ]));
  }
}

/// Another name for a group, and taking it away. [gone] after that.
List<Widget> groupTools(BuildContext context, Library lib, OwnGroup g, VoidCallback gone) {
  final own = ownOf(lib)!;
  return [
    Round('pencil', 'Another name for ${g.name}', () => typed(context, 'Name of the group', [('Name', g.name, false)], (l) async {
      if (l.first.isEmpty) return 'Give it a name.';
      await own.putGroup(g.id, l.first, [for (final c in await own.ownChannels(g.id)) c.id]);
      return null;
    }, mark: myFace(lib, 30)), inner: 20),
    Round('trash', 'Remove ${g.name}', () async {
      if (!await sure(context, 'Remove ${g.name}?', 'The channels stay where they are.', 'Remove') || !context.mounted) return;
      if (await did(context, own.removeGroup(g.id))) gone();
    }, inner: 20),
  ];
}

/// One group on a phone: all channels with a tick at those that are in it, or its own in their order.
class OwnGroupScreen extends StatefulWidget {
  const OwnGroupScreen(this.id, {super.key});
  final String id;
  @override
  State<OwnGroupScreen> createState() => _OwnGroupScreenState();
}

class _OwnGroupScreenState extends State<OwnGroupScreen> {
  bool order = false;
  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), g = ownOf(lib)!.ownGroups.where((g) => g.id == widget.id).firstOrNull;
    if (g == null) return const Scaffold(body: SizedBox.expand());
    return OwnPage(g.name, right: [
      if (g.count > 1 || order) Round('order', order ? 'All channels' : 'Order of the channels', () => setState(() => order = !order), color: order ? Hue.purple : Hue.glass, inner: 20),
      ...groupTools(context, lib, g, () => Navigator.of(context).maybePop()),
    ], child: order ? GroupOrder(g.id) : GroupFill(g.id));
  }
}

/// All channels with ticks, and a field to find one.
class GroupFill extends StatefulWidget {
  const GroupFill(this.id, {super.key});
  final String id;
  @override
  State<GroupFill> createState() => _GroupFillState();
}

class _GroupFillState extends State<GroupFill> {
  late final Library lib = LibraryOf.read(context);
  late final guides = Guides(lib);
  final field = TextEditingController();
  List<Channel>? all;
  List<String> mine = const [];
  int turn = -1, writes = 0;
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    LibraryOf.of(context);
    final now = ownOf(lib)!.channelTurn;
    if (now != turn) { turn = now; _load(); }
  }
  @override
  void dispose() { field.dispose(); super.dispose(); }

  Future<void> _load() async {
    try {
      final own = ownOf(lib)!, l = await own.ownChannels(widget.id), a = all ?? await lib.channels();
      // Ticks that are still on their way stay.
      if (mounted) setState(() { all = a; if (writes == 0) mine = [for (final c in l) c.id]; });
    } catch (_) {}
  }

  Future<void> _turn(Channel c) async {
    final own = ownOf(lib)!, g = own.ownGroups.where((g) => g.id == widget.id).firstOrNull;
    if (g == null) return;
    setState(() { mine = mine.contains(c.id) ? [for (final x in mine) if (x != c.id) x] : [...mine, c.id]; writes++; });
    await did(context, own.putGroup(g.id, g.name, mine));
    writes--;
    if (writes == 0) await _load();
  }

  @override
  Widget build(BuildContext context) {
    final words = field.text.trim().toLowerCase(), l = [for (final c in all ?? const <Channel>[]) if (words.isEmpty || c.name.toLowerCase().contains(words)) c], has = mine.toSet();
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Find(field, 'Search channels', () => setState(() {})), const SizedBox(height: 10),
      Expanded(child: all != null && l.isEmpty ? Padding(padding: const EdgeInsets.all(10), child: Text(words.isEmpty ? 'No channels yet.' : 'Nothing is called “${field.text.trim()}”.', style: type(16, 500, Hue.soft))) : ListView.builder(
        padding: EdgeInsets.fromLTRB(10, 0, 10, 24 + MediaQuery.paddingOf(context).bottom), keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag, itemExtent: ChannelLine.high, itemCount: l.length,
        itemBuilder: (_, i) => ChannelLine(l[i], guides, key: ValueKey(l[i].id), checked: has.contains(l[i].id), onTap: () => _turn(l[i]), end: Tick(has.contains(l[i].id))))),
    ]);
  }
}

/// A field that finds while one types.
class Find extends StatelessWidget {
  const Find(this.text, this.hint, this.changed, {super.key, this.focus});
  final TextEditingController text;
  final FocusNode? focus;
  final String hint;
  final VoidCallback changed;
  @override
  Widget build(BuildContext context) => Container(
    height: 52, padding: const EdgeInsets.only(left: 18, right: 4), decoration: BoxDecoration(color: const Color(0x1FFFFFFF), borderRadius: BorderRadius.circular(26)),
    child: Row(children: [
      const Ic('search', size: 20), const SizedBox(width: 14),
      Expanded(child: Semantics(label: hint, child: TextField(controller: text, focusNode: focus, autocorrect: false, textInputAction: TextInputAction.search, onChanged: (_) => changed(), cursorColor: Hue.lilac, style: type(17, 600), decoration: InputDecoration.collapsed(hintText: hint, hintMaxLines: 1, hintStyle: type(17, 500, Hue.dim))))),
      if (text.text.isNotEmpty) Round('remove', 'Clear', () { text.clear(); changed(); }, inner: 20, color: const Color(0x00000000)),
    ]));
}

/// The channels of a group in the order one wants.
class GroupOrder extends StatefulWidget {
  const GroupOrder(this.id, {super.key});
  final String id;
  @override
  State<GroupOrder> createState() => _GroupOrderState();
}

class _GroupOrderState extends State<GroupOrder> {
  late final Library lib = LibraryOf.read(context);
  late final guides = Guides(lib);
  List<Channel>? all;
  int turn = -1, writes = 0;
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    LibraryOf.of(context);
    final now = ownOf(lib)!.channelTurn;
    if (now != turn) { turn = now; _load(); }
  }
  Future<void> _load() async { try { final l = await ownOf(lib)!.ownChannels(widget.id); if (mounted && writes == 0) setState(() => all = l); } catch (_) {} }

  Future<void> _move(int from, int to) async {
    final own = ownOf(lib)!, g = own.ownGroups.where((g) => g.id == widget.id).firstOrNull, l = [...all!];
    if (g == null) return;
    l.insert(to, l.removeAt(from));
    setState(() { all = l; writes++; });
    await did(context, own.putGroup(g.id, g.name, [for (final c in l) c.id]));
    writes--;
    if (writes == 0) await _load();
  }

  @override
  Widget build(BuildContext context) {
    final l = all;
    if (l == null) return const SizedBox.shrink();
    if (l.isEmpty) return Padding(padding: const EdgeInsets.all(10), child: Text('Tick the channels you want here.', style: type(16, 500, Hue.soft)));
    return Ordered(names: [for (final c in l) c.name], onMove: _move, padding: EdgeInsets.fromLTRB(10, 0, 0, 24 + MediaQuery.paddingOf(context).bottom), row: (i, grip) => Row(children: [Expanded(child: ChannelLine(l[i], guides)), grip]));
  }
}
