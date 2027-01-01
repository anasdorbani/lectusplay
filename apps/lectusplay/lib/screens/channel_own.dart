import 'package:flutter/widgets.dart';

import '../channels.dart';
import '../data.dart';
import '../faces.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import 'care_parts.dart' show Tick, careWhite, careWhy;
import 'lib_parts.dart' show many;
import 'live_guide.dart';
import 'own_groups.dart';
import 'player_panel.dart' as side;
import 'pin.dart';
import 'services.dart' show Line, typed;

// What one person makes of the channels carries their face, what counts for the whole home a house.

OwnChannels? ownOf(Library lib) => lib is OwnChannels ? lib as OwnChannels : null;

/// Names, guides and times count for everybody: only an admin changes them.
bool mayName(Library lib) => lib is OwnChannels && lib.me.admin && lib.maySet;

Widget myFace(Library lib, double size) => ExcludeSemantics(child: Face.of(lib.me, size: size));
const house = Ic('home', size: 24, color: Hue.soft);

/// "Only you" or "Everyone here", over what belongs to them.
class Whose extends StatelessWidget {
  const Whose(this.text, this.mark, {super.key, this.pad = 14});
  final String text;
  final Widget mark;
  final double pad;
  @override
  Widget build(BuildContext context) => Padding(padding: EdgeInsets.fromLTRB(pad, 14, pad, 4), child: Row(children: [
    SizedBox.square(dimension: 26, child: Center(child: mark)), const SizedBox(width: 12), Semantics(header: true, child: Text(text, style: type(15, 600, Hue.soft)))]));
}

/// Does something with the channels, and says why it did not work.
Future<bool> did(BuildContext context, Future<void> what) async {
  try { await what; return true; } catch (e) { if (context.mounted) say(context, careWhy(e)); return false; }
}

/// A channel with what is on it now, and what can be done with it at the right.
class ChannelLine extends StatelessWidget {
  const ChannelLine(this.channel, this.guides, {super.key, this.end, this.button, this.onTap, this.label, this.checked, this.note});
  final Channel channel;
  final Guides guides;
  final Widget? end, button;
  final VoidCallback? onTap;
  final String? label, note;
  final bool? checked;
  static const high = 72.0;
  @override
  Widget build(BuildContext context) => Guided(channel, guides, builder: (context, g) {
    final now = note ?? g?.where((p) => p.on(guides.lib.now)).firstOrNull?.name ?? '';
    final row = SizedBox(height: high, child: Row(children: [
      MarkOf(channel, size: 46), const SizedBox(width: 16),
      Expanded(child: Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(channel.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600, careWhite, 22)),
        if (now.isNotEmpty) Text(now, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 500, Hue.soft, 20)),
      ])),
      if (end != null) Padding(padding: const EdgeInsets.only(left: 14), child: end),
    ]));
    final words = label ?? [channel.name, if (now.isNotEmpty) now].join(', ');
    return Row(children: [
      Expanded(child: onTap == null ? MergeSemantics(child: row) : Semantics(checked: checked, child: Press(label: words, onTap: onTap, radius: 14, child: row))),
      if (button != null) Padding(padding: const EdgeInsets.only(left: 12), child: button),
    ]);
  });
}

/// The row of a channel that was just hidden: it says so, and pressing it brings the channel back.
class GoneRow extends StatelessWidget {
  const GoneRow(this.channel, this.onUndo, {super.key, this.high = ChannelRow.high, this.lit = false});
  final Channel channel;
  final VoidCallback onUndo;
  final double high;
  final bool lit;
  @override
  Widget build(BuildContext context) => Semantics(liveRegion: true, child: Press(label: '${channel.name} is hidden, undo', onTap: onUndo, radius: 16, child: Container(
    height: high, padding: const EdgeInsets.symmetric(horizontal: 18), decoration: BoxDecoration(color: lit ? Hue.purple : const Color(0x1FFFFFFF), borderRadius: BorderRadius.circular(16)),
    child: Row(children: [
      const Ic('eye_off', size: 24), const SizedBox(width: 18),
      Expanded(child: Row(children: [Flexible(child: Text(channel.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600))), Text(' is hidden', style: type(17, 600))])), const SizedBox(width: 12),
      Text('Undo', style: type(17, 700)),
    ]))));
}

/// Ticks for the groups of one's own that a channel is in, and a new one.
Future<void> inGroup(BuildContext context, Library lib, Channel c, {Rect? beside}) =>
  side.panel<void>(context, label: 'In a group', beside: beside, build: (_) => _InGroup(lib, c));

class _InGroup extends StatefulWidget {
  const _InGroup(this.lib, this.channel);
  final Library lib;
  final Channel channel;
  @override
  State<_InGroup> createState() => _InGroupState();
}

class _InGroupState extends State<_InGroup> {
  late final own = ownOf(widget.lib)!;
  final has = <String, List<String>>{};
  @override
  void initState() { super.initState(); _load(); }
  Future<void> _load() async {
    for (final g in own.ownGroups.where((g) => !isView(g.id))) { try { has[g.id] = [for (final c in await own.ownChannels(g.id)) c.id]; } catch (_) {} }
    if (mounted) setState(() {});
  }

