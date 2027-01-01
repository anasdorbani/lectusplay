import 'dart:async';
import 'dart:math' show sqrt;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../scores.dart';
import '../go.dart';
import '../home_sync.dart' show alone;
import '../live_data.dart';
import '../look.dart';
import '../parts.dart';
import '../record.dart';
import '../sport_art.dart';
import '../strip.dart';
import 'live.dart' show LiveScreen;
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
  const Duel(this.match, {super.key, required this.width, required this.height, this.radius = 14, this.bare = false});

  /// Only the colours: words stand on it.
  final bool bare;
  final Game match;
  final double width, height, radius;
  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: Listenable.merge([sportArt, scores]), builder: (_, _) {
    final m = match, z = height * .22, told = height < 90 ? null : scores.of(m), score = told != null && told.begun ? '${told.home} - ${told.away}' : '', k = sportArt.look(m), duel = m.away.isNotEmpty, a = Color(k.one ?? teamColor(m.home).toARGB32()), b = Color(k.two ?? teamColor(m.away).toARGB32());
    // Without badges, two players have the picture of their sport too, rather than letters.
    final scene = k.back.isNotEmpty && (!duel || k.home.isEmpty && k.away.isEmpty);
    Widget side(String name, String badge) {
      // Who has no badge gets a shield with the letters, so that every card looks alike.
      final letters = CustomPaint(painter: const _Crest(), child: SizedBox(width: height * .5, height: height * .56, child: Padding(padding: EdgeInsets.only(bottom: height * .05), child: Center(child: Text(teamLetters(name), maxLines: 1, textScaler: TextScaler.noScaling, style: type(z, 700, const Color(0xFFFFFFFF), z * 1.1))))));
      return Expanded(child: Center(child: badge.isNotEmpty ? SizedBox(width: height * .54, height: height * .54, child: Pic(badge, width: height * .54, clear: true, wait: const SizedBox.shrink(), other: Center(child: letters)))
        : scene ? const SizedBox.shrink() : letters));
    }
    return ExcludeSemantics(child: ClipRRect(borderRadius: BorderRadius.circular(radius), child: SizedBox(width: width, height: height, child: Stack(fit: StackFit.expand, children: [
      // Two of one colour would be one field.
      CustomPaint(painter: _Blend(a, !duel ? null : near(a, b) ? Color.lerp(b, const Color(0xFF000000), .5)! : b)),
      if (scene) Pic(k.back, width: width),
      const DecoratedBox(decoration: BoxDecoration(gradient: LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter, colors: [Color(0x14FFFFFF), Color(0x00000000), Color(0x66000000)]))),
      if (!bare) Row(children: [side(m.home, k.home), if (duel && score.isNotEmpty) Text(score, maxLines: 1, textScaler: TextScaler.noScaling, style: type(score.length > 6 ? height * .15 : height * .2, 800, const Color(0xFFFFFFFF))), if (duel) side(m.away, k.away)]),
    ]))));
  });
  static bool near(Color a, Color b) => (a.r - b.r).abs() + (a.g - b.g).abs() + (a.b - b.b).abs() < .24;
}

/// "LIVE", or when it begins.
class LiveMark extends StatelessWidget {
  const LiveMark(this.match, this.now, {super.key});
  final Game match;
  final DateTime now;
  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: scores, builder: (_, _) { final s = scores.of(match), on = s?.live ?? match.start != null && match.now(now);      // a channel's name alone does not tell whether it is on
       return ExcludeSemantics(child: DecoratedBox(decoration: BoxDecoration(color: on ? const Color(0xFFE5263A) : const Color(0x99000000), borderRadius: BorderRadius.circular(7)),
    child: Padding(padding: const EdgeInsets.fromLTRB(8, 2, 8, 3), child: Text(s != null && s.minute.isNotEmpty ? s.minute : on ? 'LIVE' : match.start == null ? 'Event' : clock(match.start!), textScaler: TextScaler.noScaling, style: type(13, 700, const Color(0xFFFFFFFF), 18))))); });
}

