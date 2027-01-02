import 'dart:async';
import 'dart:convert';
import 'dart:ui' show Color;

import 'package:flutter/widgets.dart' show AppLifecycleListener, AppLifecycleState, WidgetsBinding;

import 'data.dart';
import 'live_data.dart';
import 'notices.dart';
import 'record.dart';
import 'screens/matches.dart' show Duel, teamColor, teamLetters;
import 'sport_art.dart';
import 'start.dart';

/// The two sides of "Cup: Harbour City v Northgate"; null for anything else.
(String, String)? sidesOf(String title) {
  final m = RegExp(r'^(?:.*: )?(.{2,60}?) (?:v|vs|vs\.) (.{2,60})$', caseSensitive: false).firstMatch(title.trim());
  return m == null ? null : (m[1]!.trim(), m[2]!.trim());
}

/// A reminder as the watches know it (docs/watch.md), and what its notification carries.
Map<String, Object?> bellOf(Plan p) {
  final sides = sidesOf(p.title);
  String hex(Color c) => '#${(c.toARGB32() & 0xFFFFFF).toRadixString(16).padLeft(6, '0')}';
  final look = sides == null ? null : sportArt.look(Game(sides.$1, sides.$2));
  final a = sides == null ? null : Color(look!.one ?? teamColor(sides.$1).toARGB32());
  var b = sides == null ? null : Color(look!.two ?? teamColor(sides.$2).toARGB32());
  if (b != null && Duel.near(a!, b)) b = Color.lerp(b, const Color(0xFF000000), .5);
  return {'id': '${p.id}', 'title': p.title, if (sides != null) ...{'one': teamLetters(sides.$1), 'two': teamLetters(sides.$2), 'oneColor': hex(a!), 'twoColor': hex(b!)},
    'channel': p.channel.id, 'on': p.channel.name, 'from': p.start.millisecondsSinceEpoch};
}

/// A notification of the system that waits for its time.
typedef Ring = ({int id, DateTime at, String title, String words, String payload});

/// Hands the reminders to the system ahead of time, so that they come when the app is closed too, and to a watch by themselves. It keeps them right: taken back, moved with the guide, never twice.
/// While the app is in front the system stays quiet; then the app itself says it as the programme begins (lib/screens/live_card.dart).
class Bells {
  Bells(this.lib, this.plans, {Notices? notices}) : _own = notices;
  static Bells? one;
  final Library lib;
  final Plans plans;
  final Notices? _own;
  Notices get notices => _own ?? Notices.one;

  static const ahead = Duration(minutes: 10), _first = 0x20000000, most = 50; // iOS keeps 64
  AppLifecycleListener? _life;
  Timer? _next, _soon;
  bool front = true;
  String _channels = '';

  void begin() {
    front = WidgetsBinding.instance.lifecycleState == null || WidgetsBinding.instance.lifecycleState == AppLifecycleState.resumed;
    _life = AppLifecycleListener(onResume: () { front = true; stir(); unawaited(move()); }, onHide: () { front = false; unawaited(sync()); });
    plans.addListener(stir);
    lib.addListener(_guide);
    notices.bells((payload) { if (planOf(payload) case final p?) plans.word.value = p; });
    _guide();
    stir();
  }

  void dispose() { _life?.dispose(); _next?.cancel(); _soon?.cancel(); plans.removeListener(stir); lib.removeListener(_guide); notices.bells(null); }

  /// Several changes at once are one.
  void stir() => _soon ??= Timer(const Duration(milliseconds: 300), () { _soon = null; unawaited(sync()); });

  /// Who pressed a notification sees the reminder in the app, with the button to watch.
  static Plan? planOf(String payload) {
    if (!payload.startsWith('bell ')) return null;
    try {
      final m = jsonDecode(payload.substring(5)) as Map<String, dynamic>, start = DateTime.fromMillisecondsSinceEpoch(m['from'] as int);
      return Plan(id: -1, record: false, title: '${m['title']}', start: start, stop: start.add(const Duration(hours: 2)), channel: Channel(id: '${m['channel']}', name: '${m['on']}'));
    } catch (_) { return null; }
  }

  /// What the system should have waiting now.
  List<Ring> wanted(DateTime now) {
    final l = <Ring>[];
    for (final p in plans.all) {
      if (p.record || !p.coming || !p.start.isAfter(now) || !plans.mayName(p.channel)) continue;
      // Once it has its time it keeps it: who was told ten minutes before is not told again as it begins.
      final early = p.start.subtract(ahead), kept = p.rings > 0 && p.rings <= p.start.millisecondsSinceEpoch ? DateTime.fromMillisecondsSinceEpoch(p.rings) : null;
      final at = kept ?? (early.isAfter(now) ? early : p.start);
      if (!at.isAfter(now)) continue;
      p.rings = at.millisecondsSinceEpoch;
      // Android shows it over the open app too; what is due in a moment is taken back there.
      if (front && !notices.quiet && at.difference(now) < const Duration(seconds: 20)) continue;
      l.add((id: _first + p.id, at: at, title: p.title, words: 'At ${clock(p.start)} on ${p.channel.name}', payload: 'bell ${jsonEncode(bellOf(p))}'));
    }
    l.sort((a, b) => a.at.compareTo(b.at));
    return l.take(most).toList();
  }

  Future<void> _line = Future.value();
  Future<void> sync() => _line = _line.then((_) => _sync()).catchError((_) {});
  Future<void> _sync() async {
    if (!notices.rings) return;
    final before = {for (final p in plans.all) p.id: p.rings}, l = wanted(lib.now);
    if (plans.all.any((p) => before[p.id] != p.rings)) plans.keep();
    if (l.isNotEmpty && !notices.allowed && front && Start.inside && lib.choice('bellAsked', '').isEmpty) { lib.choose('bellAsked', 'yes'); await notices.allow(); }
    final there = await notices.waiting();
    for (final MapEntry(key: id, value: payload) in there.entries) { if (!l.any((r) => r.id == id && r.payload == payload)) await notices.hush(id); }
    for (final r in l) { if (there[r.id] != r.payload) await notices.ring(r); }
    _next?.cancel();
    if (front && !notices.quiet && l.isNotEmpty) {
      final left = l.first.at.difference(lib.now) - const Duration(seconds: 15);
      _next = Timer(left.isNegative ? Duration.zero : left, () => unawaited(sync()));
    }
  }

  void _guide() { final c = channelsOf(lib); if (c != _channels) { _channels = c; stir(); unawaited(move()); } } // somebody else may watch now, from whom some channels are hidden

  /// A match that the guide now has at another time takes its reminder along.
  Future<void> move() async {
    for (final p in plans.all.where((p) => !p.record && p.state == 'wait').toList()) {
      final List<Programme> l;
      try { l = await lib.guide(p.channel); } catch (_) { continue; }
      final same = [for (final x in l) if (x.name == p.title && x.end.isAfter(lib.now) && x.start.difference(p.start).abs() < const Duration(hours: 12)) x];
      if (same.isEmpty || same.any((x) => x.start == p.start)) continue;
      same.sort((a, b) => a.start.difference(p.start).abs().compareTo(b.start.difference(p.start).abs()));
      plans.move(p, same.first.start, same.first.end);
    }
  }
}