  Future<void> _turn(OwnGroup g) async {
    final l = has[g.id], id = widget.channel.id;
    if (l == null) return;
    setState(() => l.contains(id) ? l.remove(id) : l.add(id));
    if (!await did(context, own.putGroup(g.id, g.name, [...l])) && mounted) await _load();
  }

  @override
  Widget build(BuildContext context) => SingleChildScrollView(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    Padding(padding: const EdgeInsets.fromLTRB(14, 6, 14, 10), child: Row(children: [Flexible(child: Semantics(header: true, child: Text('In a group', style: type(20, 700)))), const SizedBox(width: 12), myFace(widget.lib, 28)])),
    for (final g in own.ownGroups) if (!isView(g.id)) if (has[g.id]?.contains(widget.channel.id) ?? false case final on)
      Semantics(checked: on, child: Press(label: g.name, onTap: () => _turn(g), child: Container(constraints: const BoxConstraints(minHeight: 54), padding: const EdgeInsets.symmetric(horizontal: 14), child: Row(children: [
        Tick(on), const SizedBox(width: 16), Expanded(child: Text(g.name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(17, 600)))])))),
    Press(label: 'New group', onTap: () async { await newGroup(context, widget.lib, [widget.channel.id]); await _load(); }, child: Container(constraints: const BoxConstraints(minHeight: 54), padding: const EdgeInsets.symmetric(horizontal: 14), child: Row(children: [
      const SizedBox(width: 26, child: Center(child: Ic('plus', size: 20))), const SizedBox(width: 16), Expanded(child: Text('New group', style: type(17, 600)))]))),
  ]));
}

/// Another name for everybody here.
Future<void> anotherName(BuildContext context, Library lib, Channel c) async {
  final own = ownOf(lib)!, s = await own.said(c.id).catchError((_) => null);
  if (s == null || !context.mounted) return;
  await typed(context, c.name, [('Name', s.name ?? c.name, false)], (l) async {
    final n = l.first.trim();
    await own.say(c.id, name: n.isEmpty || n == s.called ? null : n, guide: s.guide, shift: s.shift, gain: s.gain, past: s.past);
    return null;
  }, words: 'The service says ${s.called}', gone: s.name == null ? '' : 'As the service says', mark: house);
}

/// The page of it, from the groups of Live TV.
class HiddenScreen extends StatelessWidget {
  const HiddenScreen({super.key});
  @override
  Widget build(BuildContext context) => OwnPage('Hidden', face: myFace(LibraryOf.of(context), 44), child: SingleChildScrollView(padding: EdgeInsets.fromLTRB(10, 0, 10, 24 + MediaQuery.paddingOf(context).bottom), child: const Align(alignment: Alignment.topLeft, child: SizedBox(width: 640, child: HiddenPane()))));
}

/// Whether what this person hid opens only with the PIN.
bool hiddenLocked(Library lib) => lib.hasPin && lib.choice('hiddenpin', '').isNotEmpty;

/// What this person hid. Pressing a channel plays it, "Show again" brings it back.
class HiddenPane extends StatefulWidget {
  const HiddenPane({super.key});
  @override
  State<HiddenPane> createState() => _HiddenPaneState();
}

class _HiddenPaneState extends State<HiddenPane> {
  late final Library lib = LibraryOf.read(context);
  late final guides = Guides(lib);
  HiddenOnes? all;
  int turn = -1;
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    LibraryOf.of(context);
    if (ownOf(lib) case final o? when o.channelTurn != turn) { turn = o.channelTurn; _load(o); }
  }
  /// Without a PIN one is made first. Turning it off asks for it too.
  Future<void> _lock() async {
    final on = hiddenLocked(lib);
    if (!await (lib.hasPin ? askPin(context) : makePin(context)) || !mounted) return;
    lib.choose('hiddenpin', on ? '' : '1');
    setState(() {});
  }
  Future<void> _load(OwnChannels o) async { try { final l = await o.hidden(); if (mounted) setState(() => all = l); } catch (_) {} }

  @override
  Widget build(BuildContext context) {
    final l = all, own = ownOf(lib);
    if (l == null || own == null) return const SizedBox(height: 120);
    if (l.count == 0) return Text('You see all channels.', style: type(16, 500, Hue.soft));
    Widget again(String name, VoidCallback tap) => Semantics(label: 'Show $name again', button: true, excludeSemantics: true, onTap: tap, child: Pill('Show again', tap));
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      if (lib.me.admin || lib.hasPin) Line('lock', 'Ask for the PIN', said: 'Ask for the PIN, ${hiddenLocked(lib) ? 'on' : 'off'}', value: hiddenLocked(lib) ? 'On' : 'Off', onTap: _lock),
      for (final g in l.groups) SizedBox(height: ChannelLine.high, child: Row(children: [
        Container(width: 46, height: 46, alignment: Alignment.center, decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(12)), child: const Ic('layers', size: 24)), const SizedBox(width: 16),
        Expanded(child: Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(g.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600, careWhite, 22)), Text(many(g.count, 'channel'), style: type(15, 500, Hue.soft, 20))])),
        const SizedBox(width: 12), again(g.name, () => did(context, own.hideGroup(g.code, false))),
      ])),
      for (final c in l.channels) ChannelLine(c, guides, onTap: () => Go.play(context, channel: c), button: again(c.name, () => did(context, own.hide([c.id], false)))),
    ]);
  }
}
