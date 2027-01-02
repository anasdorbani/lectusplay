import 'dart:async';
import 'dart:math';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../tv_link.dart';
import 'player.dart';
import 'services.dart';
import 'sign_in.dart';
import '../watch.dart';

class RemoteScreen extends StatefulWidget {
  const RemoteScreen({super.key});
  @override
  State<RemoteScreen> createState() => _RemoteState();
}

class _RemoteState extends State<RemoteScreen> with WidgetsBindingObserver {
  final tv = TvLink.one, keys = FocusNode(), typing = FocusNode();
  final address = TextEditingController(), code = TextEditingController(), words = TextEditingController();
  Timer? next, hush;
  bool busy = false, typed = false, sleeping = false;
  String wrong = '', say = '', fieldId = '', title = '';
  Item? item; // what plays on the TV, when this library has it too
  Episode? episode;
  Channel? channel;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    if (tv.host.isNotEmpty) address.text = tv.port == 8090 ? tv.host : '${tv.host}:${tv.port}';
    tv.addListener(_changed);
    _look();
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    tv.removeListener(_changed);
    next?.cancel(); hush?.cancel();
    for (final c in [address, code, words]) { c.dispose(); }
    keys.dispose(); typing.dispose();
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState s) { sleeping = s == AppLifecycleState.paused || s == AppLifecycleState.hidden; if (!sleeping) _look(); }

  Future<void> _look() async {
    next?.cancel();
    if (tv.connected) await tv.look();
    if (!mounted || sleeping) return;
    next?.cancel();
    next = Timer(const Duration(seconds: 1), _look);
  }

  void _changed() {
    if (!mounted) return;
    if (tv.said.isNotEmpty) { _tell(tv.said); tv.heard(); }
    final f = tv.field;
    if ((f?.id ?? '') != fieldId) {
      fieldId = f?.id ?? '';
      words.text = f?.text ?? '';
      typed = f != null && (f.wanted || typed);
      if (typed) WidgetsBinding.instance.addPostFrameCallback((_) => typing.requestFocus());
    }
    final now = tv.now, t = '${now?.title}, ${now?.sub}';
    if (t != title) { title = t; item = null; episode = null; channel = null; if (now != null) _match(now, t); }
    setState(() {});
  }

  void _tell(String s) { hush?.cancel(); say = s; hush = Timer(const Duration(milliseconds: 3500), () => setState(() => say = '')); }

  /// Finds the same title here by its exact name, for "Watch here instead".
  Future<void> _match(OnTv now, String t) async {
    final lib = LibraryOf.read(context), e = RegExp(r'^S(\d+) E(\d+), (.+)$').firstMatch(now.sub), name = now.live || e == null ? now.title : e[3]!;
    try {
      final f = await lib.find(name);
      Item? i; Episode? ep; Channel? c;
      if (now.live) { c = f.channels.where((x) => x.name == name).firstOrNull; }
      else {
        i = (e == null ? f.movies : f.shows).where((x) => x.name == name).firstOrNull;
        if (i != null && e != null) { final n = int.parse(e[2]!); ep = (await lib.episodes(i, int.parse(e[1]!))).where((x) => x.number == n).firstOrNull; if (ep == null) i = null; }
      }
      if (mounted && t == title) setState(() { item = i; episode = ep; channel = c; });
    } catch (_) { /* then there is no such button */ }
  }

  Future<void> _here() async {
    final at = Duration(seconds: tv.now?.at ?? 0);
    try {
      final s = await LibraryOf.read(context).open(item: item, episode: episode, channel: channel);
      if (!mounted) return;
      tv.stop();
      await Navigator.of(context, rootNavigator: true).push(MaterialPageRoute<void>(builder: (_) => PlayerScreen(Playing(s.url, title: s.title, note: s.note, live: s.live, from: s.live ? Duration.zero : at, item: s.item, episode: s.episode, channel: s.channel, headers: s.headers, more: s.more))));
    } catch (e) {
      if (mounted) setState(() => _tell(whyNot(e)));
    }
  }

  Future<void> _connect() async {
    if (busy) return;
    var c = code.text;
    if (RegExp(r'#(\d{4})$').firstMatch(address.text.trim()) case final m?) c = m[1]!;
    setState(() { busy = true; wrong = ''; });
    try {
      await tv.connect(address.text, c);
      code.clear(); keys.requestFocus();
    } on Said catch (e) {
      wrong = e.words;
    } on Exception {
      wrong = 'That did not work. Try again.';
    }
    if (mounted) setState(() => busy = false);
  }

  static final _keys = {LogicalKeyboardKey.arrowUp: 'up', LogicalKeyboardKey.arrowDown: 'down', LogicalKeyboardKey.arrowLeft: 'left', LogicalKeyboardKey.arrowRight: 'right', LogicalKeyboardKey.enter: 'ok', LogicalKeyboardKey.numpadEnter: 'ok', LogicalKeyboardKey.backspace: 'back', LogicalKeyboardKey.space: 'playpause'};
  int again = 0;
  KeyEventResult _key(FocusNode n, KeyEvent e) {
    final k = _keys[e.logicalKey];
    if (k == null || typing.hasFocus || !tv.connected) return KeyEventResult.ignored;
    if ((k == 'ok' || k == 'playpause') && !n.hasPrimaryFocus) return KeyEventResult.ignored; // a button reached with Tab
    if (e is KeyDownEvent) { again = 0; k == 'playpause' ? tv.pause() : tv.key(k); }
    if (e is KeyRepeatEvent && !const ['ok', 'back', 'playpause'].contains(k)) tv.key(k, again: ++again);
    return KeyEventResult.handled;
  }

  void _keyboard() {
    if (tv.field == null) return setState(() => _tell('Choose a place to type on the TV first'));
    setState(() => typed = !typed);
    if (typed) WidgetsBinding.instance.addPostFrameCallback((_) => typing.requestFocus());
  }

  Future<void> _sleep() async {
    const all = {'Never': 0, '15 min': 15, '30 min': 30, '1 h': 60, '1 h 30 min': 90};
    final now = tv.sleep == 0 ? 'Never' : all.entries.firstWhere((e) => e.value >= tv.sleep, orElse: () => all.entries.last).key;
    final v = await pick(context, 'Switch off after', all.keys.toList(), now);
    if (v != null) tv.sleepIn(all[v]!);
  }

  @override
  Widget build(BuildContext context) => tv.connected ? _remote(context) : Plain('Remote for the TV', children: [Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: 22, children: [
    Text('On the TV, open the menu, then Phone remote.', style: type(17, 500, Hue.bright)),
    Entry('Address on the TV', address, enabled: !busy, keyboard: TextInputType.url),
    Entry('The 4 numbers', code, enabled: !busy, keyboard: TextInputType.number, hints: const [AutofillHints.oneTimeCode], last: true, onDone: _connect, error: wrong.isEmpty ? null : wrong),
    primary(busy ? 'Connecting' : 'Connect', busy ? null : _connect),
    if (Wrist.keeps(LibraryOf.of(context))) Press(onTap: () => setState(() => Wrist.one?.forget()), radius: 22, child: SizedBox(height: 44, child: Align(alignment: Alignment.centerLeft, child: Text('Forget the TV on my watch', style: type(15, 600, Hue.lilac))))),
  ]))]);

  Widget _remote(BuildContext context) {
    final size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), now = tv.now, low = size.height < 560 && size.width > 640;
    final top = max(pad.top, Room.of(context).big ? 34.0 : 12.0), wide = min(390.0, size.width);
    final gap = wide >= 386 ? 14.0 : 10.0, b = min(60.0, (wide - 24 - 4 * gap) / 5), ring = low ? min(300.0, size.height - top - pad.bottom - 24) : (size.height - top - pad.bottom - 18 - 44 - 18 - 108 - 52 - 2 * b - 14).clamp(210.0, 300.0);
    Widget button(String icon, String label, VoidCallback? tap, {Color color = Hue.glass, double inner = 26}) => AnimatedOpacity(opacity: tap == null ? .35 : 1, duration: const Duration(milliseconds: 180), child: Round(icon, label, tap == null ? null : () { HapticFeedback.lightImpact(); tap(); }, size: b, inner: inner, color: color));
    T? on<T>(T f, [bool also = true]) => now != null && also ? f : null;
    final buttons = Column(mainAxisSize: MainAxisSize.min, spacing: 14, children: [
      Row(mainAxisAlignment: MainAxisAlignment.center, spacing: gap, children: [
        button('back', 'Back', () => tv.key('back')), button('home', 'Home', tv.home),
        button('back10', 'Back 10 seconds', on(() => tv.skip(-10)), inner: 28),
        button(now?.paused ?? false ? 'play' : 'pause', now?.paused ?? false ? 'Play' : 'Pause', on(tv.pause), color: Hue.purple),
        button('forward10', 'Forward 10 seconds', on(() => tv.skip(10)), inner: 28),
      ]),
      Row(mainAxisAlignment: MainAxisAlignment.center, spacing: gap, children: [
        button('subs', 'Subtitles', on(() => tv.key('subs'))), button('sound', 'Sound', on(() => tv.key('sound'))),
        button('episodes', 'List', on(tv.list, now != null && (now.list || now.alike))),
        button('timer', tv.sleep > 0 ? 'Sleep timer, ${tv.sleep} min left' : 'Sleep timer', _sleep, color: tv.sleep > 0 ? Hue.here : Hue.glass),
        button('phone', 'Watch here instead', on(_here, item != null || channel != null)),
      ]),
    ]);
    final header = Row(children: [
      Round('left', 'Back', () => Go.back(context)), const Spacer(),
      AnimatedOpacity(opacity: tv.field == null ? .5 : 1, duration: const Duration(milliseconds: 180), child: Round('keyboard', 'Type on the TV', _keyboard, color: typed ? Hue.here : Hue.glass)),
    ]);
    final pads = _Ring(ring, tv);
    final upper = Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [header, const SizedBox(height: 18), _now(now), if (typed && tv.field != null) Padding(padding: const EdgeInsets.only(top: 18), child: _typing(tv.field!))]);
    return Scaffold(body: Focus(focusNode: keys, autofocus: true, onKeyEvent: _key, child: Lit(item == null ? '' : item!.wide.isEmpty ? item!.poster : item!.wide, strength: .75, child: Stack(children: [
      SingleChildScrollView(padding: EdgeInsets.fromLTRB(pad.left, top, pad.right, pad.bottom + 18), child: Center(child: low
        ? Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Row(mainAxisAlignment: MainAxisAlignment.center, children: [pads, const SizedBox(width: 32), Flexible(child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 390), child: Column(children: [upper, const SizedBox(height: 22), buttons])))]))
        : ConstrainedBox(constraints: const BoxConstraints(maxWidth: 390), child: Column(children: [Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: upper), const SizedBox(height: 26), pads, const SizedBox(height: 26), buttons])))),
      Positioned(left: 20, right: 20, bottom: pad.bottom + 24, child: IgnorePointer(child: AnimatedOpacity(opacity: say.isEmpty ? 0 : 1, duration: const Duration(milliseconds: 180), child: Center(child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 12), decoration: BoxDecoration(color: Hue.sheet, borderRadius: BorderRadius.circular(22)),
        child: Semantics(liveRegion: true, child: Text(say, textAlign: TextAlign.center, style: type(15, 600)))))))),
    ]))));
  }

  Widget _now(OnTv? now) {
    final art = tv.picture;
    final empty = ColoredBox(color: Hue.field, child: Center(child: Ic(now?.live ?? false ? 'tv' : 'film', size: 26, color: Hue.dim)));
    return ConstrainedBox(constraints: const BoxConstraints(minHeight: 108), child: Row(children: [
      if (now != null) Padding(padding: const EdgeInsets.only(right: 16), child: ClipRRect(borderRadius: BorderRadius.circular(12), child: SizedBox(width: 72, height: 108, child: art == null ? empty : Image.memory(art, fit: BoxFit.cover, gaplessPlayback: true, excludeFromSemantics: true, errorBuilder: (_, _, _) => empty)))),
      Expanded(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, spacing: 6, children: [
        Text(tv.away ? 'The TV does not answer. Is LectusPlay open there?' : 'On the TV', style: type(14, 600, tv.away ? Hue.bad : Hue.lilac)),
        Semantics(header: true, child: Text(now?.title ?? (tv.page.isEmpty ? 'LectusPlay' : tv.page), maxLines: 2, overflow: TextOverflow.ellipsis, style: type(24, 700, const Color(0xFFFFFFFF), 30))),
        if (now != null && (now.live || now.length == 0) && now.sub.isNotEmpty) Text(now.sub, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(14, 500, Hue.soft)),
        if (now != null && !now.live && now.length > 0) ...[
          Text('${spell(now.at ~/ 60)} of ${spell(now.length ~/ 60)}', maxLines: 1, overflow: TextOverflow.ellipsis, style: type(14, 500, Hue.soft)),
          SizedBox(width: double.infinity, child: Far(now.at / now.length, height: 4)),
        ],
        if (tv.away) Press(onTap: tv.forget, radius: 22, child: SizedBox(height: 44, child: Align(alignment: Alignment.centerLeft, child: Text('Use another TV', style: type(15, 600, Hue.lilac))))),
      ])),
    ]));
  }

  Widget _typing(TvField f) => Container(
    constraints: const BoxConstraints(minHeight: 56), padding: const EdgeInsets.fromLTRB(20, 0, 6, 0), decoration: BoxDecoration(color: Hue.field, borderRadius: BorderRadius.circular(16)),
    child: Row(children: [
      Expanded(child: Semantics(label: 'Type on the TV', child: TextField(controller: words, focusNode: typing, obscureText: f.secret, autocorrect: false, enableSuggestions: false, textInputAction: TextInputAction.send, style: type(17),
        decoration: InputDecoration.collapsed(hintText: f.label.isEmpty ? 'Type on the TV' : f.label, hintStyle: type(17, 500, Hue.dim)), onChanged: tv.type, onSubmitted: (v) { tv.type(v, done: true); keys.requestFocus(); }))),
      Round('right', 'Send', () { tv.type(words.text, done: true); keys.requestFocus(); }, inner: 22, color: const Color(0x00000000)),
    ]));
}

