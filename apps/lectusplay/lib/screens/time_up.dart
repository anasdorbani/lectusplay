import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../engine.dart';
import '../faces.dart';
import '../limits.dart';
import '../look.dart';
import '../parts.dart';
import '../shell.dart';
import '../start.dart';
import 'admin.dart';
import 'pin.dart';

Future<bool> _pin(BuildContext context, Library lib, String who) async => await Navigator.of(context, rootNavigator: true).push(PageRouteBuilder<bool>(pageBuilder: (_, _, _) => PinPage(check: (d) => lib.pinIs(who, d)), transitionDuration: const Duration(milliseconds: 200), transitionsBuilder: (_, a, _, child) => FadeTransition(opacity: a, child: child))) ?? false;

/// For what only the admin does, asked by a link or a code: true at once for the admin, after their PIN for the others.
Future<bool> askAdmin(BuildContext context) async {
  final lib = LibraryOf.read(context);
  if (lib.me.admin && (Start.inside || !lib.hasPin)) return true;
  if (lib.hasPin) return _pin(context, lib, lib.people.firstWhere((p) => p.admin, orElse: () => lib.people.first).id);
  say(context, 'Only the admin can do this');
  return false;
}

/// Before [Library.become]: the PIN of who comes in, when they have one.
Future<bool> comeIn(BuildContext context, Person p) async {
  final lib = LibraryOf.read(context);
  return !lib.pinOf(p.id) || await _pin(context, lib, p.id);
}

/// Over all pages: counts what is watched, says when five minutes are left, and ends it. It also shows whose app it is while the admin sees it as somebody else.
class Guard extends StatefulWidget {
  const Guard(this.pages, {super.key});
  final GlobalKey<NavigatorState> pages;
  @override
  State<Guard> createState() => _GuardState();
}

class _GuardState extends State<Guard> with WidgetsBindingObserver {
  Limits? lib;
  Timer? clock, quiet;
  bool warned = false, note = false, up = false;
  bool get _plays => (deck.engine?.playing ?? false) || Engine.others.any((e) => e.playing);
  bool get _open => deck.engine != null || Engine.others.isNotEmpty;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    HardwareKeyboard.instance.addHandler(_key);
    deck.addListener(_check);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    HardwareKeyboard.instance.removeHandler(_key);
    deck.removeListener(_check);
    clock?.cancel(); quiet?.cancel();
    super.dispose();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final l = LibraryOf.of(context);
    lib = l is Limits ? l : null;
    if (lib == null || lib!.me.admin || lib!.looking) { clock?.cancel(); clock = null; return; }
    clock ??= Timer.periodic(const Duration(seconds: 1), (_) { if (_plays) lib?.countPlayed(const Duration(seconds: 1)); _check(); });
  }

  void _check() {
    final l = lib;
    if (l == null || !mounted || l.me.admin || l.looking) return;
    final left = l.timeLeft(l.me.id);
    if (left == null || left > const Duration(minutes: 5)) { warned = false; if (note) setState(() => note = false); return; }
    if (left <= Duration.zero) { if (_open) _end(); return; }
    if (warned || !_plays) return;
    warned = true;
    setState(() => note = true);
    quiet?.cancel();
    quiet = Timer(const Duration(seconds: 8), () { if (mounted) setState(() => note = false); });
  }

  Future<void> _end() async {
    final n = widget.pages.currentState;
    deck.close();
    if (up || n == null) return;
    up = true;
    if (note) setState(() => note = false);
    n.popUntil((r) => r.isFirst);
    await n.push(PageRouteBuilder<void>(pageBuilder: (_, _, _) => const TimeUp(), transitionDuration: const Duration(milliseconds: 220), transitionsBuilder: (_, a, _, child) => FadeTransition(opacity: a, child: child)));
    up = false;
  }

  // ---- "See it as" ends with Back

  bool _back() {
    final l = lib, n = widget.pages.currentState;
    if (l == null || !l.looking || n == null || n.canPop()) return false;
    final who = l.me.id;
    l.see(null);
    n.push(PageRouteBuilder<void>(pageBuilder: (_, _, _) => PeopleScreen(who: who), transitionDuration: Duration.zero));
    return true;
  }

  @override
  Future<bool> didPopRoute() async => _back();
  bool _key(KeyEvent k) => k is KeyDownEvent && k.logicalKey == LogicalKeyboardKey.escape && _back();

  @override
  Widget build(BuildContext context) {
    final l = lib, top = MediaQuery.paddingOf(context).top + 14;
    Widget pill(List<Widget> l) => Container(height: 44, padding: const EdgeInsets.symmetric(horizontal: 6), decoration: BoxDecoration(color: const Color(0xF01C1626), borderRadius: BorderRadius.circular(22)), child: Row(mainAxisSize: MainAxisSize.min, children: l));
    if (l != null && l.looking) {
      return Positioned(top: top, left: 0, right: 0, child: Center(child: Press(label: 'Stop seeing it as ${l.me.name}', radius: 22, onTap: () { widget.pages.currentState?.popUntil((r) => r.isFirst); _back(); }, child: pill([
        Face.of(l.me, size: 32), const SizedBox(width: 10), ConstrainedBox(constraints: const BoxConstraints(maxWidth: 180), child: Text(l.me.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 600))), const SizedBox(width: 8), const SizedBox(width: 32, child: Center(child: Ic('off', size: 18, color: Hue.soft)))]))));
    }
    return Positioned(top: top, left: 0, right: 0, child: IgnorePointer(child: AnimatedOpacity(opacity: note ? 1 : 0, duration: const Duration(milliseconds: 240), child: !note ? const SizedBox(height: 44) : Center(child: Semantics(liveRegion: true, child: pill([
      const SizedBox(width: 8), const Ic('timer', size: 20, color: Hue.soft), const SizedBox(width: 10), Text('5 minutes left', style: type(15, 600)), const SizedBox(width: 12)]))))));
  }
}

