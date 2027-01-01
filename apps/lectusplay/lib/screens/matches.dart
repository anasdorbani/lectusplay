import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../live_data.dart';
import '../look.dart';
import '../parts.dart';
import '../record.dart';
import '../strip.dart';
import 'live_guide.dart';
import 'options.dart' show airingMenu;
import 'player_panel.dart';
import 'services.dart' show Line, Toggle;

Matches? matchesOf(Library lib) => lib is Matches ? lib as Matches : null;
bool tellsTeams(Library lib) => lib.choice('teamsbell', 'true') == 'true';

/// A team's colour: always the same one, on every device. No marks of clubs, those belong to them.
Color teamColor(String name) {
  const l = [0xFFA93B52, 0xFF2E4A8C, 0xFF2F6B4F, 0xFFA8660F, 0xFF3A6C88, 0xFF6D3BC4, 0xFF7A4A2B, 0xFF1F6F78, 0xFF8C3D7D, 0xFF5B6770];
  return Color(l[teamKey(name).codeUnits.fold(7, (a, c) => (a * 31 + c) & 0xFFFFFF) % l.length]);
}
String teamLetters(String name) {
  final w = [for (final x in name.split(RegExp(r'[\s\-.]+'))) if (x.isNotEmpty) x];
  return w.isEmpty ? '' : (w.length > 1 ? w[0].characters.first + w[1].characters.first : w[0].characters.take(2).toString()).toUpperCase();
}

/// Two sides of one picture, cut on a slant, each with the letters of its team. A race has one side.
class Duel extends StatelessWidget {
  const Duel(this.match, {super.key, required this.width, required this.height, this.radius = 14});
  final Game match;
  final double width, height, radius;
  @override
  Widget build(BuildContext context) {
    final m = match, z = height * .42, a = teamColor(m.home), b = teamColor(m.away);
    Widget letters(String s) => Expanded(child: Center(child: Text(teamLetters(s), maxLines: 1, textScaler: TextScaler.noScaling, style: type(z, 700, const Color(0xFFFFFFFF), z * 1.1, -z * .03))));
    return ExcludeSemantics(child: ClipRRect(borderRadius: BorderRadius.circular(radius), child: SizedBox(width: width, height: height, child: CustomPaint(
      // Two of one colour would be one field.
      painter: _Slant(a, m.away.isEmpty ? null : a == b ? Color.lerp(b, const Color(0xFF000000), .45)! : b), child: Row(children: [letters(m.home), if (m.away.isNotEmpty) letters(m.away)])))));
  }
}

class _Slant extends CustomPainter {
  const _Slant(this.a, this.b);
  final Color a;
  final Color? b;
  @override
  void paint(Canvas canvas, Size s) {
    canvas.drawRect(Offset.zero & s, Paint()..color = b ?? a);
    if (b == null) return;
    final x = s.width / 2, by = s.height * .16;
    canvas.drawPath(Path()..moveTo(0, 0)..lineTo(x + by, 0)..lineTo(x - by, s.height)..lineTo(0, s.height)..close(), Paint()..color = a);
    canvas.drawLine(Offset(x + by, -1), Offset(x - by, s.height + 1), Paint()..color = const Color(0xFF000000)..strokeWidth = (s.height / 40).clamp(2, 5));
  }
  @override
  bool shouldRepaint(_Slant old) => old.a != a || old.b != b;
}

/// "Since 19:45", "20:45"
String matchTime(Game m, DateTime now) => m.start == null ? '' : m.now(now) ? 'Since ${clock(m.start!)}' : clock(m.start!);
String matchPlace(Game m) => m.on.isEmpty ? '' : '${m.on.first.channel.name}${m.on.length > 1 ? ' and ${m.on.length - 1} more' : ''}';

