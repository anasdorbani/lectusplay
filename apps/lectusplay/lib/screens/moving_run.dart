import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../faces.dart';
import '../go.dart';
import '../look.dart';
import '../moving.dart';
import '../parts.dart';
import 'care_parts.dart';
import 'devices.dart' show homeOf;
import 'lib_parts.dart';
import 'moving.dart' show MovingScreen;
import 'moving_who.dart';
import 'services.dart';
import 'sign_in.dart' show Turning;

/// How far it is, and what came. It goes on by itself when this page is closed.
class MovingRun extends StatefulWidget {
  const MovingRun({super.key});
  @override
  State<MovingRun> createState() => _MovingRunState();
}

class _MovingRunState extends State<MovingRun> {
  late final m = Moving(homeOf(LibraryOf.read(context)));
  MoveState? s;
  int left = 0;
  String wrong = '';
  Timer? again;

  @override
  void initState() { super.initState(); unawaited(_ask()); }
  @override
  void dispose() { again?.cancel(); super.dispose(); }

  Future<void> _ask() async {
    try {
      final now = await m.state(), l = now.on ? 0 : (await m.left()).length;
      if (!mounted) return;
      setState(() { s = now; left = l; wrong = ''; });
    } catch (e) { if (mounted) setState(() => wrong = careWhy(e)); }
    if (mounted && (s?.on ?? true)) again = Timer(const Duration(seconds: 1), _ask);
  }

  /// What stopped goes on where it was.
  Future<void> _goOn() async {
    if (await Navigator.of(context).push(MaterialPageRoute<bool>(builder: (_) => const WhoScreen())) == true && mounted) { setState(() => s = null); await _ask(); }
  }

  /// The login there is forgotten, and with it this end.
  Future<void> _over(void Function() then) async { try { await m.leave(); } catch (_) {} if (mounted) then(); }

  @override
  Widget build(BuildContext context) {
    final s = this.s;
    if (s == null) return LibPage('Bring everything', glow: true, [wrong.isEmpty ? const Padding(padding: EdgeInsets.only(top: 60), child: Center(child: Turning())) : Column(crossAxisAlignment: CrossAxisAlignment.start, spacing: 16, children: [Words(wrong), Pill('Try again', _ask)])]);
    return s.on ? _going(s) : _ended(s);
  }

