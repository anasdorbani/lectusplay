import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../care.dart';
import '../data.dart';
import '../engine.dart' show deck;
import '../faces.dart';
import '../go.dart';
import '../home_sync.dart' show Homes;
import '../look.dart';
import '../parts.dart';
import '../start.dart';
import '../thing.dart';
import '../together.dart';
import 'care_guests.dart' show sharedOf, shareTitle;
import 'devices.dart' show homeOf;
import 'music_bar.dart';
import 'play_on.dart';
import 'player.dart' show PlayerScreen;
import 'player_line.dart' show Waiting;
import 'player_panel.dart' show SidePage;
import 'remote_now.dart' show barFoot;

const _white = Color(0xFFFFFFFF);

/// "Noor", "Noor and Alex", "Noor, Alex and Kim".
String named(List<String> l) => l.length < 2 ? l.join() : '${l.sublist(0, l.length - 1).join(', ')} and ${l.last}';
Person? _person(Library lib, String who) => lib.people.where((p) => p.id == who).firstOrNull;

/// What somebody in a room is called; a guest has the name they typed.
String nameIn(Library lib, TheRoom? r, String who) => _person(lib, who)?.name ?? r?.people.where((p) => p.who == who && p.name.isNotEmpty && p.who.startsWith('g')).firstOrNull?.name ?? 'A guest';

/// Somebody's face, also that of a guest.
class WhoFace extends StatelessWidget {
  const WhoFace(this.who, this.size, {super.key});
  final String who;
  final double size;
  @override
  Widget build(BuildContext context) {
    final p = _person(LibraryOf.of(context), who);
    return p != null ? Face.of(p, size: size) : Container(width: size, height: size, alignment: Alignment.center, decoration: const BoxDecoration(color: Hue.here, shape: BoxShape.circle), child: Ic('user', size: size * .52));
  }
}

/// Faces in one row, each a little over the one before.
class Pile extends StatelessWidget {
  const Pile(this.who, this.size, {super.key});
  final List<String> who;
  final double size;
  @override
  Widget build(BuildContext context) => ExcludeSemantics(child: SizedBox(width: who.isEmpty ? 0 : size + (who.length - 1) * size * .78, height: size, child: Stack(clipBehavior: Clip.none, children: [
    for (final (i, w) in who.indexed) Positioned(left: i * size * .78, child: DecoratedBox(decoration: const BoxDecoration(shape: BoxShape.circle, boxShadow: [BoxShadow(color: Color(0x99000000), spreadRadius: 2)]), child: WhoFace(w, size))),
  ])));
}

/// Who watches along, at the top of the player; [said] stands beside it for a moment (board NewTogetherDesk).
class AlongSign extends StatelessWidget {
  const AlongSign(this.room, this.said, this.onTap, {super.key});
  final TheRoom room;
  final String said;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) {
    final who = {for (final p in room.people) p.who}.toList();
    return Press(label: ['Who watches along', if (said.isNotEmpty) said].join(', '), radius: 24, onTap: onTap, child: AnimatedContainer(
      duration: const Duration(milliseconds: 160), padding: const EdgeInsets.all(5), decoration: BoxDecoration(color: said.isEmpty ? const Color(0x00000000) : const Color(0x8C000000), borderRadius: BorderRadius.circular(24)),
      child: Row(mainAxisSize: MainAxisSize.min, children: [
        Pile(who.take(5).toList(), 38),
        if (said.isNotEmpty) Flexible(child: Padding(padding: const EdgeInsets.only(left: 12, right: 12), child: Semantics(liveRegion: true, child: Text(said, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600))))),
      ])));
  }
}