/// A match as a card, with a line that shows how far it is.
class MatchCard extends StatelessWidget {
  const MatchCard(this.match, {super.key, required this.width, required this.onTap, this.mine = false, this.lit, this.node});
  final Game match;
  final double width;
  final VoidCallback onTap;
  final bool mine;
  final ValueChanged<bool>? lit;
  final FocusNode? node;
  static double below(BuildContext context) => 10 + MediaQuery.textScalerOf(context).scale(68);
  static double high(BuildContext context, double width) => (width / 2).roundToDouble() + below(context);
  @override
  Widget build(BuildContext context) {
    final m = match, now = LibraryOf.of(context).now, on = m.now(now), h = (width / 2).roundToDouble(), when = [matchTime(m, now), matchPlace(m)].where((s) => s.isNotEmpty).join('  ');
    return Press(label: [m.name, when, if (mine) 'your team'].join(', '), onTap: onTap, radius: 14, lit: lit, node: node, child: SizedBox(width: width, child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      SizedBox(height: h, child: Stack(children: [
        Duel(m, width: width, height: h),
        if (on && m.start != null) Positioned(left: 12, right: 12, bottom: 10, child: _far(now.difference(m.start!).inSeconds / m.stop!.difference(m.start!).inSeconds)),
        if (mine) const Positioned(right: 8, top: 8, child: DecoratedBox(decoration: BoxDecoration(color: Color(0x73000000), shape: BoxShape.circle), child: Padding(padding: EdgeInsets.all(7), child: Ic('heart_full', size: 16)))),
      ])),
      const SizedBox(height: 10),
      Text(m.home, maxLines: m.away.isEmpty ? 2 : 1, overflow: TextOverflow.ellipsis, style: type(17, 700, const Color(0xFFFFFFFF), 23)),
      if (m.away.isNotEmpty) Text(m.away, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 700, const Color(0xFFFFFFFF), 23)),
      Text(when, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 500, Hue.soft, 21)),
    ])));
  }

  static Widget _far(double part) => ClipRRect(borderRadius: BorderRadius.circular(2), child: SizedBox(height: 4, child: ColoredBox(color: const Color(0x52FFFFFF), child: FractionallySizedBox(alignment: Alignment.centerLeft, widthFactor: part.clamp(0, 1).toDouble(), child: const ColoredBox(color: Color(0xFFFFFFFF))))));
}

/// Plays what is on, on the best channel of it.
void playMatch(BuildContext context, Game m) {
  final now = LibraryOf.read(context).now, on = m.on.where((a) => m.start == null || a.programme.on(now)).firstOrNull ?? m.on.first;
  Go.play(context, channel: on.channel);
}

/// Which channels show it, and the teams to follow.
Future<void> matchSheet(BuildContext context, Game m, {Rect? beside}) {
  final lib = LibraryOf.read(context);
  return panel<void>(context, label: m.name, beside: beside, build: (inside) => ListenableBuilder(listenable: Listenable.merge([lib, plans]), builder: (_, _) {
    final now = lib.now, first = m.on.firstOrNull, later = m.start != null && !m.now(now), told = later && first != null && plans.reminded(first.channel, first.programme), side = matchesOf(lib);
    void go(VoidCallback then) { Navigator.of(inside).pop(); then(); }
    return SingleChildScrollView(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      LayoutBuilder(builder: (_, b) => Padding(padding: const EdgeInsets.fromLTRB(4, 4, 4, 14), child: Duel(m, width: b.maxWidth - 8, height: ((b.maxWidth - 8) * .42).roundToDouble()))),
      Padding(padding: const EdgeInsets.symmetric(horizontal: 14), child: Semantics(header: true, child: Text(m.name, maxLines: 3, overflow: TextOverflow.ellipsis, style: type(22, 700)))),
      Padding(padding: const EdgeInsets.fromLTRB(14, 2, 14, 8), child: Text([if (m.start != null) m.now(now) ? matchTime(m, now) : '${dayName(m.start!, now)} ${clock(m.start!)}', if (m.league.isNotEmpty) m.league else if (m.sport.isNotEmpty) m.sport].join(', '), style: type(15, 500, Hue.soft))),
      if (later && first != null) _Row(const Ic('bell', size: 22), told ? 'Don’t remind me' : 'Remind me', '', () => plans.remind(first.channel, first.programme, !told)),
      for (final a in m.on.take(30)) _Row(MarkOf(a.channel, size: 42), a.channel.name, m.start == null || a.programme.on(now) ? '' : a.programme.start == m.start ? '' : clock(a.programme.start),
        () => go(() => later ? airingMenu(context, a.channel, a.programme) : Go.play(context, channel: a.channel)), end: later ? null : 'play'),
      if (side != null && m.away.isNotEmpty) Padding(padding: const EdgeInsets.fromLTRB(8, 12, 8, 4), child: Wrap(spacing: 10, runSpacing: 10, children: [
        for (final t in [m.home, m.away]) if (side.teams.any((x) => teamKey(x) == teamKey(t)) case final on) _Follow(t, on, () { side.follow(t, !on); if (!on && tellsTeams(lib)) unawaited(tellTeams(lib)); })])),
    ]));
  }));
}

