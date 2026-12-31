import 'package:flutter/widgets.dart';

import '../data.dart';
import '../look.dart';
import '../parts.dart';
import '../record.dart';
import '../station.dart';
import 'taping.dart';

/// A library that can play what a channel showed before.
abstract interface class Replays { Future<Playing> replay(Channel channel, Programme programme); }

bool canReplay(Library lib, Channel c, Programme p) => lib is Replays && c.replayDays > 0 && !p.end.isAfter(lib.now) && lib.now.difference(p.start).inHours < c.replayDays * 24;

/// What is on now can be played from its start.
bool canRestart(Library lib, Channel c, Programme p) => lib is Replays && c.replayDays > 0 && p.on(lib.now);

/// The programmes of the channels seen so far.
class Guides {
  Guides(this.lib);
  final Library lib;
  final _got = <String, List<Programme>>{};
  final _asked = <String, Future<void>>{};
  List<Programme>? got(Channel c) { final g = _got[c.id]; return g != null && g.isNotEmpty && g.last.end.isBefore(lib.now) ? null : g; }
  /// Names, guides or times were changed.
  void forget() => _got.clear();
  Future<void> load(Channel c) => _asked[c.id] ??= _load(c);
  Future<void> _load(Channel c) async {
    try { _got[c.id] = [...await lib.guide(c)]..sort((a, b) => a.start.compareTo(b.start)); } catch (_) { _got[c.id] = const []; } finally { _asked.remove(c.id); }
  }
}

/// Loads the guide of [channel] when it comes on the screen.
class Guided extends StatefulWidget {
  const Guided(this.channel, this.guides, {super.key, required this.builder});
  final Channel channel;
  final Guides guides;
  final Widget Function(BuildContext, List<Programme>?) builder;
  @override
  State<Guided> createState() => _GuidedState();
}

class _GuidedState extends State<Guided> {
  @override
  void initState() { super.initState(); _load(); }
  @override
  void didUpdateWidget(Guided old) { super.didUpdateWidget(old); if (old.channel.id != widget.channel.id || widget.guides.got(widget.channel) == null) _load(); }
  Future<void> _load() async { if (widget.guides.got(widget.channel) != null) return; await widget.guides.load(widget.channel); if (mounted) setState(() {}); }
  @override
  Widget build(BuildContext context) => widget.builder(context, widget.guides.got(widget.channel));
}

/// A channel and what is on it now.
class ChannelRow extends StatelessWidget {
  const ChannelRow(this.channel, this.guides, {super.key, required this.on, required this.onTap, this.hold, this.numbered = false});
  static const high = 66.0, step = 70.0;
  final Channel channel;
  final Guides guides;
  final bool on, numbered;
  final VoidCallback onTap;
  final VoidCallback? hold;
  @override
  Widget build(BuildContext context) => Guided(channel, guides, builder: (_, g) {
    final p = g?.where((p) => p.on(guides.lib.now)).firstOrNull;
    return _Row(channel, channel.name, p?.name ?? '', label: [channel.name, ?p?.name].join(', '), on: on, onTap: onTap, hold: hold, end: numbered && channel.number > 0 ? '${channel.number}' : '', ink: Hue.dim, taped: plans.recording(channel) != null);
  });
}

/// A programme that was found: its title, its channel, and when it is on.
class AiringRow extends StatelessWidget {
  const AiringRow(this.airing, this.now, {super.key, required this.onTap, this.hold, this.set = false});
  final Airing airing;
  final DateTime now;
  final VoidCallback onTap;
  final VoidCallback? hold;

  /// There will be a reminder.
  final bool set;
  @override
  Widget build(BuildContext context) {
    final p = airing.programme, c = airing.channel, at = whenOn(p, now);
    return _Row(c, p.name, c.name, label: '${p.name}, ${c.name}, $at${set ? ', you will be reminded' : ''}', on: false, onTap: onTap, hold: hold, under: at, ink: set ? const Color(0xFFFFFFFF) : Hue.lilac);
  }
}

/// "Now", "21:15", "Tomorrow 14:00" or "Wed 19:30".
String whenOn(Programme p, DateTime now) {
  if (p.on(now)) return 'Now';
  final days = DateTime.utc(p.start.year, p.start.month, p.start.day).difference(DateTime.utc(now.year, now.month, now.day)).inDays;
  return days == 0 ? clock(p.start) : '${days == 1 ? 'Tomorrow' : const ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'][p.start.weekday - 1]} ${clock(p.start)}';
}

/// "Today", "Tomorrow", "Yesterday" or "Wed 30 Dec".
String dayName(DateTime t, DateTime now) {
  final n = DateTime.utc(t.year, t.month, t.day).difference(DateTime.utc(now.year, now.month, now.day)).inDays;
  return switch (n) { 0 => 'Today', 1 => 'Tomorrow', -1 => 'Yesterday', _ => '${const ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'][t.weekday - 1]} ${day(t).substring(0, day(t).length - 5)}' };
}