  Widget _going(MoveState s) {
    final lib = LibraryOf.of(context), big = LibPage.big(context), at = s.people.where((c) => c.name == s.words).firstOrNull, size = big ? 116.0 : 92.0;
    Widget one(Came c) {
      final p = lib.people.where((p) => p.id == c.who).firstOrNull ?? Person(id: c.name, name: c.name);
      return Semantics(label: '${p.name}, ${(c.share * 100).round()} percent', child: ExcludeSemantics(child: AnimatedOpacity(opacity: c.share > 0 || c == at ? 1 : .45, duration: const Duration(milliseconds: 250), child: SizedBox(width: size + 34, child: Column(children: [
        SizedBox(width: size + 16, height: size + 16, child: Stack(alignment: Alignment.center, children: [
          SizedBox.expand(child: CircularProgressIndicator(value: c.share, strokeWidth: 3, color: Hue.lilac, backgroundColor: const Color(0x26FFFFFF), strokeCap: StrokeCap.round)), Face.of(p, size: size)])),
        const SizedBox(height: 14), Text(p.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 600)),
      ])))));
    }
    final words = at != null ? 'What ${lib.people.where((p) => p.id == at.who).firstOrNull?.name ?? at.name} watched' : s.words.isEmpty ? 'It begins' : s.words;
    final share = s.people.isEmpty ? 0.0 : s.people.fold(0.0, (a, c) => a + c.share) / s.people.length;
    return LibPage('Bring everything', head: false, glow: true, middle: true, most: double.infinity, [
      Column(children: [
        Wrap(alignment: WrapAlignment.center, spacing: 14, runSpacing: 26, children: [for (final c in s.people) one(c)]), const SizedBox(height: 34),
        Text(words, textAlign: TextAlign.center, style: type(big ? 34 : 26, 700, careWhite, big ? 44 : 34, -.4)), const SizedBox(height: 8),
        if (share > 0) Text('${(share * 100).floor()} %', style: type(17, 600)), const SizedBox(height: 16),
        const Text('This goes on by itself. You can close this page.', textAlign: TextAlign.center, style: TextStyle(fontFamily: 'Schibsted', fontSize: 15, color: Hue.soft, height: 1.35)), const SizedBox(height: 22),
        Pill('Stop', () => doing(context, m.stop())),
      ]),
      const SizedBox(height: 1),
    ]);
  }

  Widget _ended(MoveState s) {
    final big = LibPage.big(context), seen = s.sum((c) => c.seen), places = s.sum((c) => c.places), hearts = s.sum((c) => c.hearts), lists = s.sum((c) => c.lists);
    Widget row(String icon, String words) => MergeSemantics(child: Line(icon, words, end: const Ic('check', size: 22, color: Hue.good)));
    return LibPage(s.why.isEmpty ? 'Everything is here' : 'It stopped', glow: true, most: 640, note: 'You can do this again later. Nothing comes twice.',
      button: s.why.isEmpty ? primary('Start watching', () => _over(() => Navigator.of(context).popUntil((r) => r.isFirst)), height: big ? 52 : 56) : primary('Go on', _goOn, height: big ? 52 : 56), [
        if (s.why.isNotEmpty) Padding(padding: const EdgeInsets.only(bottom: 18), child: Words(s.why)),
        if (seen > 0) row('clock', '${thousands(seen)} movies and episodes seen'),
        if (places > 0) row('play', '${many(places, 'place')} to go on from'),
        if (hearts > 0) row('heart', '${many(hearts, 'title')} in My list'),
        if (lists > 0) row('list', many(lists, 'playlist')),
        if (s.collections > 0) row('layers', many(s.collections, 'collection')),
        if (s.why.isEmpty && seen + places + hearts + lists + s.collections == 0) const Words('There was nothing to bring.'),
        if (left > 0) Padding(padding: const EdgeInsets.only(top: 10), child: Two(const SizedBox(width: 24, child: Center(child: Dot(Health.wait))), '${many(left, 'title')} ${left == 1 ? 'is' : 'are'} not in your folders', 'Kept until the files are there', end: const Ic('right', size: 20, color: Hue.dim), onTap: () => Go.to(context, const NotHereScreen()))),
        for (final p in s.problems) Padding(padding: const EdgeInsets.only(top: 10), child: Words(p, dim: true)),
        const SizedBox(height: 10),
        Align(alignment: Alignment.centerLeft, child: Pill('From another server', () => _over(() => Navigator.of(context).pushReplacement(MaterialPageRoute<void>(builder: (_) => const MovingScreen()))))),
      ]);
  }
}

/// What is not in the folders of this home: it is kept, and comes as soon as the files are there.
class NotHereScreen extends StatefulWidget {
  const NotHereScreen({super.key});
  @override
  State<NotHereScreen> createState() => _NotHereState();
}

class _NotHereState extends State<NotHereScreen> {
  late final asked = Moving(homeOf(LibraryOf.read(context))).left();
  @override
  Widget build(BuildContext context) => FutureBuilder(future: asked, builder: (context, l) => LibPage('Not in your folders', glow: true, most: 760, [
    const Padding(padding: EdgeInsets.only(bottom: 16), child: Words('Put the file into a folder of the library, and its place is back.')),
    if (l.hasError) Words(careWhy(l.error!)) else if (!l.hasData) const Padding(padding: EdgeInsets.only(top: 40), child: Center(child: Turning()))
    else for (final x in l.data!.take(300)) Two(const Ic('film', color: Hue.dim), x.year > 0 ? '${x.name}, ${x.year}' : x.name, [x.whose.where((w) => w.isNotEmpty).take(3).join('. '), if (x.words.isNotEmpty && x.words != 'It is not in your folders.') x.words].where((s) => s.isNotEmpty).join('. ')),
    if ((l.data?.length ?? 0) > 300) Words('And ${thousands(l.data!.length - 300)} more.', dim: true),
  ]));
}