class _Row extends StatelessWidget {
  const _Row(this.lead, this.name, this.note, this.onTap, {this.end});
  final Widget lead;
  final String name, note;
  final String? end;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) => Press(label: [name, if (note.isNotEmpty) note].join(', '), onTap: onTap, radius: 16, child: Container(
    constraints: const BoxConstraints(minHeight: 58), padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6), child: Row(children: [
      SizedBox(width: 42, child: Center(child: lead)), const SizedBox(width: 14), Expanded(child: Text(name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(17, 600))),
      if (note.isNotEmpty) Text(note, style: type(15, 500, Hue.dim)), if (end != null) Ic(end!, size: 20, color: Hue.soft)])));
}

class _Teams extends StatelessWidget {
  const _Teams(this.onTap);
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) => Press(label: 'My teams', onTap: onTap, radius: 23, child: Container(height: 46, padding: const EdgeInsets.symmetric(horizontal: 18), decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(23)),
    child: Row(mainAxisSize: MainAxisSize.min, children: [const Ic('heart', size: 18), const SizedBox(width: 10), Text('My teams', style: type(16, 600))])));
}

class _Follow extends StatelessWidget {
  const _Follow(this.name, this.on, this.onTap);
  final String name;
  final bool on;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) => Press(label: on ? 'Don’t follow $name' : 'Follow $name', chosen: on, onTap: onTap, radius: 23, child: AnimatedContainer(
    duration: const Duration(milliseconds: 160), height: 46, padding: const EdgeInsets.symmetric(horizontal: 17), decoration: BoxDecoration(color: on ? const Color(0xFFFFFFFF) : Hue.glass, borderRadius: BorderRadius.circular(23)),
    child: Row(mainAxisSize: MainAxisSize.min, children: [Ic(on ? 'heart_full' : 'heart', size: 18, color: on ? Hue.ink : const Color(0xFFFFFFFF)), const SizedBox(width: 9), Flexible(child: Text(name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 600, on ? Hue.ink : const Color(0xFFFFFFFF))))])));
}

/// A reminder before each match of the teams this person follows.
Future<void> tellTeams(Library lib) async {
  final side = matchesOf(lib);
  if (side == null || side.teams.isEmpty || !tellsTeams(lib)) return;
  try {
    for (final m in await side.matches()) {
      if (m.start == null || !m.start!.isAfter(lib.now) || !m.has(side.teams)) continue;
      // On any channel of it is enough, also when somebody chose another one.
      if (m.on.any((a) => plans.of(a.channel, a.programme) != null) || _dropped.contains('${m.name}${m.start}')) continue;
      _dropped.add('${m.name}${m.start}');
      plans.remind(m.on.first.channel, m.on.first.programme, true);
    }
  } catch (_) { /* with the next guide */ }
}
/// What was set once: whoever takes a reminder back does not get it again.
final _dropped = <String>{};

/// Matches found in the guide, each once, with every channel that shows it.
class MatchesScreen extends StatefulWidget {
  const MatchesScreen({super.key});
  @override
  State<MatchesScreen> createState() => _MatchesState();
}