class _Crest extends CustomPainter {
  const _Crest();
  @override
  void paint(Canvas canvas, Size s) {
    final w = s.width, h = s.height, p = Path()..moveTo(0, h * .08)..quadraticBezierTo(w / 2, -h * .02, w, h * .08)..lineTo(w, h * .52)..cubicTo(w, h * .78, w * .72, h * .9, w / 2, h)..cubicTo(w * .28, h * .9, 0, h * .78, 0, h * .52)..close();
    canvas..drawPath(p, Paint()..color = const Color(0x33FFFFFF))..drawPath(p, Paint()..color = const Color(0xFFFFFFFF)..style = PaintingStyle.stroke..strokeWidth = (h * .03).clamp(1, 4));
  }
  @override
  bool shouldRepaint(_Crest old) => false;
}

/// The colours of two teams, running into each other.
class _Blend extends CustomPainter {
  const _Blend(this.a, this.b);
  final Color a;
  final Color? b;

  /// Mixed as light is, so that the middle of two colours is not mud.
  static Color mix(Color a, Color b, double t) {
    double m(double x, double y) => sqrt(x * x * (1 - t) + y * y * t);
    return Color.from(alpha: 1, red: m(a.r, b.r), green: m(a.g, b.g), blue: m(a.b, b.b));
  }

  @override
  void paint(Canvas canvas, Size s) {
    final all = Offset.zero & s, c = b;
    if (c == null) { canvas.drawRect(all, Paint()..color = a); return; }
    canvas.drawRect(all, Paint()..shader = LinearGradient(begin: const Alignment(-1, -.5), end: const Alignment(1, .5), stops: const [.16, .33, .5, .67, .84], colors: [a, mix(a, c, .16), mix(a, c, .5), mix(a, c, .84), c]).createShader(all));
    // A light of its own behind each side: from above on the left, from below on the right.
    for (final (x, y, k) in [(.16, 0.0, a), (.84, 1.0, c)]) {
      final l = Color.lerp(k, const Color(0xFFFFFFFF), .3)!;
      canvas.drawRect(all, Paint()..shader = RadialGradient(colors: [l.withValues(alpha: .6), l.withValues(alpha: 0)]).createShader(Rect.fromCircle(center: Offset(s.width * x, s.height * y), radius: s.width * .46)));
    }
  }
  @override
  bool shouldRepaint(_Blend old) => old.a != a || old.b != b;
}

/// "Since 19:45", "20:45"
String matchTime(Game m, DateTime now) => m.start == null ? '' : m.now(now) ? 'Since ${clock(m.start!)}' : clock(m.start!);
/// What to call a channel that is there for one event, which its name says all over again: "EV 22".
String eventChannel(String name) {
  if (RegExp(r'^.{0,16}?\b(?:ev|evt|event|ppv) \d+\b', caseSensitive: false).firstMatch(name) case final n? when name.length > n.end + 6) return n[0]!.trim();
  final i = name.indexOf(RegExp('[|:]'));
  return i > 2 && i < 24 && name.length > 24 && RegExp(r' v| @ |20\d\d-\d\d-\d\d \d\d:', caseSensitive: false).hasMatch(name) ? name.substring(0, i).trim() : name;
}
/// A match that the guide and the name of a channel call differently is one match, when the scoreboard says so.
List<Game> once(List<Game> all) {
  final out = <Game>[], had = Map<Score, int>.identity();
  for (final m in all) {
    final s = scores.of(m)?.match, i = s == null ? null : had[s];
    if (i == null) { if (s != null) had[s] = out.length; out.add(m); continue; }
    final a = out[i], of = a.start != null || m.start == null ? a : m, more = identical(of, a) ? m : a;
    out[i] = Game(of.home, of.away, league: of.league, sport: of.sport, start: of.start, stop: of.stop, on: [...of.on, ...more.on]);
  }
  return out;
}

