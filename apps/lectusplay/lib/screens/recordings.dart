import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../record.dart';
import '../strip.dart';
import '../tapes.dart';
import 'devices.dart' show homeOf;
import 'live_guide.dart';
import 'live_more.dart';
import 'player.dart';
import 'player_panel.dart';
import 'care_parts.dart' show Tick;
import 'services.dart' show Line, pick, sure;
import 'taping.dart';

/// What is planned, and what was recorded: by LectusPlay Home for the whole house, and by this device.
class RecordingsScreen extends StatefulWidget {
  const RecordingsScreen({super.key});
  @override
  State<RecordingsScreen> createState() => _RecordingsState();
}

class _RecordingsState extends State<RecordingsScreen> {
  int free = -1;

  /// What was ticked, of Home and of this device; null while nobody chooses.
  Set<String>? chosen;
  static const _orders = {'new': 'Newest first', 'old': 'Oldest first', 'name': 'By name', 'size': 'Largest first'};
  String get _order => LibraryOf.read(context).choice('tapeorder', 'new');
  List<T> _sorted<T>(Iterable<T> l, DateTime Function(T) start, String Function(T) name, int Function(T) bytes) {
    int newest(T a, T b) => start(b).compareTo(start(a));
    return l.toList()..sort(switch (_order) {
      'old' => (a, b) => start(a).compareTo(start(b)),
      'name' => (a, b) { final n = name(a).toLowerCase().compareTo(name(b).toLowerCase()); return n == 0 ? newest(a, b) : n; },
      'size' => (a, b) { final n = bytes(b).compareTo(bytes(a)); return n == 0 ? newest(a, b) : n; },
      _ => newest,
    });
  }
  Future<void> _sort() async {
    final lib = LibraryOf.read(context), now = await pick(context, 'Order', _orders.values.toList(), _orders[_order] ?? _orders['new']!);
    if (now != null && mounted) setState(() => lib.choose('tapeorder', _orders.entries.firstWhere((e) => e.value == now).key));
  }
  void _tick(String id) => setState(() => chosen!.contains(id) ? chosen!.remove(id) : chosen!.add(id));
  static String _of(Tape t) => 'home ${t.id}';
  static String _ofPlan(Plan p) => 'here ${p.id}';
  static bool _goes(Tape t) => t.mine && !t.now && t.state.isNotEmpty;

  /// Only what is still there counts: something else may have deleted one meanwhile.
  (List<Tape>, List<Plan>, int) get _marked {
    final a = [for (final t in tapes.done) if (_goes(t) && chosen!.contains(_of(t))) t], b = [for (final p in plans.shown) if (!p.coming && chosen!.contains(_ofPlan(p))) p];
    return (a, b, a.fold(0, (n, t) => n + t.bytes) + b.fold(0, (n, p) => n + p.bytes));
  }
  Future<void> _deleteMarked() async {
    final (a, b, bytes) = _marked;
    final n = a.length + b.length;
    if (!await sure(context, n == 1 ? 'Delete this recording?' : 'Delete $n recordings?', '${bytes > 0 ? 'This makes room for ${amountOf(bytes)}. ' : ''}They can’t be brought back.'.replaceFirst('They', n == 1 ? 'It' : 'They'), 'Delete') || !mounted) return;
    setState(() => chosen = null);
    for (final p in b) { await plans.delete(p); }
    try { if (a.isNotEmpty) await tapes.deleteAll(a); if (mounted) say(context, n == 1 ? 'Deleted' : '$n recordings deleted'); } catch (e) { if (mounted) say(context, Tapes.words(e)); }
  }
  @override
  void initState() { super.initState(); _measure(); plans.addListener(_measure); tapes.addListener(_measure); if (tapes.on) unawaited(_fetch()); }