/// "Watching together": who is in, one more, and out (board NewTogetherWho).
SidePage whoPage(Library lib, {required void Function(BuildContext) onMore, required VoidCallback onOut}) => SidePage('Watching together', (c) {
  final r = roomsOf(lib).room;
  if (r == null) return [Padding(padding: const EdgeInsets.all(16), child: Text('You watch alone.', style: type(17, 500, Hue.soft)))];
  return [
    for (final p in r.people) PageRow(WhoFace(p.who, 42), nameIn(lib, r, p.who), null, tone: p.state == 'in' ? Hue.soft : Hue.wait,
      note: switch (p.state) { 'loading' => r.waits.contains(p.who) ? 'Still loading, we wait' : 'Still loading', 'lost' => 'No connection', _ => _person(lib, p.who) == null ? 'Guest' : p.name }, end: p.state == 'in' ? null : const Dot8()),
    for (final w in r.asked) PageRow(Opacity(opacity: .5, child: WhoFace(w, 42)), nameIn(lib, r, w), null, note: 'Asked'),
    if (!lib.me.id.startsWith('g')) PageRow(const Ic('plus', size: 24), 'One more', () => onMore(c), end: const Ic('right', size: 18, color: Hue.dim)),
    PageRow(const Ic('out', size: 24), 'Watch on alone', () { Navigator.of(c).pop(); onOut(); }),
  ];
});

/// The amber dot of somebody the others wait for.
class Dot8 extends StatelessWidget {
  const Dot8({super.key});
  @override
  Widget build(BuildContext context) => Container(width: 10, height: 10, decoration: const BoxDecoration(color: Hue.wait, shape: BoxShape.circle));
}

class _News extends ChangeNotifier { void stir() => notifyListeners(); }

/// "Watch together": whom to ask (board NewTogetherStart). In a room it asks one more. With [plays] the title is open already.
Future<void> startTogether(BuildContext context, Thing what, {Duration at = Duration.zero, bool plays = false}) async {
  final lib = LibraryOf.read(context), rooms = roomsOf(lib), news = _News(), ask = <String>{}, guests = <String>{};
  final in_ = {for (final p in rooms.room?.people ?? const <Along>[]) p.who, ...?rooms.room?.asked}, more = rooms.room != null && what.same(rooms.room!.title);
  final all = [for (final p in lib.people) if (p.id != lib.me.id && !(more && in_.contains(p.id))) p], shared = what.item == null ? null : sharedOf(lib, what.item!);
  var busy = false, wrong = '';

  Future<void> link(BuildContext c) async {
    final care = Care(homeOf(lib));
    Future<Set<String>> ids() async => {for (final g in await care.guests()) g.id};
    try {
      final before = await ids();
      if (!c.mounted) return;
      await shareTitle(c, what.item!, shared!);
      final made = (await ids()).difference(before);
      guests.addAll(made); ask.addAll(made);
    } catch (e) { wrong = whyNot(e); }
    news.stir();
  }

  Future<void> start(BuildContext c) async {
    if (busy) return;
    busy = true; wrong = ''; news.stir();
    try {
      if (more) { await rooms.say('ask', {'ask': [...ask]}); } else {
        // First whether it opens here at all.
        final p = plays ? null : await what.open(lib);
        await rooms.begin(what, at, ask);
        if (p != null && context.mounted) unawaited(Navigator.of(context, rootNavigator: true).push(MaterialPageRoute<void>(builder: (_) => PlayerScreen(playingFrom(p, at)))));
      }
      // Who may not watch it is left out without a word.
      final not = ask.where((w) => !guests.contains(w) && !(rooms.room?.asked.contains(w) ?? true) && !(rooms.room?.people.any((p) => p.who == w) ?? true)).map((w) => nameIn(lib, null, w)).toList();
      if (c.mounted) Navigator.of(c).removeRoute(ModalRoute.of(c)!);
      if (not.isNotEmpty && context.mounted) say(context, '${named(not)} may not watch this');
    } catch (e) { wrong = whyNot(e); busy = false; news.stir(); }
  }

  String names() { final l = [for (final p in all) if (ask.contains(p.id)) p.name, if (guests.any(ask.contains)) guests.length == 1 ? 'a guest' : 'guests']; return named(l); }
  await openPage(context, SidePage(more ? 'One more' : 'Watch together', (c) => [
    for (final p in all) PageRow(Face.of(p, size: 44), p.name, () { ask.contains(p.id) ? ask.remove(p.id) : ask.add(p.id); news.stir(); }, on: ask.contains(p.id), end: _Tick(ask.contains(p.id))),
    for (final g in guests) PageRow(WhoFace(g, 44), 'A guest', () { ask.contains(g) ? ask.remove(g) : ask.add(g); news.stir(); }, note: 'By a link', on: ask.contains(g), end: _Tick(ask.contains(g))),
    if (shared != null) PageRow(const Ic('send', size: 24), 'Somebody else', () => link(c), note: 'By a link', end: const Ic('right', size: 18, color: Hue.dim)),
    if (all.isEmpty && shared == null) Padding(padding: const EdgeInsets.fromLTRB(16, 4, 16, 8), child: Text('Nobody else is here to ask.', style: type(16, 500, Hue.soft))),
    if (wrong.isNotEmpty) Semantics(liveRegion: true, child: Padding(padding: const EdgeInsets.fromLTRB(16, 8, 16, 0), child: Text(wrong, style: type(16, 600, Hue.wait, 22)))),
    const SizedBox(height: 16),
    Opacity(opacity: ask.isEmpty ? .45 : 1, child: MainButton(ask.isEmpty ? more ? 'Ask' : 'Start' : more ? 'Ask ${names()}' : 'Start with ${names()}', ask.isEmpty ? null : () => start(c), icon: more ? 'send' : 'play', height: 56, width: double.infinity, busy: busy)),
  ]), news: news);
  news.dispose();
}