String matchPlace(Game m) => m.on.isEmpty ? '' : '${eventChannel(m.on.first.channel.name)}${m.on.length > 1 ? ' and ${m.on.length - 1} more' : ''}';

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
        Positioned(left: 10, top: 10, child: LiveMark(m, now)),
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
  const MatchesScreen({super.key, this.channels});

  /// As the front of Live TV: how one gets to all channels.
  final VoidCallback? channels;
  @override
  State<MatchesScreen> createState() => _MatchesState();
}

class _MatchesState extends State<MatchesScreen> {
  /// What is on as cards, those played this minute first and those that ended last; what comes today by competition, or by sport while all are shown.
  (List<Game>, Map<String, List<Game>>) _sorted(List<Game> today, DateTime now, String chosen) {
    if (widget.channels == null) return (today, const {});
    int n(Game m) => switch (scores.of(m)) { null => 1, final s => s.live ? 0 : s.over ? 3 : 2 };
    bool on(Game m) => scores.of(m)?.live ?? m.start != null && m.now(now);
    final live = [for (final m in today) if (on(m)) m], ranks = {for (final m in live) m: n(m)}, cups = <String, List<Game>>{}, rest = <Game>[];
    live.sort((a, b) => ranks[a]! - ranks[b]!);
    final named = [for (final m in today) if (!on(m) && m.now(now)) m];      // only the name of a channel tells of it, and not when
    for (final m in today) {
      if (on(m) || m.now(now)) continue;
      final s = scores.of(m), cup = chosen.isEmpty ? m.sport : s != null && s.league.isNotEmpty ? s.league : m.league;
      if (cup.isEmpty) { rest.add(m); } else { (cups[cup] ??= []).add(m); }
    }
    return (live, {if (cups.length == 1 && rest.isEmpty) 'Later today': cups.values.first else ...cups, if (rest.isNotEmpty) 'Later today': rest, if (named.isNotEmpty) 'Event channels': named});
  }
  List<Game>? all;
  String sport = '';
  late final Timer _minute = Timer.periodic(const Duration(minutes: 1), (_) { if (mounted) { setState(() {}); _stand(); } });
  void _stand() => unawaited(scores.load(all ?? const [], allowed: LibraryOf.read(context).choice('scores', 'true') == 'true'));
  @override
  void initState() { super.initState(); _minute; _load(); }
  @override
  void dispose() { _minute.cancel(); super.dispose(); }
  Future<void> _load() async {
    var l = const <Game>[];
    try { l = await matchesOf(LibraryOf.read(context))?.matches() ?? const []; } catch (_) { /* then there are none */ }
    if (!mounted) return;
    setState(() => all = l);
    _stand();
    sportArt.want(l.take(60), allowed: LibraryOf.read(context).choice('sportart', 'true') == 'true');
  }