  /// The channels, for their marks, and what is new on Home.
  List<Channel> channels = const [];
  String wrong = '';
  Future<void> _fetch() async {
    try { await tapes.load(); wrong = ''; } catch (e) { wrong = Tapes.words(e); }
    if (!mounted) return;
    setState(() {});
    try { final l = await LibraryOf.read(context).channels(); if (mounted) setState(() => channels = l); } catch (_) { /* their first letters do */ }
  }
  @override
  void dispose() { plans.removeListener(_measure); tapes.removeListener(_measure); super.dispose(); }
  Future<void> _measure() async {
    if (mounted) setState(() {});
    if (plans.folder case final f?) { final n = await plans.free(f.parent.path); if (mounted && n != free) setState(() => free = n); }
  }

  void _play(Plan p, {bool fromStart = false}) => Navigator.of(context).push(PageRouteBuilder<void>(pageBuilder: (_, _, _) => PlayerScreen(plans.play(p, fromStart: fromStart)), transitionDuration: const Duration(milliseconds: 220), transitionsBuilder: (_, a, _, child) => FadeTransition(opacity: a, child: child)));

  void _options(Plan p, Rect? at) => panel<void>(context, label: 'Options', beside: at, build: (_) => PanelList(p.title, [
    if (p.file.isNotEmpty) ...[if (p.at > 0 && !p.running) Deed('play', 'Go on watching', () => _play(p)), Deed(p.at > 0 && !p.running ? 'restart' : 'play', p.running || p.at > 0 ? 'Watch from the start' : 'Watch', () => _play(p, fromStart: true))],
    if (p.coming) Deed('off', p.running ? 'Stop recording' : p.record ? 'Don’t record' : 'Don’t remind me', () => p.record ? plans.cancel(p) : plans.delete(p))
    else Deed('trash', 'Delete', () => plans.delete(p), note: p.bytes > 0 ? amountOf(p.bytes) : ''),
  ]));

  /// While something is chosen, what cannot be chosen steps back.
  Widget _back(bool v, Widget child) => IgnorePointer(ignoring: v, child: ExcludeFocus(excluding: v, child: AnimatedOpacity(opacity: v ? .38 : 1, duration: const Duration(milliseconds: 160), child: child)));

