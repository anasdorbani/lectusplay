import 'dart:async';

import 'package:flutter/widgets.dart';

import '../data.dart';
import '../look.dart';
import '../parts.dart';
import '../record.dart';
import '../tapes.dart';
import 'lib_parts.dart' show many;
import 'live_guide.dart';
import 'live_more.dart';
import 'player.dart';
import 'player_panel.dart';
import 'services.dart' show typed;

/// Record, the whole series, and what to do when too much is wanted at once: on LectusPlay Home where it can, else on this device.

/// Everything that changes when something is recorded or planned, wherever that is.
Listenable get recorders => Listenable.merge([plans, tapes]);

/// What is recorded on this channel now, by Home or by this device: [stop] is null when somebody else asked for it.
({VoidCallback? stop})? taping(BuildContext context, Channel c) {
  if (tapes.running(c) case final t?) return (stop: t.mine ? () => unawaited(_did(context, () => tapes.undo(t), 'Stopped. What is there stays.')) : null);
  if (plans.recording(c) case final p?) return (stop: () => plans.cancel(p));
  return null;
}
bool mayTape(Channel c) => tapes.can(c) || plans.canRecord;

/// The dot of a programme: true for a recording, false for a reminder, null for neither.
bool? dotOf(Channel c, Programme p) => tapes.at(c, p) != null ? true : plans.of(c, p)?.record;

/// Now, or when it is on. Without a programme Home records for two hours.
Future<void> tape(BuildContext context, Channel c, [Programme? p, String kind = 'once']) async {
  final now = LibraryOf.read(context).now;
  if (!tapes.can(c)) {
    final later = p != null && p.start.isAfter(now);
    unawaited(plans.record(c, p));
    return say(context, later ? 'It will be recorded while LectusPlay is open' : tapes.on ? 'Recording on this device' : 'Recording');
  }
  try {
    final r = await tapes.record(c, kind: p == null ? 'time' : kind, title: p?.name ?? c.name, about: p?.plot ?? '', start: p?.start ?? now, stop: p?.end ?? now.add(const Duration(hours: 2)));
    if (!context.mounted) return;
    if (r.clash case final t?) { await clash(context, t); } else { say(context, r.words); }
  } catch (e) { if (context.mounted) say(context, Tapes.words(e)); }
}

Future<bool> _did(BuildContext context, Future<Object?> Function() f, [String? done]) async {
  try { await f(); if (done != null && context.mounted) say(context, done); return true; } catch (e) { if (context.mounted) say(context, Tapes.words(e)); return false; }
}

/// What the sheet of a channel or a programme has about recording.
List<Widget> tapeDeeds(BuildContext context, Library lib, Channel c, Programme? p, {bool gone = false}) {
  final now = lib.now, later = p != null && p.start.isAfter(now), past = p != null && !p.end.isAfter(now), t = p == null ? tapes.running(c) : tapes.at(c, p), own = p == null || past ? null : plans.of(c, p), here = plans.recording(c);
  if (t != null) {
    final rule = tapes.ruleOf(t);
    return [
      if (!t.mine) Deed('record', t.now ? 'Is being recorded' : 'Will be recorded', () {}, ink: Hue.bad)
      else if (t.lost) Deed('record', 'Not everything fits', () => clash(context, t), ink: Hue.wait, on: true)
      else Deed('record', t.now ? 'Stop recording' : 'Don’t record', () => _did(context, () => tapes.undo(t), t.now ? 'Stopped. What is there stays.' : 'Not recorded'), ink: Hue.bad),
      if (rule != null && rule.mine && rule.kind == 'series') Deed('layers', 'The series', () => series(context, rule), on: true),
    ];
  }
  if (here != null && !later) return [Deed('record', 'Stop recording', () => plans.cancel(here), ink: Hue.bad)];
  if (own != null && own.record) return [Deed('record', 'Don’t record', () => plans.cancel(own), ink: Hue.bad)];
  if (tapes.can(c)) {
    // What is over can still be fetched where the service keeps it.
    if (past && gone) return const [];
    return [
      Deed('record', 'Record', () => tape(context, c, p)),
      if (p != null && !past) Deed('layers', 'Record the whole series', () => tape(context, c, p, 'series')),
      if (p == null) Deed('clock', 'Record a time', () => aTime(context, c), on: true),
    ];
  }
  return [if (plans.canRecord && !past) Deed('record', 'Record', () => tape(context, c, p))];
}