/// The four directions around OK.
class _Ring extends StatelessWidget {
  const _Ring(this.size, this.tv);
  final double size;
  final TvLink tv;
  @override
  Widget build(BuildContext context) {
    final s = size / 300;
    Widget way(String key, String label, Alignment at, int turns) => Align(alignment: at, child: Padding(padding: EdgeInsets.all(4 * s), child: Held(label, (n) => tv.key(key, again: n), child: SizedBox.square(dimension: 90 * s, child: RotatedBox(quarterTurns: turns, child: const Center(child: Ic('down', size: 34)))))));
    return Container(width: size, height: size, decoration: const BoxDecoration(color: Color(0x17FFFFFF), shape: BoxShape.circle), child: Stack(children: [
      way('up', 'Up', Alignment.topCenter, 2), way('down', 'Down', Alignment.bottomCenter, 0), way('left', 'Left', Alignment.centerLeft, 1), way('right', 'Right', Alignment.centerRight, 3),
      Center(child: Press(label: 'OK', radius: 55 * s, onTap: () { HapticFeedback.lightImpact(); tv.key('ok'); }, hold: () { HapticFeedback.lightImpact(); tv.key('ok', long: true); }, child: Container(width: 110 * s, height: 110 * s, alignment: Alignment.center, decoration: const BoxDecoration(color: Color(0xFFFFFFFF), shape: BoxShape.circle), child: Text('OK', textScaler: TextScaler.noScaling, style: type(22, 700, Hue.ink))))),
    ]));
  }
}

