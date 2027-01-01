import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../channels.dart';
import '../data.dart';
import '../engine.dart';
import '../live_data.dart';
import '../look.dart';
import '../parts.dart';
import '../record.dart';
import 'channel_own.dart';
import 'live_guide.dart';
import 'live_more.dart';
import 'player_panel.dart';
import 'services.dart' show typed;

/// Two or four channels at once, never more than the service allows. The sound is that of the highlighted one.
/// It comes back with the channel to show on the whole screen, once every connection here is closed.
class MultiScreen extends StatefulWidget {
  const MultiScreen(this.first, {super.key, this.rest = const [], this.kept});
  final Channel first;

  /// The others of a view that was kept.
  final List<Channel> rest;
  final OwnGroup? kept;

  /// While connections of the last one are still closing.
  static Future<void>? closed;

  /// How many may play: the screens of the service without those that record. 4 when it does not say.
  static int room(Library lib, Channel c) {
    final n = lib is LiveLibrary ? (lib as LiveLibrary).screens(c.id) : 0;
    return n < 1 ? 4 : math.max(1, n - plans.running.where((r) => r.plan.channel.id.split(':').first == c.id.split(':').first).length);
  }

  @override
  State<MultiScreen> createState() => _MultiState();
}

class _Square {
  Engine? engine;
  Channel? channel;
  String trouble = '';
  final node = FocusNode();

  /// Closing the one before; the next opens only then.
  Future<void> closing = Future.value();
}

class _MultiState extends State<MultiScreen> {
  late final Library lib = LibraryOf.read(context);
  late final int most = MultiScreen.room(lib, widget.first);
  late final squares = [for (var i = 0; i < (most < 4 ? 2 : 4); i++) _Square()];
  int at = 0;
  bool gone = false;
  late final AppLifecycleListener _life;

  @override
  void initState() {
    super.initState();
    for (final (i, s) in squares.indexed) { s.node.addListener(() { if (s.node.hasFocus && i != at) _hear(i); }); }
    // Nothing plays on while the app is in the background.
    _life = AppLifecycleListener(
      onPause: () { for (final s in squares) { _close(s); } },
      onResume: () { for (final s in squares) { if (s.channel case final c? when s.engine == null) _set(s, c); } });
    unawaited(deck.quiet().then((_) { if (mounted) { for (final (i, c) in [widget.first, ...widget.rest].take(squares.length).indexed) { _set(squares[i], c); } } }));
  }

  @override
  void dispose() {
    gone = true;
    _life.dispose();
    for (final s in squares) { _close(s); s.node.dispose(); }
    super.dispose();
  }

  Future<void> _close(_Square s) {
    final e = s.engine;
    if (e == null) return s.closing;
    s.engine = null;
    Engine.others.remove(e);
    s.closing = s.closing.then((_) async { try { await e.stop(); } catch (_) {} e.dispose(); });
    final all = MultiScreen.closed = Future.wait([?MultiScreen.closed, s.closing]);
    all.whenComplete(() { if (identical(MultiScreen.closed, all)) MultiScreen.closed = null; });
    return s.closing;
  }

  Future<void> _set(_Square s, Channel c) async {
    setState(() { s.channel = c; s.trouble = ''; });
    await _close(s);
    if (gone || !identical(s.channel, c) || s.engine != null) return;
    final e = s.engine = Engine.make();
    Engine.others.add(e);
    try {
      final p = await lib.open(channel: c);
      if (!identical(s.engine, e)) return;
      e..gain = p.gain..volume = identical(squares[at], s) ? 1 : 0;
      setState(() {});
      await e.open(p.url, Duration.zero, live: true, poster: c.picture, headers: p.headers);
      if (identical(s.engine, e)) e.volume = identical(squares[at], s) ? 1 : 0;
    } catch (x) {
      if (!identical(s.engine, e)) return;
      unawaited(_close(s));
      if (mounted) setState(() => s.trouble = switch (x) { String() => x, StateError() => x.message, _ => '${c.name} isn’t sending a picture' });
    }
  }

  void _hear(int i) { setState(() => at = i); for (final (j, s) in squares.indexed) { s.engine?.volume = j == i ? 1 : 0; } }

  bool _leaving = false;
  Future<void> _leave([Channel? c]) async {
    if (_leaving) return;
    _leaving = true;
    final all = Future.wait([for (final s in squares) _close(s)]);
    setState(() {});
    await all.timeout(const Duration(seconds: 6), onTimeout: () => const []);
    if (mounted) Navigator.of(context).pop(c);
  }

  late OwnGroup? kept = widget.kept;
  late var _as = [if (kept != null) ...[widget.first.id, for (final c in widget.rest) c.id]];
  List<String> get _ids => [for (final s in squares) ?s.channel?.id];