// ---------------------------------------------------------------- too many at once

String _when(BuildContext context, DateTime t) => '${dayName(t, LibraryOf.read(context).now)} at ${clock(t)}';

Future<void> clash(BuildContext context, Tape t, {Rect? at}) => panel<void>(context, label: 'Not everything fits', beside: at, build: (_) {
  final others = [for (final id in t.others) ?tapes.planned.where((o) => o.id == id && o.mine).firstOrNull];
  return PanelList(t.head.isEmpty ? '${t.title} is not recorded' : t.head, [
    if (t.words.isNotEmpty) _About(t.words),
    for (final a in t.again.take(4)) Deed('clock', 'Take ${_when(context, a.start)}', () => _did(context, () => tapes.send('POST', '/take/${t.id}', {'sid': a.sid, 'channel': a.channel, 'start': a.start.millisecondsSinceEpoch}), '${t.title} will be recorded ${_when(context, a.start)}'),
      note: a.sid == t.sid && a.channel == t.channel ? '' : a.name),
    for (final o in others.take(4)) Deed('off', 'Leave out ${o.title}', () => _did(context, () => tapes.undo(o), '${t.title} takes its place')),
    Deed('off', 'Leave this one out', () => _did(context, () => tapes.undo(t), 'Not recorded')),
  ]);
});

class _About extends StatelessWidget {
  const _About(this.text);
  final String text;
  @override
  Widget build(BuildContext context) => Padding(padding: const EdgeInsets.fromLTRB(14, 0, 14, 10), child: Text(text, style: type(15, 500, Hue.soft, 21)));
}

// ---------------------------------------------------------------- a time, a series, the settings

/// Built anew with each press; what was pressed last is sent, a moment after it.
class _Sheet extends StatefulWidget {
  const _Sheet(this.build);
  final List<Widget> Function(BuildContext context, void Function(VoidCallback change, [String path, Map<String, Object?> Function()? body]) set) build;
  @override
  State<_Sheet> createState() => _SheetState();
}

class _SheetState extends State<_Sheet> {
  final _soon = <String, (Timer, VoidCallback)>{};
  @override
  void dispose() { for (final (t, go) in _soon.values) { if (t.isActive) { t.cancel(); go(); } } super.dispose(); }
  void _set(VoidCallback change, [String path = '', Map<String, Object?> Function()? body]) {
    setState(change);
    if (body == null) return;
    final what = '$path ${body().keys.first}', above = Navigator.of(context, rootNavigator: true).context;
    void go() => unawaited(_did(above, () => tapes.send('PUT', path, body())));
    _soon[what]?.$1.cancel();
    _soon[what] = (Timer(const Duration(milliseconds: 600), go), go);
  }
  @override
  Widget build(BuildContext context) { final l = widget.build(context, _set); return Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: l); }
}

int _next(List<int> of, int now, int by) { final i = of.indexWhere((x) => x >= now); return of[((i < 0 ? of.length - 1 : i) + by).clamp(0, of.length - 1)]; }

/// Whatever is on, on a channel without a guide or at another time than its programmes.
Future<void> aTime(BuildContext context, Channel c, {Rect? beside}) {
  final now = LibraryOf.read(context).now;
  var at = DateTime(now.year, now.month, now.day, now.hour, (now.minute ~/ 15 + 1) * 15), long = 60, week = false;
  return panel<void>(context, label: 'Record a time', beside: beside, build: (_) => PanelList('Record a time', mark: MarkOf(c, size: 34), [_Sheet((_, set) {
    void move(DateTime t) { if (t.isAfter(now.subtract(const Duration(minutes: 1))) && t.difference(now).inDays < 14) set(() => at = t); }
    return [
      SideShift('Day', dayName(at, now), (n) => move(DateTime(at.year, at.month, at.day + n, at.hour, at.minute))),
      SideShift('Begins', clock(at), (n) => move(at.add(Duration(minutes: 15 * n)))),
      SideShift('How long', spell(long), (n) => set(() => long = (long + 15 * n).clamp(15, 720))),
      SideRow('Every week', () => set(() => week = !week), icon: 'calendar', end: Switched(week)),
      const SizedBox(height: 8),
      Deed('record', 'Record', () => _did(context, () async {
        final r = await tapes.record(c, kind: 'time', title: c.name, start: at, stop: at.add(Duration(minutes: long)), week: week ? 1 << (at.weekday - 1) : 0);
        if (!context.mounted) return null;
        if (r.clash case final t?) { unawaited(clash(context, t)); } else { say(context, '${c.name} will be recorded ${_when(context, at)}'); }
        return null;
      }), ink: Hue.bad),
    ];
  })]));
}