class _MatchesState extends State<MatchesScreen> {
  List<Game>? all;
  String sport = '';
  late final Timer _minute = Timer.periodic(const Duration(minutes: 1), (_) { if (mounted) setState(() {}); });
  @override
  void initState() { super.initState(); _minute; _load(); }
  @override
  void dispose() { _minute.cancel(); super.dispose(); }
  Future<void> _load() async {
    var l = const <Game>[];
    try { l = await matchesOf(LibraryOf.read(context))?.matches() ?? const []; } catch (_) { /* then there are none */ }
    if (mounted) setState(() => all = l);
  }

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), now = lib.now, side = matchesOf(lib), teams = side?.teams ?? const <String>[];
    final room = Room.of(context), safe = MediaQuery.paddingOf(context), broad = room == Room.wide || room == Room.desk, strip = broad && room.aside(MediaQuery.sizeOf(context));
    final sports = <String, int>{};
    for (final m in all ?? const <Game>[]) { if (m.sport.isNotEmpty) sports[m.sport] = (sports[m.sport] ?? 0) + 1; }
    final kinds = sports.keys.toList()..sort((a, b) => sports[b]!.compareTo(sports[a]!)), chosen = sports.containsKey(sport) ? sport : '';
    final l = [for (final m in all ?? const <Game>[]) if ((m.stop == null || m.stop!.isAfter(now)) && (chosen.isEmpty || m.sport == chosen)) m];
    bool mine(Game m) => m.has(teams);
    // Until early next morning it is still tonight.
    final night = DateTime(now.year, now.month, now.day + (now.hour < 5 ? 0 : 1), 5), first = [for (final m in l) if (m.start == null || m.start!.isBefore(night)) m], days = <String, List<Game>>{};
    first.sort((a, b) { int n(Game m) => (mine(m) ? 0 : 2) + (m.now(now) ? 0 : 1); final d = n(a) - n(b); return d != 0 ? d : (a.start ?? now).compareTo(b.start ?? now); });
    for (final m in l) { if (m.start != null && !m.start!.isBefore(night)) (days[dayName(m.start!, now)] ??= []).add(m); }
    final left = strip ? 104.0 + safe.left : broad ? 34.0 : room.side + safe.left, right = broad ? 56.0 : room.side + safe.right, wide = broad ? 296.0 : 252.0;
    void open(BuildContext at, Game m) { final b = at.findRenderObject()! as RenderBox; matchSheet(context, m, beside: room == Room.phone ? null : b.localToGlobal(Offset(b.size.width * .6, 0)) & Size(1, b.size.height)); }
    Widget name(String s) => Padding(padding: EdgeInsets.fromLTRB(left, 26, right, 12), child: Semantics(header: true, child: Text(s, style: type(20, 600))));
    Widget row(Game m) => Builder(builder: (at) {
      final when = [clock(m.start!), matchPlace(m)].join('  '), told = m.on.any((a) => plans.reminded(a.channel, a.programme));
      return Press(label: '${m.name}, $when${mine(m) ? ', your team' : ''}', onTap: () => open(at, m), radius: 16, child: Container(constraints: const BoxConstraints(minHeight: 74), padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8), child: Row(children: [
        Duel(m, width: 84, height: 48, radius: 10), const SizedBox(width: 16),
        Expanded(child: Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(m.name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(17, 600)), Text(when, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 500, Hue.soft))])),
        if (told) const Padding(padding: EdgeInsets.only(left: 10), child: Ic('bell', size: 20, color: Hue.soft)), if (mine(m)) const Padding(padding: EdgeInsets.only(left: 10), child: Ic('heart_full', size: 20)),
      ])));
    });
    Widget chip(String s, String value) => Padding(padding: const EdgeInsets.only(right: 8), child: Press(label: s, chosen: chosen == value, onTap: () => setState(() => sport = value), radius: 22, child: AnimatedContainer(
      duration: const Duration(milliseconds: 160), height: 44, alignment: Alignment.center, padding: const EdgeInsets.symmetric(horizontal: 18), decoration: BoxDecoration(color: chosen == value ? const Color(0xFFFFFFFF) : Hue.glass, borderRadius: BorderRadius.circular(22)),
      child: Text(s, style: type(15, 600, chosen == value ? Hue.ink : const Color(0xFFFFFFFF))))));
    void toTeams() => Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => const TeamsScreen()));
    final back = Round('back', 'Back', () => Navigator.of(context).maybePop()), title = Semantics(header: true, child: Text('Sport', style: type(broad ? 45 : 30, 700)));
    final page = CallbackShortcuts(bindings: {const SingleActivator(LogicalKeyboardKey.escape): () => Navigator.of(context).maybePop()}, child: Focus(autofocus: true, skipTraversal: true, child: ListenableBuilder(listenable: plans, builder: (context, _) => ListView(
      padding: EdgeInsets.fromLTRB(0, (broad ? 34 : 10) + safe.top, 0, 40 + safe.bottom), children: [
        Padding(padding: EdgeInsets.fromLTRB(left, 0, right, 0), child: broad
          ? Row(children: [if (!strip) Padding(padding: const EdgeInsets.only(right: 22), child: back), Expanded(child: title), if (side != null) _Teams(toTeams)])
          : Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, children: [back, if (side != null) Round('heart', 'My teams', toTeams)]), const SizedBox(height: 12), title])),
        if (kinds.length > 1) SingleChildScrollView(scrollDirection: Axis.horizontal, padding: EdgeInsets.fromLTRB(left, 18, right, 0), child: Row(children: [chip('All', ''), for (final k in kinds) chip(k, k)])),
        if (first.isNotEmpty) ...[
          name('On now and tonight'),
          SizedBox(height: MatchCard.high(context, wide) + 8, child: ListView.separated(scrollDirection: Axis.horizontal, clipBehavior: Clip.none, padding: EdgeInsets.fromLTRB(left, 0, right, 8), itemCount: first.length, separatorBuilder: (_, _) => SizedBox(width: broad ? 20 : 14),
            itemBuilder: (_, i) => Builder(builder: (at) => MatchCard(first[i], width: wide, mine: mine(first[i]), onTap: () => open(at, first[i]))))),
        ],
        for (final e in days.entries) ...[name(e.key), Padding(padding: EdgeInsets.fromLTRB(left - 12, 0, right - 12, 0), child: LayoutBuilder(builder: (_, b) {
          final two = b.maxWidth > 820, w = two ? (b.maxWidth - 24) / 2 : b.maxWidth;
          return Wrap(spacing: 24, children: [for (final m in e.value) SizedBox(width: w, child: row(m))]);
        }))],
        if (all == null) Padding(padding: EdgeInsets.fromLTRB(left, 30, right, 0), child: SizedBox(height: 148, child: Row(children: [for (var i = 0; i < (broad ? 3 : 1); i++) Padding(padding: const EdgeInsets.only(right: 20), child: SizedBox(width: wide, child: const Pulse()))])))
        else if (l.isEmpty) Padding(padding: EdgeInsets.fromLTRB(left, 40, right, 0), child: Text('No matches in the guide for the next days.', style: type(17, 500, Hue.soft))),
      ]))));
    return Scaffold(backgroundColor: const Color(0xFF000000), body: strip ? Beside(here: 'tv', child: page) : page);
  }
}