class _Tick extends StatelessWidget {
  const _Tick(this.on);
  final bool on;
  @override
  Widget build(BuildContext context) => AnimatedContainer(
    duration: const Duration(milliseconds: 120), width: 28, height: 28, alignment: Alignment.center,
    decoration: BoxDecoration(color: on ? Hue.purple : null, shape: BoxShape.circle, border: on ? null : Border.all(color: const Color(0x59FFFFFF), width: 2)), child: on ? const Ic('check', size: 16) : null);
}

/// Hears of rooms while the app is in front, and asks over every page: "Watch too" (board NewTogetherAskTv).
class RoomFront extends StatefulWidget {
  const RoomFront(this.pages, {super.key});
  final GlobalKey<NavigatorState> pages;
  @override
  State<RoomFront> createState() => _RoomFrontState();
}

class _RoomFrontState extends State<RoomFront> {
  late final Library lib = LibraryOf.read(context);
  late final Rooms rooms = roomsOf(lib);
  late final Homes home = homeOf(lib);
  late final AppLifecycleListener life;
  Timer? _off;
  final put = <String>{};
  late final _bars = Listenable.merge([Start.came, BarRoutes.here, OverBar.screen, OverBar.music]);
  String _who = '', _seen = '';
  bool _joined = false, _busy = false;