  @override
  Widget build(BuildContext context) {
    final front = widget.channels != null;
    final lib = LibraryOf.of(context), now = lib.now, side = matchesOf(lib), teams = side?.teams ?? const <String>[];
    final room = Room.of(context), safe = MediaQuery.paddingOf(context), broad = room == Room.wide || room == Room.desk, strip = broad && room.aside(MediaQuery.sizeOf(context));
    final sports = <String, int>{};
    for (final m in all ?? const <Game>[]) { if (m.sport.isNotEmpty) sports[m.sport] = (sports[m.sport] ?? 0) + 1; }
    final kinds = sports.keys.toList()..sort((a, b) => sports[b]!.compareTo(sports[a]!)), chosen = sports.containsKey(sport) ? sport : '';
    final l = [for (final m in once(all ?? const [])) if ((m.stop == null || m.stop!.isAfter(now)) && (chosen.isEmpty || m.sport == chosen)) m];
    bool mine(Game m) => m.has(teams);
    // Until early next morning it is still tonight.
    final night = DateTime(now.year, now.month, now.day + (now.hour < 5 ? 0 : 1), 5), first = [for (final m in l) if (m.start == null || m.start!.isBefore(night)) m], days = <String, List<Game>>{};
    first.sort((a, b) { int n(Game m) => (mine(m) ? 0 : 2) + (m.now(now) ? 0 : 1); final d = n(a) - n(b); return d != 0 ? d : (a.start ?? now).compareTo(b.start ?? now); });
    for (final m in l) { if (m.start != null && !m.start!.isBefore(night)) (days[dayName(m.start!, now)] ??= []).add(m); }
    final left = strip ? 104.0 + safe.left : broad ? 34.0 : room.side + safe.left, right = broad ? 56.0 : room.side + safe.right, wide = broad ? 296.0 : 252.0;
    void open(BuildContext at, Game m) { final b = at.findRenderObject()! as RenderBox; matchSheet(context, m, beside: room == Room.phone ? null : b.localToGlobal(Offset(b.size.width * .6, 0)) & Size(1, b.size.height)); }
    Widget name(String s) => Padding(padding: EdgeInsets.fromLTRB(left, 26, right, 12), child: Semantics(header: true, child: Text(s, style: type(20, 600))));
    // As on a board of results: when or which minute, the two sides with their signs, and how it stands.
    Widget row(Game m) => Builder(builder: (at) {
      final s = scores.of(m), k = sportArt.look(m), when = m.start == null ? '' : clock(m.start!), where = matchPlace(m), told = m.on.any((a) => plans.reminded(a.channel, a.programme));
      Widget side(String n, String sign, String points, bool lost) => SizedBox(height: 26, child: Row(children: [
        SizedBox(width: 22, height: 22, child: sign.isEmpty ? DecoratedBox(decoration: BoxDecoration(color: teamColor(n), borderRadius: BorderRadius.circular(6)), child: Center(child: Text(teamLetters(n), textScaler: TextScaler.noScaling, style: type(9, 700)))) : Pic(sign, width: 22, clear: true, wait: const SizedBox.shrink())),
        const SizedBox(width: 11), Expanded(child: Text(n, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 600, lost ? Hue.soft : const Color(0xFFFFFFFF)))),
        if (points.isNotEmpty) Padding(padding: const EdgeInsets.only(left: 10), child: Text(points, style: type(17, 700, lost ? Hue.soft : const Color(0xFFFFFFFF)))),
      ]));
      final begun = s != null && s.begun, a = int.tryParse(s?.home ?? ''), b = int.tryParse(s?.away ?? ''), over = s != null && s.over && a != null && b != null;
      return Press(label: [m.name, if (begun) '${s.home} - ${s.away}', if (begun) s.minute else when, where, if (mine(m)) 'your team'].where((x) => x.isNotEmpty).join(', '), onTap: () => open(at, m), radius: 16, child: Container(
        constraints: const BoxConstraints(minHeight: 84), padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8), child: Row(children: [
          SizedBox(width: 58, child: Text(begun ? s.minute : when, maxLines: 2, style: type(15, 600, s != null && s.live ? const Color(0xFFFF5D6C) : Hue.soft))),
          Expanded(child: Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.start, children: [
            side(m.home, k.home, begun ? s.home : '', over && a < b), if (m.away.isNotEmpty) side(m.away, k.away, begun ? s.away : '', over && b < a),
            Text(where, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(13, 500, Hue.soft)),
          ])),
          if (told) const Padding(padding: EdgeInsets.only(left: 14), child: Ic('bell', size: 20, color: Hue.soft)), if (mine(m)) const Padding(padding: EdgeInsets.only(left: 14), child: Ic('heart_full', size: 20)),
        ])));
    });
    Widget lines(List<Game> l) => Padding(padding: EdgeInsets.fromLTRB(left - 12, 0, right - 12, 0), child: LayoutBuilder(builder: (_, b) {
      final two = b.maxWidth > 820, w = two ? (b.maxWidth - 24) / 2 : b.maxWidth;
      return Wrap(spacing: 24, children: [for (final m in l) SizedBox(width: w, child: row(m))]);
    }));
    Widget chip(String s, String value) => Padding(padding: const EdgeInsets.only(right: 8), child: Press(label: s, chosen: chosen == value, onTap: () => setState(() => sport = value), radius: 22, child: AnimatedContainer(
      duration: const Duration(milliseconds: 160), height: 44, alignment: Alignment.center, padding: const EdgeInsets.symmetric(horizontal: 18), decoration: BoxDecoration(color: chosen == value ? const Color(0xFFFFFFFF) : Hue.glass, borderRadius: BorderRadius.circular(22)),
      child: Text.rich(TextSpan(text: s, children: [TextSpan(text: '  ${value.isEmpty ? all!.length : sports[value]}', style: TextStyle(color: chosen == value ? const Color(0xFF6B6672) : Hue.soft))]), style: type(15, 600, chosen == value ? Hue.ink : const Color(0xFFFFFFFF))))));
    void toTeams() => Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => const TeamsScreen()));
    final back = front ? Pill('All channels', widget.channels!) : Round('back', 'Back', () => Navigator.of(context).maybePop()), title = Semantics(header: true, child: Text(front ? 'Live' : 'Sport', style: type(broad ? 45 : 30, 700)));
    final page = CallbackShortcuts(bindings: {const SingleActivator(LogicalKeyboardKey.escape): () => Navigator.of(context).maybePop()}, child: Focus(autofocus: true, skipTraversal: true, child: ListenableBuilder(listenable: Listenable.merge([plans, scores, sportArt]), builder: (context, _) { final (live, cups) = _sorted(first, now, chosen); return ListView(
      padding: EdgeInsets.fromLTRB(0, (broad ? 34 : 10) + safe.top, 0, 40 + safe.bottom), children: [
        Padding(padding: EdgeInsets.fromLTRB(left, 0, right, 0), child: broad
          ? Row(children: [if (!strip && !front) Padding(padding: const EdgeInsets.only(right: 22), child: back), Expanded(child: title), if (front) Padding(padding: const EdgeInsets.only(right: 12), child: back), if (side != null) _Teams(toTeams)])
          : Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, children: [back, if (side != null) Round('heart', 'My teams', toTeams)]), const SizedBox(height: 12), title])),
        if (kinds.length > 1) SingleChildScrollView(scrollDirection: Axis.horizontal, padding: EdgeInsets.fromLTRB(left, 18, right, 0), child: Row(children: [chip('All', ''), for (final k in kinds) chip(k, k)])),
        if (front && first.isNotEmpty) Padding(padding: EdgeInsets.fromLTRB(left, 20, right, 0), child: Builder(builder: (at) => LiveHead(first.first, high: broad ? 380 : 250, onMore: () => open(at, first.first)))),
        if (live.isNotEmpty) ...[
          name(front ? 'Live now' : 'On now and tonight'),
          SizedBox(height: MatchCard.high(context, wide) + 8, child: ListView.separated(scrollDirection: Axis.horizontal, clipBehavior: Clip.none, padding: EdgeInsets.fromLTRB(left, 0, right, 8), itemCount: live.length, separatorBuilder: (_, _) => SizedBox(width: broad ? 20 : 14),
            itemBuilder: (_, i) => Builder(builder: (at) => MatchCard(live[i], width: wide, mine: mine(live[i]), onTap: () => open(at, live[i]))))),
        ],
        for (final e in cups.entries) ...[name(e.key), lines(e.value)],
        for (final e in days.entries) ...[name(e.key), lines(e.value)],
        if (all == null) Padding(padding: EdgeInsets.fromLTRB(left, 30, right, 0), child: SizedBox(height: 148, child: ListView(scrollDirection: Axis.horizontal, physics: const NeverScrollableScrollPhysics(), children: [for (var i = 0; i < (broad ? 3 : 1); i++) Padding(padding: const EdgeInsets.only(right: 20), child: SizedBox(width: wide, child: const Pulse()))])))
        else if (l.isEmpty) Padding(padding: EdgeInsets.fromLTRB(left, 40, right, 0), child: Text('No matches in the guide for the next days.', style: type(17, 500, Hue.soft))),
      ]); })));
    return Scaffold(backgroundColor: const Color(0xFF000000), body: strip && !front ? Beside(here: 'tv', child: page) : page);
  }
}