  /// There is something to keep that is not kept yet.
  bool get _keeps => lib is OwnChannels && _ids.length > 1 && !listEquals(_ids, _as);
  Future<void> _keep() async {
    final own = ownOf(lib)!, ids = _ids;
    OwnGroup? now;
    await typed(context, 'Keep this view', [('Name', kept?.name ?? '', false)], (l) async {
      if (l.first.isEmpty) return 'Give it a name.';
      final id = await own.putGroup(kept?.id ?? newView(), l.first, ids);
      now = OwnGroup(id, l.first, ids.length);
      return null;
    }, mark: myFace(lib, 30));
    if (now == null || !mounted) return;
    setState(() { kept = now; _as = ids; });
    say(context, '${now!.name} is in Live TV');
  }

  void _press(int i, Rect where) {
    final s = squares[i], c = s.channel;
    if (c == null) { _hear(i); _pick(s, where); return; }
    if (i != at) return _hear(i);
    panel<void>(context, label: 'Options', beside: where, build: (_) => PanelList(c.name, [
      if (s.trouble.isNotEmpty) Deed('reload', 'Try again', () => _set(s, c)),
      Deed('full', 'Full screen', () => _leave(c)), Deed('list', 'Change channel', () => _pick(s, where)),
      if (squares.where((s) => s.channel != null).length > 1) Deed('remove', 'Remove', () { _close(s); setState(() { s.channel = null; s.trouble = ''; }); }),
    ]));
  }

  Future<void> _pick(_Square s, Rect where) async {
    final first = <Channel>[], had = {for (final s in squares) ?s.channel?.id};
    try { for (final c in [...await lib.channels(group: 'Favourites'), if (lib is LiveLibrary) ...await (lib as LiveLibrary).recent()]) { if (had.add(c.id)) first.add(c); } } catch (_) {}
    var all = const <Channel>[];
    try { all = [for (final c in await lib.channels()) if (!had.contains(c.id)) c]; } catch (_) {}
    if (!mounted) return;
    await panel<void>(context, label: 'Add a channel', beside: where, build: (context) => _Pick(first, all, (c) { Navigator.pop(context); _set(s, c); }));
  }