/// The teams this person follows.
class TeamsScreen extends StatefulWidget {
  const TeamsScreen({super.key});
  @override
  State<TeamsScreen> createState() => _TeamsState();
}

class _TeamsState extends State<TeamsScreen> {
  final text = TextEditingController();
  List<Game> all = const [];
  @override
  void initState() { super.initState(); text.addListener(() => setState(() {})); matchesOf(LibraryOf.read(context))?.matches().then((l) { if (mounted) setState(() => all = l); }, onError: (_) {}); }
  @override
  void dispose() { text.dispose(); super.dispose(); }

  void _add(Library lib, String name) {
    final n = name.trim();
    if (n.length < 2) return;
    matchesOf(lib)!.follow(n, true);
    text.clear();
    unawaited(tellTeams(lib));
  }

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), side = matchesOf(lib)!, teams = side.teams, now = lib.now, q = text.text.trim().toLowerCase(), safe = MediaQuery.paddingOf(context), broad = Room.of(context) != Room.phone;
    final known = {for (final m in all) for (final t in [m.home, if (m.away.isNotEmpty) m.away]) teamKey(t): t}, mine = {for (final t in teams) teamKey(t)};
    final found = q.length < 2 ? const <String>[] : [for (final e in known.entries) if (!mine.contains(e.key) && e.value.toLowerCase().contains(q)) e.value].take(6).toList();
    Widget mark(String t) => Container(width: 42, height: 42, alignment: Alignment.center, decoration: BoxDecoration(color: teamColor(t), borderRadius: BorderRadius.circular(11)), child: Text(teamLetters(t), textScaler: TextScaler.noScaling, style: type(18, 700)));
    String next(String t) { final m = all.where((m) => m.has([t]) && (m.stop == null || m.stop!.isAfter(now))).firstOrNull; return m == null ? 'No match in the guide' : [if (m.start != null) m.now(now) ? 'On now' : '${dayName(m.start!, now)} ${clock(m.start!)}', matchPlace(m)].join(', '); }
    Widget row(String t, String note, String label, VoidCallback onTap, {Widget? end}) => Row(children: [Expanded(child: Press(label: label, onTap: onTap, radius: 16, child: Container(constraints: const BoxConstraints(minHeight: 66), padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6), child: Row(children: [
      mark(t), const SizedBox(width: 16), Expanded(child: Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.start, children: [Text(t, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600)), if (note.isNotEmpty) Text(note, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 500, Hue.soft))]))])))), ?end]);
    return Scaffold(backgroundColor: const Color(0xFF000000), body: CallbackShortcuts(bindings: {const SingleActivator(LogicalKeyboardKey.escape): () => Navigator.of(context).maybePop()}, child: Align(alignment: Alignment.topCenter, child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 720), child: ListView(
      padding: EdgeInsets.fromLTRB(8 + safe.left, (broad ? 34 : 10) + safe.top, 8 + safe.right, 30 + safe.bottom), children: [
        Align(alignment: Alignment.centerLeft, child: Round('back', 'Back', () => Navigator.of(context).maybePop())),
        Padding(padding: const EdgeInsets.fromLTRB(12, 12, 12, 16), child: Semantics(header: true, child: Text('My teams', style: type(broad ? 45 : 30, 700)))),
        Container(height: 48, margin: const EdgeInsets.symmetric(horizontal: 12), padding: const EdgeInsets.symmetric(horizontal: 16), decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(24)), child: Row(children: [
          const Ic('search', size: 19), const SizedBox(width: 11), Expanded(child: Semantics(label: 'Add a team', child: TextField(controller: text, autocorrect: false, textInputAction: TextInputAction.done, onSubmitted: (s) => _add(lib, s), cursorColor: Hue.lilac, style: type(16, 600), decoration: InputDecoration.collapsed(hintText: 'Add a team', hintStyle: type(16, 500, Hue.soft))))),
        ])),
        const SizedBox(height: 10),
        for (final t in found) row(t, next(t), 'Follow $t', () => _add(lib, t), end: const Padding(padding: EdgeInsets.only(right: 16), child: Ic('plus', size: 22, color: Hue.soft))),
        if (q.length > 1 && !known.containsKey(teamKey(q)) && !mine.contains(teamKey(q))) row(text.text.trim(), 'Not in the guide right now', 'Follow ${text.text.trim()}', () => _add(lib, text.text), end: const Padding(padding: EdgeInsets.only(right: 16), child: Ic('plus', size: 22, color: Hue.soft))),
        if (q.length < 2) ...[
          for (final t in teams) Builder(builder: (_) {
            final m = all.where((m) => m.has([t]) && (m.stop == null || m.stop!.isAfter(now))).firstOrNull;
            return row(t, next(t), '$t, ${next(t)}', () { if (m != null) matchSheet(context, m); }, end: Round('trash', 'Don’t follow $t', () => side.follow(t, false), inner: 20, color: const Color(0x00000000)));
          }),
          if (teams.isEmpty) Padding(padding: const EdgeInsets.fromLTRB(12, 20, 12, 10), child: Text('Type the name of a team. Its matches stand first on Home and in Sport.', style: type(17, 500, Hue.soft, 25))),
          const SizedBox(height: 8),
          Padding(padding: const EdgeInsets.symmetric(horizontal: 12), child: Line('bell', 'Remind me before each match', said: 'Remind me before each match, ${tellsTeams(lib) ? 'on' : 'off'}', end: Toggle(tellsTeams(lib)), onTap: () { lib.choose('teamsbell', tellsTeams(lib) ? 'false' : 'true'); unawaited(tellTeams(lib)); })),
        ],
      ])))));
  }
}