/// A button that repeats while it is held: at once, after 420 ms, then every 130 ms. Gives the number of the repeat.
class Held extends StatefulWidget {
  const Held(this.label, this.press, {super.key, required this.child});
  final String label;
  final ValueChanged<int> press;
  final Widget child;
  @override
  State<Held> createState() => _HeldState();
}

class _HeldState extends State<Held> {
  Timer? timer;
  int n = 0;
  bool down = false;
  void start() {
    HapticFeedback.lightImpact();
    n = 0;
    setState(() => down = true);
    widget.press(0);
    void more() { widget.press(++n); timer = Timer(const Duration(milliseconds: 130), more); }
    timer = Timer(const Duration(milliseconds: 420), more);
  }

  void stop() { timer?.cancel(); if (mounted && down) setState(() => down = false); }
  @override
  void dispose() { timer?.cancel(); super.dispose(); }
  @override
  Widget build(BuildContext context) => Semantics(button: true, label: widget.label, excludeSemantics: true, onTap: () => widget.press(0), child: MouseRegion(cursor: SystemMouseCursors.click, child: Listener(
    behavior: HitTestBehavior.opaque, onPointerDown: (e) { if (e.buttons == 1) start(); }, onPointerUp: (_) => stop(), onPointerCancel: (_) => stop(),
    child: AnimatedOpacity(opacity: down ? .5 : 1, duration: const Duration(milliseconds: 80), child: widget.child))));
}