/// What is live now, large: its picture, and one press to watch it.
class LiveHead extends StatelessWidget {
  const LiveHead(this.match, {super.key, required this.high, required this.onMore});
  final Game match;
  final double high;
  final VoidCallback onMore;
  @override
  Widget build(BuildContext context) {
    final m = match, now = LibraryOf.of(context).now, on = m.now(now);
    return ListenableBuilder(listenable: Listenable.merge([sportArt, scores]), builder: (_, _) => LayoutBuilder(builder: (_, b) {
      final s = scores.of(m), k = sportArt.look(m), back = k.back, wide = b.maxWidth > 900, z = high * (wide ? .4 : .26);
      return ClipRRect(borderRadius: BorderRadius.circular(20), child: SizedBox(height: high, child: Stack(fit: StackFit.expand, children: [
        if (back.isEmpty) Duel(m, width: b.maxWidth, height: high, radius: 0, bare: true) else Pic(back, width: b.maxWidth),
        const DecoratedBox(decoration: BoxDecoration(gradient: LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter, stops: [.2, 1], colors: [Color(0x00000000), Color(0xE6000000)]))),
        if (k.home.isNotEmpty || k.away.isNotEmpty) Positioned(right: wide ? 56 : 20, top: wide ? (high - z) / 2 : 18, child: ExcludeSemantics(child: Row(children: [for (final x in [k.home, k.away]) if (x.isNotEmpty) Padding(padding: EdgeInsets.only(left: z * .28), child: SizedBox(width: z, height: z, child: Pic(x, width: z, clear: true, other: const SizedBox.shrink())))]))),
        Padding(padding: const EdgeInsets.all(22), child: Column(mainAxisAlignment: MainAxisAlignment.end, crossAxisAlignment: CrossAxisAlignment.start, children: [
          LiveMark(m, now), const SizedBox(height: 10),
          Text(m.name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(high > 300 ? 40 : 26, 700)),
          Text([if (s != null && s.begun) '${s.home} - ${s.away}', if (s != null && s.league.isNotEmpty) s.league else if (m.league.isNotEmpty) m.league, matchPlace(m)].where((s) => s.isNotEmpty).join(', '), maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 500, Hue.soft)),
          const SizedBox(height: 14),
          Row(children: [if (on) ...[MainButton('Watch', () => playMatch(context, m), height: 46), const SizedBox(width: 10)], Flexible(child: Pill(on ? 'More' : 'Remind me', onMore))]),
        ])),
      ])));
    }));
  }
}