/// The day is over for who watches: somebody else goes on, or the admin gives more.
class TimeUp extends StatelessWidget {
  const TimeUp({super.key});

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context) as Limits, s = MediaQuery.sizeOf(context), phone = Room.of(context) == Room.phone, k = phone ? .62 : (s.shortestSide / 900).clamp(.7, 1.4).toDouble() * .75;
    Widget button(String text, String? icon, Color color, Color ink, VoidCallback go) => Press(label: text, radius: 42 * k, autofocus: icon == null, onTap: go, child: Container(height: 84 * k, padding: EdgeInsets.symmetric(horizontal: (phone ? 30 : 42) * k), decoration: BoxDecoration(color: color, borderRadius: BorderRadius.circular(42 * k)),
      child: Row(mainAxisSize: MainAxisSize.min, children: [if (icon != null) ...[Ic(icon, size: 26 * k, color: ink), SizedBox(width: 14 * k)], Text(text, style: type((28 * k).clamp(16, 40), 600, ink))])));
    return Scaffold(backgroundColor: const Color(0xFF000000), body: SafeArea(child: Center(child: SingleChildScrollView(padding: const EdgeInsets.all(20), child: Column(children: [
      Face.of(lib.me, size: (s.height < 500 ? 150 : 250) * k), SizedBox(height: 40 * k),
      Semantics(header: true, child: Text('That’s it for today', textAlign: TextAlign.center, style: type(phone ? 36 : 76 * k, 700, const Color(0xFFFFFFFF), null, -.6))), SizedBox(height: 40 * k),
      Wrap(alignment: WrapAlignment.center, spacing: 20 * k, runSpacing: 12, children: [
        button('Someone else', null, const Color(0xFFFFFFFF), const Color(0xFF000000), () { Shell.to(context, 0); Start.ask(); }),
        button('30 minutes more', 'padlock', Hue.glass, const Color(0xFFFFFFFF), () async {
          if (!await askAdmin(context) || !context.mounted) return;
          lib.giveMore(lib.me.id);
          Navigator.pop(context);
        }),
      ]),
    ])))));
  }
}