const _minutes = [-1, 0, 1, 2, 5, 10, 15, 30, 60];
String _some(int? n) => n == null || n < 0 ? 'As set' : n == 0 ? 'No' : '$n min';
int? _step(int? now, int by) { final n = _next(_minutes, now ?? -1, by); return n < 0 ? null : n; }

/// The rules of a series, or of a time each week.
Future<void> series(BuildContext context, Tape r, {Rect? beside}) => panel<void>(context, label: r.title, beside: beside, build: (_) => PanelList(r.title, [
  _About([r.name, if (r.kind != 'series') 'every week at ${clock(r.start)}'].join(', ')),
  _Sheet((_, set) {
    final path = '/rule/${r.id}';
    return [
      if (r.kind == 'series') SideRow('Only new episodes', () => set(() => r.onlyNew = !r.onlyNew, path, () => {'only_new': r.onlyNew}), icon: 'check', end: Switched(r.onlyNew)),
      if (r.kind == 'series') SideRow('On any channel', () => set(() => r.anyChannel = !r.anyChannel, path, () => {'any_channel': r.anyChannel}), icon: 'live', end: Switched(r.anyChannel)),
      SideShift('Keep', r.count == 0 ? 'All' : 'Last ${r.count}', (n) => set(() => r.count = _next(const [0, 3, 5, 10, 20], r.count, n), path, () => {'keep': r.count})),
      SideShift('Begin earlier', _some(r.before), (n) => set(() => r.before = _step(r.before, n), path, () => {'before': r.before})),
      SideShift('End later', _some(r.after), (n) => set(() => r.after = _step(r.after, n), path, () => {'after': r.after})),
    ];
  }),
  Deed('off', 'Stop recording it', () => _did(context, () => tapes.send('DELETE', '/rule/${r.id}'), 'Not recorded any more. What is there stays.'), ink: Hue.bad),
]));

/// For the admin: where recordings go, how much room they take, and tuners in the house.
Future<void> tapeSettings(BuildContext context, {Rect? beside}) async {
  final Map<String, dynamic> s;
  try { s = (await tapes.settings()); } catch (e) { if (context.mounted) say(context, Tapes.words(e)); return; }
  if (!context.mounted) return;
  int n(String k) => s[k] is num ? (s[k] as num).toInt() : 0;
  await panel<void>(context, label: 'Recording', beside: beside, build: (_) => PanelList('Recording', [
    const _About('By LectusPlay Home, for everybody'),
    _Sheet((_, set) => [
      SideShift('Room it may take', n('limit') == 0 ? 'All' : n('limit') >= 1000 ? '${n('limit') ~/ 1000} TB' : '${n('limit')} GB', (d) => set(() => s['limit'] = _next(const [0, 50, 100, 200, 500, 1000, 2000, 4000], n('limit'), d), '/settings', () => {'limit': n('limit')})),
      for (final (k, name) in const [('before', 'Begin earlier'), ('after', 'End later')]) SideShift(name, _some(n(k)), (d) => set(() => s[k] = _next(_minutes, n(k), d).clamp(0, 60), '/settings', () => {k: n(k)})),
      SideRow('Find adverts', () => set(() => s['adverts'] = s['adverts'] != true, '/settings', () => {'adverts': s['adverts'] == true}), icon: 'skip', end: Switched(s['adverts'] == true)),
    ]),
    Deed('folder', 'Folder', () => typed(context, 'Folder for recordings', [('On the computer of LectusPlay Home', '${s['folder'] ?? ''}', false)], (l) async {
      try { await tapes.send('PUT', '/settings', {'folder': l.first}); if (context.mounted) say(context, 'Recordings go there from now on'); return null; } catch (e) { return Tapes.words(e); }
    }), note: '${s['folder'] ?? ''}'.isEmpty ? 'Beside its data' : '', on: true),
    Deed('search', 'Find tuners', () => _tuners(context), note: 'HDHomeRun', on: true),
  ]));
}