/// Live TV as it opens: what is live, when the guide knows of anything today; otherwise all channels.
class LiveFront extends StatefulWidget {
  const LiveFront({super.key});
  @override
  State<LiveFront> createState() => _LiveFrontState();
}

class _LiveFrontState extends State<LiveFront> {
  bool? events;
  bool _any = false;
  @override
  void didChangeDependencies() { super.didChangeDependencies(); if (events == null) unawaited(_look()); }
  Future<void> _look() async {
    final lib = LibraryOf.read(context);
    if (lib.choice('livefirst', alone ? 'false' : 'true') != 'true') { if (mounted) setState(() => events ??= false); return; }
    final end = lib.now.add(const Duration(hours: 12)), reads = (matchesOf(lib)?.matches() ?? Future.value(const <Game>[])).then((l) => l.any((m) => m.start == null || m.start!.isBefore(end))).catchError((_) => false);
    // A guide that takes longer: first the channels, which show the way here as soon as it is read.
    final soon = await reads.timeout(const Duration(seconds: 2), onTimeout: () => false);
    if (mounted) setState(() { _any = soon; events ??= soon; });
    final any = soon || await reads;
    if (mounted && any != _any) setState(() => _any = any);
  }
  @override
  Widget build(BuildContext context) => switch (events) {
    true => MatchesScreen(channels: () => setState(() => events = false)),
    _ when events == null && LibraryOf.read(context).choice('livefirst', alone ? 'false' : 'true') == 'true' => const SizedBox.expand(),
    _ => LiveScreen(events: _any ? () => setState(() => events = true) : null),
  };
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