  Widget _square(int i) {
    final s = squares[i], c = s.channel, e = s.engine, on = i == at;
    Widget name(String words, {bool sound = false}) => Container(padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 7), decoration: BoxDecoration(color: const Color(0xB3000000), borderRadius: BorderRadius.circular(18)), child: Row(mainAxisSize: MainAxisSize.min, children: [
      if (sound) const Padding(padding: EdgeInsets.only(right: 9), child: Ic('sound', size: 17)), Flexible(child: Text(words, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(15, 600)))]));
    return Builder(builder: (context) => Press(
      label: c == null ? 'Add a channel' : '${c.name}${on ? ', with sound' : ''}', chosen: on, node: s.node, autofocus: i == 0, radius: 14,
      onTap: () { final b = context.findRenderObject()! as RenderBox; _press(i, b.localToGlobal(b.size.center(Offset.zero)) + const Offset(160, 0) & Size.zero); },
      child: ClipRRect(borderRadius: BorderRadius.circular(14), child: ColoredBox(color: const Color(0xFF131018), child: Stack(fit: StackFit.expand, children: [
        if (c == null) Center(child: Column(mainAxisSize: MainAxisSize.min, children: [const Ic('plus', size: 30, color: Hue.soft), const SizedBox(height: 10), Text('Add a channel', style: type(17, 600, Hue.soft))]))
        else if (e == null) s.trouble.isEmpty ? _wait(c) : Center(child: Padding(padding: const EdgeInsets.all(20), child: Text(s.trouble, textAlign: TextAlign.center, maxLines: 4, overflow: TextOverflow.ellipsis, style: type(16, 600))))
        else ListenableBuilder(listenable: e, builder: (_, _) => Stack(fit: StackFit.expand, children: [
          ColoredBox(color: const Color(0xFF000000), child: e.view(fit: BoxFit.contain)),
          if (e.failure == null && e.waiting) _wait(c),
          Positioned(left: 14, right: 14, bottom: 14, child: Align(alignment: Alignment.bottomLeft, child: name(e.failure ?? c.name, sound: on && e.failure == null))),
        ])),
        IgnorePointer(child: AnimatedContainer(duration: const Duration(milliseconds: 150), decoration: BoxDecoration(borderRadius: BorderRadius.circular(14), border: Border.all(color: on && c != null ? const Color(0xE6FFFFFF) : const Color(0x00FFFFFF), width: 2)))),
      ])))));
  }

  Widget _wait(Channel c) => Center(child: Opacity(opacity: .7, child: MarkOf(c, size: 60)));

  @override
  Widget build(BuildContext context) {
    final size = MediaQuery.sizeOf(context), safe = MediaQuery.paddingOf(context), tall = size.height > size.width, n = squares.length;
    final cells = [for (var i = 0; i < n; i++) Expanded(child: AspectRatio(aspectRatio: 16 / 9, child: _square(i)))];
    Widget line(List<Widget> l) => Row(mainAxisAlignment: MainAxisAlignment.center, spacing: 8, children: l);
    final wide = tall ? size.width - 16 : math.min(size.width - 24 - safe.horizontal, (size.height - 24 - safe.vertical) / (n > 2 ? 2 : 1) * 16 / 9 * 2);
    // The way back stands above the pictures where there is room, or inside the first one: never across its edge.
    final lines = tall ? n : (n > 2 ? 2 : 1), one = tall ? math.min(wide * 9 / 16, (size.height - 120 - safe.vertical) / n) : (wide - 8) / 2 * 9 / 16, above = (size.height - lines * one - (lines - 1) * 8) / 2;
    return PopScope(canPop: false, onPopInvokedWithResult: (gone, _) { if (!gone) _leave(); }, child: Scaffold(backgroundColor: const Color(0xFF000000), body: CallbackShortcuts(
      bindings: {const SingleActivator(LogicalKeyboardKey.escape): _leave}, child: Stack(children: [
        Center(child: SizedBox(width: wide, child: tall
          ? Column(mainAxisSize: MainAxisSize.min, spacing: 8, children: [for (var i = 0; i < n; i++) SizedBox(height: math.min(wide * 9 / 16, (size.height - 120 - safe.vertical) / n), child: AspectRatio(aspectRatio: 16 / 9, child: _square(i)))])
          : Column(mainAxisSize: MainAxisSize.min, spacing: 8, children: [line(cells.sublist(0, 2)), if (n > 2) line(cells.sublist(2))]))),
        Positioned(left: math.max(16 + safe.left, (size.width - wide) / 2 + 14), top: above - safe.top >= 68 ? 16 + safe.top : above + 14, child: Round('back', 'Back', _leave, color: Hue.shade)),
        if (_keeps) Positioned(right: math.max(16 + safe.right, (size.width - wide) / 2 + 14), top: above - safe.top >= 68 ? 16 + safe.top : above + 14, child: Round('save', 'Keep this view', _keep, color: Hue.shade)),
      ]))));
  }
}

class _Pick extends StatefulWidget {
  const _Pick(this.first, this.all, this.onTap);
  final List<Channel> first, all;
  final ValueChanged<Channel> onTap;
  @override
  State<_Pick> createState() => _PickState();
}

class _PickState extends State<_Pick> {
  String text = '';
  @override
  Widget build(BuildContext context) {
    final q = text.trim().toLowerCase(), found = q.isEmpty ? null : [for (final c in [...widget.first, ...widget.all]) if (c.name.toLowerCase().contains(q)) c];
    final rows = <Object>[if (found != null) ...found else ...[if (widget.first.isNotEmpty) ...['Favourites and recent', ...widget.first], 'All channels', ...widget.all]];
    return Material(type: MaterialType.transparency, child: SizedBox(height: 460, child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Container(height: 46, margin: const EdgeInsets.fromLTRB(4, 4, 4, 8), padding: const EdgeInsets.symmetric(horizontal: 14), decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(23)), child: Row(children: [
        const Ic('search', size: 18), const SizedBox(width: 10),
        Expanded(child: TextField(onChanged: (s) => setState(() => text = s), autocorrect: false, cursorColor: Hue.lilac, style: type(16, 600), decoration: InputDecoration.collapsed(hintText: 'Channel', hintStyle: type(16, 500, Hue.soft)))),
      ])),
      Expanded(child: ListView.builder(itemCount: rows.length, itemExtent: 54, itemBuilder: (_, i) => switch (rows[i]) {
        final Channel c => Press(label: c.name, onTap: () => widget.onTap(c), radius: 14, child: Padding(padding: const EdgeInsets.symmetric(horizontal: 10), child: Row(children: [
          MarkOf(c, size: 38), const SizedBox(width: 13), Expanded(child: Text(c.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600))), if (c.number > 0) Text('${c.number}', style: type(14, 500, Hue.dim))]))),
        final o => Align(alignment: Alignment.centerLeft, child: Padding(padding: const EdgeInsets.only(left: 12), child: Text('$o', style: type(15, 600, Hue.soft)))),
      })),
    ])));
  }
}