/// A box at the aerial or the cable, in this network. It becomes a TV service like any other.
Future<void> _tuners(BuildContext context) async {
  final lib = LibraryOf.read(context);
  say(context, 'Looking around at home…');
  final List<Map<String, dynamic>> l;
  try { l = [for (final m in ((await tapes.send('POST', '/tuners') as Map?)?['found'] as List?) ?? const []) if (m is Map && '${m['url']}'.startsWith('http')) m.cast<String, dynamic>()]; } catch (e) { if (context.mounted) say(context, Tapes.words(e)); return; }
  if (!context.mounted) return;
  if (l.isEmpty) { say(context, 'No tuner found. It has to be on, and in the same network as LectusPlay Home.'); return; }
  await panel<void>(context, label: 'Tuners', build: (_) => PanelList('Tuners', [
    const _About('Choose one to add its channels'),
    for (final m in l) Deed('live', '${m['name'] ?? ''}'.isEmpty ? 'Tuner' : '${m['name']}', () => _tuner(context, lib, '${m['url']}'),
      note: many((m['channels'] as List?)?.length ?? 0, 'channel'), on: true),
  ]));
}

/// The same tuner once more stays one service.
Future<void> _tuner(BuildContext context, Library lib, String url) async {
  say(context, 'Its channels are on their way');
  var good = false;
  try { await for (final l in lib.signIn(SignIn.playlist(url))) { good = l.isNotEmpty && !l.any((s) => s.failed); } } catch (_) { good = false; }
  if (context.mounted) say(context, good ? 'The channels of the tuner are there' : 'The tuner does not answer');
}

// ---------------------------------------------------------------- one recording

Future<void> playTape(BuildContext context, Tape t) async {
  try {
    final p = await tapes.open(t);
    if (context.mounted) await Navigator.of(context, rootNavigator: true).push(PageRouteBuilder<void>(pageBuilder: (_, _, _) => PlayerScreen(p), transitionDuration: const Duration(milliseconds: 220), transitionsBuilder: (_, a, _, child) => FadeTransition(opacity: a, child: child)));
  } catch (e) { if (context.mounted) say(context, e is StateError ? e.message : Tapes.words(e)); }
}

/// What can be done with one: from the list, or with its button.
Future<void> tapeOptions(BuildContext context, Tape t, {Channel? channel, VoidCallback? watch, Rect? beside}) {
  if (t.lost) return clash(context, t, at: beside);
  final rule = tapes.ruleOf(t), done = !t.now && t.will.isEmpty;
  return panel<void>(context, label: t.title, beside: beside, build: (_) => PanelList(t.title, mark: channel == null ? null : MarkOf(channel, size: 40), [
    _About([if (t.sub.isNotEmpty) t.sub, '${t.name}, ${_when(context, t.start)}', if (t.words.isNotEmpty) t.words else if (t.missing >= 30) '${spell((t.missing / 60).ceil())} missing'].join('. ')),
    if (t.now && watch != null) Deed('play', 'Watch the channel', watch),
    if (done && t.item.isNotEmpty) Deed('play', 'Watch', () => playTape(context, t)),
    if (t.mine && !done) Deed('off', t.now ? 'Stop recording' : 'Don’t record', () => _did(context, () => tapes.undo(t), t.now ? 'Stopped. What is there stays.' : 'Not recorded'), ink: Hue.bad),
    if (t.mine && done && !t.failed) _Sheet((_, set) => [SideRow('Never delete it to make room', () => set(() => t.keep = !t.keep, '/${t.id}', () => {'keep': t.keep}), icon: 'heart', end: Switched(t.keep))]),
    if (rule != null && rule.mine) Deed('layers', rule.kind == 'series' ? 'The series' : 'Every week', () => series(context, rule), on: true),
    if (t.mine && done) Deed('trash', 'Delete', () => _did(context, () => tapes.send('DELETE', '/${t.id}'), 'Deleted'), note: t.bytes > 0 ? amountOf(t.bytes) : ''),
  ]));
}

/// "820 MB" or "12.4 GB".
String amountOf(int bytes) => bytes < 1000000000 ? '${(bytes / 1000000).ceil()} MB' : '${(bytes / 1000000000).toStringAsFixed(bytes < 100000000000 ? 1 : 0)} GB';