class _Row extends StatelessWidget {
  const _Row(this.channel, this.name, this.note, {required this.label, required this.on, required this.onTap, this.hold, this.end = '', this.under = '', required this.ink, this.taped = false});
  final Channel channel;
  final String name, note, end, under, label;
  final bool on, taped;
  final VoidCallback onTap;
  final VoidCallback? hold;
  final Color ink;
  @override
  Widget build(BuildContext context) => Press(label: label, chosen: on, onTap: onTap, hold: hold, radius: 18, child: AnimatedContainer(
    duration: const Duration(milliseconds: 200), curve: Curves.easeOut, height: ChannelRow.high, padding: const EdgeInsets.fromLTRB(10, 0, 14, 0), decoration: BoxDecoration(color: on ? const Color(0x9E7C3AED) : const Color(0x007C3AED), borderRadius: BorderRadius.circular(18)),
    child: Row(children: [
      MarkOf(channel, size: 46, plays: on), const SizedBox(width: 14),
      Expanded(child: Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Text(name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 600, const Color(0xFFFFFFFF), 21)),
        if (note.isNotEmpty) ...[const SizedBox(height: 2), Row(children: [
          Expanded(child: Text(note, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(14, 500, on ? const Color(0xFFE5DDF5) : Hue.dim, 18))),
          if (under.isNotEmpty) ...[const SizedBox(width: 10), Text(under, style: type(14, 600, ink, 18))],
        ])],
      ])),
      if (taped) const Padding(padding: EdgeInsets.only(left: 10), child: Dot(Hue.bad)),
      if (end.isNotEmpty) ...[const SizedBox(width: 12), Text(end, style: type(14, 600, on ? const Color(0xFFE5DDF5) : ink))],
    ])));
}

/// The programmes of one channel, with what is on now in purple.
class DayList extends StatelessWidget {
  const DayList(this.channel, this.guides, {super.key, required this.onPress, this.onMore, this.bottom = 0});
  final double bottom;
  final Channel channel;
  final Guides guides;
  final ValueChanged<Programme> onPress;
  final ValueChanged<Programme>? onMore;
  @override
  Widget build(BuildContext context) => Guided(channel, guides, builder: (_, g) {
    if (g == null) return const SizedBox.shrink();
    final lib = guides.lib, now = lib.now;
    if (g.isEmpty) return Padding(padding: const EdgeInsets.all(16), child: Text('${channel.name} sends no programme times.', style: type(16, 500, Hue.soft)));
    final i = g.indexWhere((p) => p.on(now));
    return ListView.builder(
      key: ValueKey(channel.id), controller: ScrollController(initialScrollOffset: i < 2 ? 0 : (i - 1) * 54), padding: EdgeInsets.only(bottom: 16 + (bottom > 0 ? bottom : MediaQuery.paddingOf(context).bottom)), itemExtent: 54, itemCount: g.length,
      itemBuilder: (_, i) => Padding(padding: const EdgeInsets.only(bottom: 2), child: _row(lib, g[i], now)));
  });

  Widget _row(Library lib, Programme p, DateTime now) {
    final on = p.on(now), past = !p.end.isAfter(now), replay = canReplay(lib, channel, p), remind = !on && !past, set = remind ? dotOf(channel, p) : null;
    return Press(
      label: ['${clock(p.start)}, ${p.name}', if (on) 'on now', if (replay) 'watch again', if (remind) set == null ? 'remind me' : set ? 'will be recorded' : 'you will be reminded'].join(', '), chosen: on, onTap: on || replay || remind ? () => onPress(p) : null, hold: onMore == null ? null : () => onMore!(p), radius: 16,
      child: Container(height: 52, padding: const EdgeInsets.symmetric(horizontal: 16), decoration: BoxDecoration(color: on ? const Color(0x6B7C3AED) : null, borderRadius: BorderRadius.circular(16)), child: Row(children: [
        ConstrainedBox(constraints: const BoxConstraints(minWidth: 56), child: Text(clock(p.start), style: type(15, 600, on ? const Color(0xFFFFFFFF) : past ? Hue.dim : Hue.lilac).copyWith(fontFeatures: const [FontFeature.tabularFigures()]))), const SizedBox(width: 18),
        Expanded(child: Text(p.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 600, past ? Hue.dim : const Color(0xFFFFFFFF)))),
        if (on) const Ic('play', size: 18) else if (replay) const Ic('restart', size: 20, color: Hue.dim) else if (set ?? false) const Dot(Hue.bad) else if (remind) Ic('bell', size: 20, color: set != null ? Hue.lilac : Hue.dim),
      ])));
  }
}

/// Red while something is recorded or will be, amber for a reminder.
class Dot extends StatelessWidget {
  const Dot(this.color, {super.key});
  final Color color;
  @override
  Widget build(BuildContext context) => Container(width: 12, height: 12, decoration: BoxDecoration(color: color, shape: BoxShape.circle));
}

/// The mark of a channel on the soft ground of its logo's own colour; what plays has a white line round it and a small play sign.
class MarkOf extends StatelessWidget {
  const MarkOf(this.channel, {super.key, required this.size, this.plays = false});
  final Channel channel;
  final double size;
  final bool plays;
  @override
  Widget build(BuildContext context) => ExcludeSemantics(child: Grounded(channel, builder: (_, g) {
    final c = channel, logo = c.logo.isNotEmpty, letter = Center(child: Text(c.name.isEmpty ? '' : c.name.characters.first, style: type(size * .46, 700, g.ink, size * .46)));
    final mark = Container(width: size, height: size, padding: EdgeInsets.all(logo ? size * .1 : 0), decoration: BoxDecoration(gradient: g.gradient, borderRadius: BorderRadius.circular(size * .25)),
      foregroundDecoration: plays ? BoxDecoration(borderRadius: BorderRadius.circular(size * .25), border: Border.all(color: const Color(0xFFFFFFFF), width: 3)) : null,
      child: logo ? Pic(c.logo, width: size * .8, clear: true, other: letter) : letter);
    return !plays ? mark : Stack(clipBehavior: Clip.none, children: [mark, Positioned(right: -4, bottom: -3, child: Container(width: size * .42, height: size * .42, alignment: Alignment.center, decoration: const BoxDecoration(color: Color(0xFFFFFFFF), shape: BoxShape.circle), child: Ic('play', size: size * .24, color: Hue.ink)))]);
  }));
}