  @override
  void initState() {
    super.initState();
    rooms.others = () => lib.people.length > 1;
    _who = lib.me.id; _joined = home.joined;
    life = AppLifecycleListener(onResume: () { rooms.front(true); screensOf(lib).front(true); }, onPause: () { rooms.front(false); screensOf(lib).front(false); });
    lib.addListener(_other); home.addListener(_other); rooms.addListener(_draw); _bars.addListener(_draw);
    WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) rooms.front(true); });
  }
  @override
  void dispose() { lib.removeListener(_other); home.removeListener(_other); rooms..removeListener(_draw)..front(false); _bars.removeListener(_draw); _off?.cancel(); life.dispose(); super.dispose(); }

  int _many = 0;
  void _other() {
    final many = lib.people.length;
    if (lib.me.id == _who && home.joined == _joined && (many > 1) == (_many > 1)) return;
    _who = lib.me.id; _joined = home.joined; _many = many;
    screensOf(lib).leave();
    rooms.again();
  }
  void _draw() => WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) setState(() {}); });

  Future<void> _too(RoomAsk a) async {
    if (_busy) return;
    setState(() => _busy = true);
    BuildContext? c() => widget.pages.currentState?.overlay?.context;
    try {
      final p = await a.title.open(lib);
      await rooms.join(a.room);
      final n = widget.pages.currentState, r = rooms.room;
      if (n == null || r == null) return;
      // One film at a time.
      n.popUntil((r) => r.isFirst);
      if (deck.playing != null) deck.close();
      unawaited(n.push(MaterialPageRoute<void>(builder: (_) => PlayerScreen(playingFrom(p, Duration(milliseconds: r.place.now(rooms.now)))))));
    } catch (e) {
      final at = c();
      if (at != null && at.mounted) _say(at, whyNot(e));
      if (e is StateError) { put.add(a.room); unawaited(rooms.no(a.room).catchError((_) {})); }
    } finally { if (mounted) setState(() => _busy = false); }
  }
  void _say(BuildContext c, String words) {
    BuildContext? inside;
    void look(Element e) { if (inside == null) Overlay.maybeOf(e) == null ? e.visitChildElements(look) : inside = e; }
    c.visitChildElements(look);
    if (inside case final i?) say(i, words);
  }
  void _no(RoomAsk a) { setState(() => put.add(a.room)); unawaited(rooms.no(a.room).catchError((_) {})); }

  @override
  Widget build(BuildContext context) {
    final a = !Start.inside ? null : rooms.asks.where((a) => !put.contains(a.room) && a.room != rooms.room?.id).firstOrNull;
    if ((a?.room ?? '') != _seen) { _seen = a?.room ?? ''; _off?.cancel(); if (a != null) _off = Timer(const Duration(minutes: 1), () { if (mounted) setState(() => put.add(a.room)); }); }
    final foot = barFoot(context) + (OverBar.screen.value ? 74 : 0), wide = MediaQuery.sizeOf(context).width;
    Widget button(String text, VoidCallback? tap, {bool main = false}) => Press(label: text, onTap: tap, radius: 24, child: Container(height: 48, padding: const EdgeInsets.symmetric(horizontal: 22), decoration: BoxDecoration(color: main ? _white : Hue.glass, borderRadius: BorderRadius.circular(24)),
      child: Row(mainAxisSize: MainAxisSize.min, mainAxisAlignment: MainAxisAlignment.center, children: [
        if (main && _busy) const Waiting(true, size: 24) else ...[if (main) ...[const Ic('play', size: 18, color: Hue.ink), const SizedBox(width: 9)], Text(text, style: type(16.5, 600, main ? Hue.ink : _white))],
      ])));
    return Align(alignment: Alignment.bottomCenter, child: Padding(padding: EdgeInsets.fromLTRB(14, 0, 14, foot), child: AnimatedSwitcher(
      duration: const Duration(milliseconds: 220), child: a == null ? const SizedBox.shrink() : Material(type: MaterialType.transparency, key: ValueKey(a.room), child: Semantics(liveRegion: true, container: true, child: Container(
        width: wide < 560 ? wide - 28 : 520, padding: const EdgeInsets.all(18), decoration: BoxDecoration(color: const Color(0xFF1C1626), borderRadius: BorderRadius.circular(26)),
        child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
          Row(children: [WhoFace(a.from, 46), const SizedBox(width: 14), Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text('${nameIn(lib, null, a.from)} wants to watch with you', maxLines: 2, overflow: TextOverflow.ellipsis, style: type(15.5, 500, Hue.bright)),
            Text(a.title.name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(22, 700)),
            if (a.title.line.isNotEmpty) Text(a.title.line, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 500, Hue.soft)),
          ]))]), const SizedBox(height: 16),
          Row(spacing: 10, children: [Expanded(child: button('Watch too', () => _too(a), main: true)), Expanded(child: button('Not now', () => _no(a)))]),
        ])))))));
  }
}