  Widget _row(Plan p) => _back(chosen != null && p.coming, Builder(builder: (context) {
    final now = LibraryOf.of(context).now, ends = p.stop.difference(p.start).inMinutes, phone = Room.of(context) == Room.phone;
    final when = '${dayName(p.start, now)} at ${clock(p.start)}', state = p.running ? 'Recording now' : p.coming ? p.record ? 'Will record' : 'Reminder' : p.state == 'failed' ? 'Not recorded' : amountOf(p.bytes);
    final words = [p.channel.name, when, if (!p.coming && ends > 0) spell(ends)].join(', ') + (p.note.isEmpty ? '' : '. ${p.note}');
    void options() { final b = context.findRenderObject()! as RenderBox; _options(p, phone ? null : b.localToGlobal(Offset(0, b.size.height / 2)) & Size(b.size.width - 20, 1)); }
    final play = p.running || !p.coming && p.file.isNotEmpty, picks = chosen != null && !p.coming, on = picks && chosen!.contains(_ofPlan(p));
    return Press(label: '${p.title}, $words, $state', chosen: picks ? on : null, onTap: picks ? () => _tick(_ofPlan(p)) : play ? () => _play(p) : options, hold: picks ? null : options, radius: 18, child: Container(
      constraints: BoxConstraints(minHeight: phone ? 72 : 80), padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8), child: Row(children: [
        if (picks) Padding(padding: const EdgeInsets.only(right: 14), child: Tick(on)), MarkOf(p.channel, size: phone ? 46 : 54), const SizedBox(width: 16),
        Expanded(child: Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(p.title, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(phone ? 17 : 20, 600)), const SizedBox(height: 2),
          Text(words, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(phone ? 14 : 16, 500, Hue.soft)),
          if (p.at > 0 && !p.coming && ends > 0) Padding(padding: const EdgeInsets.only(top: 6), child: SizedBox(width: 160, child: Far(p.at / (ends * 60)))),
        ])), const SizedBox(width: 12),
        if (p.running || p.coming) Padding(padding: const EdgeInsets.only(right: 9), child: Dot(p.record ? Hue.bad : Hue.wait)),
        if (!phone || !p.coming) Text(state, style: type(phone ? 14 : 16, 600, p.state == 'failed' ? Hue.wait : Hue.soft)),
        if (!picks) Round('more', 'Options of ${p.title}', options, inner: 20, color: const Color(0x00000000)),
      ])));
  }));

  Channel _channel(Tape t) => tapes.channel(t, channels) ?? Channel(id: '', name: t.name);

  /// One of Home.
  Widget _tape(Tape t, {bool rule = false}) => _back(chosen != null && (rule || !_goes(t)), Builder(builder: (context) {
    final now = LibraryOf.of(context).now, phone = Room.of(context) == Room.phone, coming = !rule && t.state.isEmpty, c = _channel(t), there = tapes.channel(t, channels);
    final when = rule ? t.kind == 'series' ? t.onlyNew ? 'New episodes' : 'Every episode' : 'Every week at ${clock(t.start)}' : '${dayName(t.start, now)} at ${clock(t.start)}';
    final words = [if (t.sub.isNotEmpty) t.sub, t.name, if (!t.lost || t.words.isEmpty) when, if (!coming && !rule && !t.now && t.length.inMinutes > 0) spell(t.length.inMinutes)].join(', ') + (t.words.isEmpty ? '' : '. ${t.words}');
    final state = rule ? '' : t.now ? 'Recording now' : t.lost ? 'Choose' : coming ? 'Will record' : t.failed ? 'Not recorded' : t.state == 'packing' || t.item.isEmpty ? 'Nearly ready' : amountOf(t.bytes);
    void options() {
      final b = context.findRenderObject()! as RenderBox, at = phone ? null : b.localToGlobal(Offset(0, b.size.height / 2)) & Size(b.size.width - 20, 1);
      if (rule) { if (t.mine) series(context, t, beside: at); } else { tapeOptions(context, t, channel: there, beside: at, watch: there == null ? null : () => Go.play(this.context, channel: there)); }
    }
    final picks = chosen != null && !rule && _goes(t), on = picks && chosen!.contains(_of(t));
    return Press(label: [t.title, words, if (state.isNotEmpty) state].join(', '), chosen: picks ? on : null, onTap: picks ? () => _tick(_of(t)) : !coming && !rule && !t.now && t.item.isNotEmpty ? () => playTape(context, t) : options, hold: picks ? null : options, radius: 18, child: Container(
      constraints: BoxConstraints(minHeight: phone ? 72 : 80), padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8), child: Row(children: [
        if (picks) Padding(padding: const EdgeInsets.only(right: 14), child: Tick(on)), MarkOf(c, size: phone ? 46 : 54), const SizedBox(width: 16),
        Expanded(child: Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(t.title, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(phone ? 17 : 20, 600)), const SizedBox(height: 2),
          Text(words, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(phone ? 14 : 16, 500, Hue.soft)),
        ])), const SizedBox(width: 12),
        if (t.now || coming) Padding(padding: const EdgeInsets.only(right: 9), child: Dot(t.lost ? Hue.wait : Hue.bad)),
        if (state.isNotEmpty && (!phone || !coming && !t.now)) Text(state, style: type(phone ? 14 : 16, 600, t.failed || t.lost ? Hue.wait : Hue.soft)),
        if (!picks && (t.mine || !rule)) Round('more', 'Options of ${t.title}', options, inner: 20, color: const Color(0x00000000)),
      ])));
  }));

  /// What is ticked, and what can be done with it. It floats over the end of the list.
  Widget _bar() {
    final (a, b, bytes) = _marked;
    final n = a.length + b.length;
    return ConstrainedBox(constraints: const BoxConstraints(maxWidth: 560), child: DecoratedBox(
      decoration: BoxDecoration(color: const Color(0xFF1C1823), borderRadius: BorderRadius.circular(22), boxShadow: const [BoxShadow(color: Color(0xCC000000), blurRadius: 30)]),
      child: Padding(padding: const EdgeInsets.fromLTRB(20, 12, 12, 12), child: Row(children: [
        Expanded(child: Text(n == 0 ? 'None selected' : bytes > 0 ? '$n selected, ${amountOf(bytes)}' : '$n selected', maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600, n == 0 ? Hue.soft : Hue.bright))),
        Pill('Done', () => setState(() => chosen = null)), const SizedBox(width: 10),
        Opacity(opacity: n == 0 ? .45 : 1, child: Press(label: 'Delete', onTap: n == 0 ? null : _deleteMarked, radius: 22, child: Container(
          height: 44, padding: const EdgeInsets.symmetric(horizontal: 18), alignment: Alignment.center, decoration: BoxDecoration(color: Hue.purple, borderRadius: BorderRadius.circular(22)),
          child: Row(mainAxisSize: MainAxisSize.min, children: [const Ic('trash', size: 20, color: Hue.on), const SizedBox(width: 9), Text('Delete', style: type(16, 600, Hue.on))])))),
      ]))));
  }

  /// How much is used and how much is left.
  List<Widget> _room(bool broad, String name, int used, int left, String below) => [
    SizedBox(height: broad ? 26 : 14), if (name.isNotEmpty) Padding(padding: const EdgeInsets.only(bottom: 10), child: Text(name, style: type(broad ? 17 : 15, 600, Hue.soft))), Far(used / (used + left + 1), height: 6), const SizedBox(height: 12),
    Text('${used == 0 ? 'Nothing' : amountOf(used)} used, ${amountOf(left)} free', style: type(broad ? 19 : 16, 600)), const SizedBox(height: 4),
    Text('Room for ${spell(left ~/ 700000 ~/ 60)} of HD', style: type(broad ? 19 : 16, 500, Hue.soft)),
    if (below.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 4), child: Text(below, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(14, 500, Hue.dim))),
  ];

  @override
  Widget build(BuildContext context) {
    final home = tapes.on, lost = [for (final t in tapes.planned) if (t.lost) t], next = [for (final t in tapes.planned) if (!t.lost) t]..sort((a, b) => a.start.compareTo(b.start));
    final room = Room.of(context), safe = MediaQuery.paddingOf(context), broad = room == Room.wide || room == Room.desk, strip = broad && room.aside(MediaQuery.sizeOf(context));
    final coming = [for (final p in plans.shown) if (p.coming) p]..sort((a, b) => a.start.compareTo(b.start)), done = _sorted([for (final p in plans.shown) if (!p.coming) p], (p) => p.start, (p) => p.title, (p) => p.bytes);
    final taped = _sorted([for (final t in tapes.done) if (!t.now) t], (t) => t.start, (t) => t.title, (t) => t.bytes), many = (home ? taped.length : 0) + done.length, goes = taped.any(_goes) || done.isNotEmpty;
    final used = plans.all.fold(0, (a, p) => a + p.bytes), left = free < 0 ? 0 : (free - Plans.spare).clamp(0, 1 << 62);
    final head = Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Semantics(header: true, child: Text('Recordings', style: type(broad ? 45 : 30, 700))),
      if (home) ..._room(broad, 'On LectusPlay Home', tapes.used, tapes.left, wrong),
      if (plans.canRecord && free >= 0 && (!home || used > 0)) ..._room(broad, home ? 'On this device' : '', used, left, 'Kept in ${plans.folder!.path}'),
    ]);
    Widget name(String s) => Padding(padding: const EdgeInsets.fromLTRB(12, 18, 12, 6), child: Semantics(header: true, child: Text(s, style: type(broad ? 21 : 18, 600))));
    Widget recorded(String s, {bool tools = true}) => !tools || many < 2 ? name(s) : Row(children: [
      Expanded(child: name(s)),
      Padding(padding: const EdgeInsets.only(top: 12), child: Semantics(label: 'Order, ${_orders[_order]}', button: true, excludeSemantics: true, onTap: _sort, child: Pill(_orders[_order] ?? _orders['new']!, _sort))),
      if (goes && chosen == null) Padding(padding: const EdgeInsets.only(left: 10, top: 12), child: Pill('Select', () => setState(() => chosen = {}))),
      const SizedBox(width: 12),
    ]);
    final rows = [
      if (home) ...[
        if (lost.isNotEmpty) name('Not everything fits'), for (final t in lost) _tape(t),
        if (next.isNotEmpty || tapes.done.any((t) => t.now)) name('Now and coming up'), for (final t in tapes.done) if (t.now) _tape(t), for (final t in next.take(40)) _tape(t),
        if (taped.isNotEmpty) recorded('Recorded'), for (final t in taped) _tape(t),
        if (tapes.series.isNotEmpty) name('Series'), for (final t in tapes.series) _tape(t, rule: true),
      ],
      if (coming.isNotEmpty) name(home ? 'Now and coming up, on this device' : 'Now and coming up'), for (final p in coming) _row(p),
      if (done.isNotEmpty) recorded(home ? 'Recorded on this device' : 'Recorded', tools: !home || taped.isEmpty), for (final p in done) _row(p),
      if (plans.shown.isEmpty && home && (tapes.done.isNotEmpty || tapes.planned.isNotEmpty || tapes.series.isNotEmpty)) const SizedBox.shrink()
      else if (plans.shown.isEmpty) Padding(padding: EdgeInsets.fromLTRB(12, broad ? 90 : 40, 12, 24), child: Text(plans.canRecord || tapes.may
        ? Room.touch ? 'Nothing recorded yet. Hold a channel or a programme in Live TV, then choose Record.' : 'Nothing recorded yet. Right click a channel or a programme in Live TV, then choose Record.'
        : 'No reminders yet. Hold a programme in Live TV, then choose Remind me.', style: type(broad ? 22 : 18, 500, Hue.soft, broad ? 30 : 25)))
      else if (coming.any((p) => p.record)) Padding(padding: const EdgeInsets.fromLTRB(12, 16, 12, 0), child: Text('LectusPlay has to be open while it records.', style: type(15, 500, Hue.dim))),
      if (home && homeOf(LibraryOf.read(context)).admin) Padding(padding: const EdgeInsets.fromLTRB(12, 18, 12, 0), child: Builder(builder: (context) => Line('gear', 'Settings', value: 'Room, adverts, folder', onTap: () { final b = context.findRenderObject()! as RenderBox; tapeSettings(context, beside: broad ? b.localToGlobal(Offset.zero) & b.size : null); }))),
    ];
    final back = Round('back', 'Back', () => Navigator.of(context).maybePop());
    final page = CallbackShortcuts(bindings: {const SingleActivator(LogicalKeyboardKey.escape): () => chosen != null ? setState(() => chosen = null) : Navigator.of(context).maybePop()}, child: Focus(autofocus: true, skipTraversal: true, child: broad
      ? Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          if (!strip) Padding(padding: EdgeInsets.fromLTRB(30 + safe.left, 40 + safe.top, 0, 0), child: back),
          Padding(padding: EdgeInsets.fromLTRB(strip ? 104 + safe.left : 34, 34 + safe.top, 0, 0), child: SizedBox(width: 310, child: head)), const SizedBox(width: 60),
          Expanded(child: ListView(padding: EdgeInsets.fromLTRB(0, 26 + safe.top, 56, chosen == null ? 60 : 130), children: [for (final r in rows) Align(alignment: Alignment.centerLeft, child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 940), child: r))])),
        ])
      : ListView(padding: EdgeInsets.fromLTRB(8 + safe.left, 10 + safe.top, 8 + safe.right, (chosen == null ? 30 : 110) + safe.bottom), children: [
          Align(alignment: Alignment.centerLeft, child: back), Padding(padding: const EdgeInsets.fromLTRB(12, 12, 12, 0), child: head), ...rows,
        ])));
    final whole = chosen == null ? page : Stack(children: [page, Positioned(left: 16 + safe.left, right: 16 + safe.right, bottom: 18 + safe.bottom, child: Center(child: _bar()))]);
    // Back first ends the choosing.
    return PopScope(canPop: chosen == null, onPopInvokedWithResult: (did, _) { if (!did) setState(() => chosen = null); }, child: Scaffold(backgroundColor: const Color(0xFF000000), body: strip ? Beside(here: 'tv', child: whole) : whole));
  }
}
