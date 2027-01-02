import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import 'bells.dart';
import 'data.dart';
import 'engine.dart';
import 'go.dart' show whyNot;
import 'home_sync.dart' show NoHome;
import 'live_data.dart';
import 'record.dart';
import 'screens/play_on.dart' show canOthers, screenWhy, screensOf;
import 'screens_out.dart';
import 'sport_art.dart';
import 'start.dart';
import 'thing.dart';
import 'tv_link.dart';

/// What the app does for a watch (docs/watch.md): it gathers the state, gives the native side the way to the TV, and does what only the app can.
/// The native side (ios/Runner/Hand.swift, WatchHand.kt) talks to the watch, also when this does not run.
class Wrist {
  Wrist(this.lib, this.plans, {TvLink? tv, this.open, this.front, this.every = const Duration(seconds: 2)}) : tv = tv ?? TvLink.one;
  static Wrist? one;
  static const channel = MethodChannel('lectusplay/watch');

  final Library lib;
  final Plans plans;
  final TvLink tv;

  /// Opens the player of this device.
  final Future<void> Function({Item? item, Episode? episode, Channel? channel})? open;

  /// Whether somebody looks at the app; from a pocket nothing new can begin.
  final bool Function()? front;
  final Duration every;

  static const most = 20, shows = 14, long = Duration(hours: 12);
  Timer? _tick, _soon;
  DateTime? _sent, _read;
  String _last = '', _channels = '', _told = '';
  bool _linked = false, _gone = false, _reading = false;
  Map<String, Object?>? _now;
  List<Channel> _favourites = const [];
  Map<String, List<Programme>> _guide = const {};

  Screens? get _screens => canOthers(lib) ? screensOf(lib) : null;
  Listenable? _heard;

  void begin() {
    _linked = tv.connected;
    channel.setMethodCallHandler((c) async => c.method == 'do' ? await answer('${c.arguments}') : throw MissingPluginException());
    tv.addListener(_tv);
    _heard = Listenable.merge([lib, plans, deck, sportArt, Start.came])..addListener(stir);
    _tick = Timer.periodic(every, (_) => stir());
    stir();
  }

  void dispose() {
    _gone = true;
    _tick?.cancel(); _soon?.cancel();
    tv.removeListener(_tv); _heard?.removeListener(stir);
    channel.setMethodCallHandler(null);
  }

  Future<void> _tell(String method, Object? what) async { try { await channel.invokeMethod<void>(method, what); } on PlatformException { /* no watch there */ } on MissingPluginException { /* nor here */ } }

  // ---- the way to the TV

  bool get _hasTv => tv.connected || lib.choice('watchTv', '') == 'yes';

  void _tv() {
    if (tv.connected) {
      final link = {'host': tv.host, 'port': tv.port, 'pass': tv.pass, 'name': 'Your TV'}, text = jsonEncode(link);
      if (text != _told) {
        _told = text;
        if (lib.choice('watchTv', '') != 'yes') lib.choose('watchTv', 'yes');
        if (!_linked) lib.choose('watchOn', 'tv');
        unawaited(_tell('link', link));
      }
    } else if (_linked) { forget(); }
    _linked = tv.connected;
    stir();
  }

  /// A TV that was linked before is kept for the watch, though the app itself asks for its code again.
  static bool keeps(Library lib) => one != null && lib.choice('watchTv', '') == 'yes';
  void forget() { _told = ''; lib.choose('watchTv', ''); unawaited(_tell('link', null)); stir(); }

  // ---- the state

  /// At most once a second, and only when something is different.
  void stir() {
    if (_gone || _soon != null) return;
    final left = _sent == null ? Duration.zero : const Duration(seconds: 1) - DateTime.now().difference(_sent!);
    _soon = Timer(left.isNegative ? Duration.zero : left, () async {
      _soon = null;
      // Before somebody came in, nobody knows whose favourites these may be.
      if (!Start.inside) return;
      await _favour();
      if (_gone) return;
      final text = jsonEncode(state());
      if (text == _last) return;
      _last = text; _sent = DateTime.now();
      await _tell('state', text);
    });
  }

  Future<void> _favour() async {
    if (_reading) return;
    _reading = true;
    try {
      final l = (await lib.channels(group: 'Favourites')).take(most).toList(), key = '${channelsOf(lib)} ${[for (final c in l) c.id].join(' ')}';
      if (key == _channels && _read != null && lib.now.difference(_read!).abs() < const Duration(minutes: 30)) { _favourites = l; return; }
      final now = lib.now, g = <String, List<Programme>>{};
      for (final c in l) {
        try { g[c.id] = [for (final p in await lib.guide(c)) if (p.end.isAfter(now) && p.start.isBefore(now.add(long))) p].take(shows).toList(); } catch (_) { /* then only its name */ }
      }
      _favourites = l; _guide = g; _channels = key; _read = now;
    } catch (_) { /* with the next change */ } finally { _reading = false; }
  }

  String get chosen {
    final c = lib.choice('watchOn', '');
    if (c == 'tv' && _hasTv || c == 'phone' || _screen(c) != null) return c;
    return _hasTv ? 'tv' : 'phone';
  }
  ScreenOut? _screen(String id) => id.startsWith('screen-') ? _screens?.all.where((s) => 'screen-${s.id}' == id).firstOrNull : null;

  Map<String, Object?> state() {
    final c = chosen, playing = _playing(c);
    return {
      'v': 1, 'ready': lib.services.isNotEmpty,
      'devices': [
        if (_hasTv) {'id': 'tv', 'name': 'Your TV', 'kind': 'tv', 'sub': tv.now == null ? '' : _ofTv(tv.now!)['title'], 'there': !tv.away, if (c == 'tv') 'chosen': true},
        {'id': 'phone', 'name': defaultTargetPlatform == TargetPlatform.iOS ? 'Your iPhone' : 'Your phone', 'kind': 'phone', 'sub': _here()?['title'] ?? '', 'there': true, if (c == 'phone') 'chosen': true},
        for (final s in _screens?.all ?? const <ScreenOut>[]) {'id': 'screen-${s.id}', 'name': s.name, 'kind': 'cast', 'sub': _ofScreen(s)?['title'] ?? '', 'there': true, if (c == 'screen-${s.id}') 'chosen': true},
      ],
      'now': ?_still(playing),
      'resume': ?playing != null || c == 'tv' ? null : _resume(),
      'on': [for (final f in _favourites) {'id': f.id, 'name': f.name, 'shows': [for (final p in _guide[f.id] ?? const <Programme>[]) {'name': p.name, 'from': p.start.millisecondsSinceEpoch, 'to': p.end.millisecondsSinceEpoch}]}],
      'bells': [for (final p in ([for (final p in plans.shown) if (!p.record && p.coming) p]..sort((a, b) => a.start.compareTo(b.start))).take(30)) bellOf(p)],
    };
  }

  Map<String, Object?>? _playing(String c) => c == 'tv' ? switch (tv.now) { final n? => _ofTv(n), _ => null } : c == 'phone' ? _here() : switch (_screen(c)) { final s? => _ofScreen(s), _ => null };

  /// The time goes by without news: only when somebody pressed or wound is it told again.
  Map<String, Object?>? _still(Map<String, Object?>? n) {
    final was = _now;
    if (n == null) return _now = null;
    if (was != null && [for (final k in const ['title', 'sub', 'live', 'paused', 'length']) k].every((k) => was[k] == n[k])) {
      final at = was['at'] as int?, told = was['told']! as int;
      if (at == null || ((n['at'] as int? ?? 0) - (at + (was['paused'] == true ? 0 : ((n['told']! as int) - told) ~/ 1000))).abs() <= 3) return was;
    }
    return _now = n;
  }

  int get _ms => lib.now.millisecondsSinceEpoch;

  /// On a channel the programme is the large one, and the line shows how far that is.
  Map<String, Object?> _live(String channel, String said, bool paused) {
    final f = _favourites.where((c) => c.name == channel).firstOrNull, p = _guide[f?.id]?.where((p) => p.on(lib.now)).firstOrNull;
    final name = p?.name ?? said;
    return {'title': name.isEmpty ? channel : name, 'sub': name.isEmpty ? '' : channel, 'live': true, 'paused': paused, if (p != null) ...{'at': lib.now.difference(p.start).inSeconds, 'length': p.end.difference(p.start).inSeconds}, 'told': _ms};
  }

  Map<String, Object?> _ofTv(OnTv n) => n.live ? _live(n.title, n.sub.replaceFirst(RegExp(r', until \d\d:\d\d$'), ''), n.paused)
    : {'title': n.title, 'sub': n.sub, 'live': false, 'paused': n.paused, 'at': n.at, if (n.length > 0) 'length': n.length, 'told': _ms};

  Map<String, Object?>? _here() {
    final p = deck.playing, e = deck.engine;
    if (p == null || e == null) return null;
    if (p.live) return _live(p.channel?.name ?? p.title, '', !e.playing && !e.waiting);
    return {'title': p.episode?.name ?? p.item?.name ?? p.title, 'sub': p.episode == null ? '' : 'S${p.episode!.season} E${p.episode!.number}, ${p.item?.name ?? ''}', 'live': false, 'paused': !e.playing && !e.waiting,
      'at': e.position.inSeconds, if (e.length.inSeconds > 0) 'length': e.length.inSeconds, 'told': _ms};
  }

  Map<String, Object?>? _ofScreen(ScreenOut s) {
    final n = _screens?.on == s.id ? _screens!.now : s.now;
    if (n == null || !n.on || n.hidden) return null;
    if (n.live) return _live(n.one?.title ?? '', n.one?.line ?? '', !n.plays);
    return {'title': n.one?.title ?? s.name, 'sub': n.one?.line ?? '', 'live': false, 'paused': !n.plays, 'at': n.at.inSeconds, if (n.whole > 0) 'length': n.whole ~/ 1000, 'told': _ms};
  }

  Map<String, Object?>? _resume() => switch (lib.resume.firstOrNull) { final r? => {'id': r.item.id, 'title': r.item.name, 'sub': r.left > 0 ? '${spell(r.left)} left' : r.note}, _ => null };

  // ---- what the watch asks

  Future<String> answer(String text) async {
    var said = '';
    try {
      final m = jsonDecode(text) as Map<String, dynamic>;
      said = await _do('${m['do']}', '${m['id'] ?? ''}');
    } on NoHome catch (e) { said = screenWhy(e, _screen(chosen)?.name ?? 'The screen'); } catch (e) { said = e is FormatException || e is TypeError ? 'Not understood' : whyNot(e); }
    await _favour();
    return jsonEncode({'ok': said.isEmpty, 'said': said, 'state': state()});
  }

  Future<String> _do(String what, String id) async {
    if (what == 'look') { unawaited(_screens?.once()); return ''; }
    if (what == 'device') {
      if (id != 'phone' && !(id == 'tv' && _hasTv) && _screen(id) == null) return 'This device is no longer there.';
      lib.choose('watchOn', id);
      if (_screen(id) case final s? when s.now != null) _screens!.take(s);
      return '';
    }
    final c = chosen;
    // The native side does this by itself, for as long as the TV knows this phone.
    if (c == 'tv') return 'Connect your phone to the TV again.';
    return switch (_screen(c)) { final s? => _onScreen(s, what, id), _ => _onPhone(what, id) };
  }

  Future<Channel?> _channel(String id) async => _favourites.where((f) => f.id == id).firstOrNull ?? plans.shown.where((p) => p.channel.id == id).firstOrNull?.channel;

  Future<String> _onPhone(String what, String id) async {
    final e = deck.engine, p = deck.playing;
    if (what == 'watch' || what == 'resume') {
      if (open == null || front?.call() == false) return 'Open LectusPlay on your ${defaultTargetPlatform == TargetPlatform.iOS ? 'iPhone' : 'phone'} first.';
      if (what == 'watch') { final c = await _channel(id); if (c == null) return 'This channel is no longer among your favourites.'; unawaited(open!(channel: c)); return ''; }
      final r = lib.resume.where((r) => r.item.id == id).firstOrNull;
      if (r == null) return 'It is no longer there.';
      unawaited(open!(item: r.item, episode: r.episode));
      return '';
    }
    if (e == null || p == null) return 'Nothing is playing.';
    switch (what) {
      case 'pause': e.playing ? e.pause() : e.play();
      case 'back' || 'on':
        if (p.live) return 'A channel cannot be wound from here.';
        final to = e.position + Duration(seconds: what == 'on' ? 10 : -10);
        e.seek(to.isNegative ? Duration.zero : e.length > Duration.zero && to > e.length ? e.length : to);
      case 'louder' || 'quieter': e.volume = (e.volume + (what == 'louder' ? .1 : -.1)).clamp(0, 1).toDouble();
      case 'next' || 'before':
        final i = _favourites.indexWhere((f) => f.id == p.channel?.id);
        if (!p.live || _favourites.length < 2) return 'There is no other favourite channel.';
        deck.play(await lib.open(channel: _favourites[i < 0 ? 0 : (i + (what == 'next' ? 1 : -1)) % _favourites.length]));
      default: return 'Not understood';
    }
    await Future<void>.delayed(const Duration(milliseconds: 150));
    return '';
  }

  Future<String> _onScreen(ScreenOut s, String what, String id) async {
    final l = _screens!;
    if (what == 'watch') {
      final c = await _channel(id), t = c == null ? null : Thing.of(lib, channel: c), call = t?.onScreen(lib);
      if (call == null) return '${s.name} cannot play this.';
      await l.play(s, [call], things: [t!]);
      return '';
    }
    if (what == 'resume') return 'Start it on your phone.';
    if (l.on != s.id) l.take(s);
    final n = l.now;
    if (n == null || !n.on) return 'Nothing is playing.';
    switch (what) {
      case 'pause': await l.tell(n.plays ? 'pause' : 'go');
      case 'back' || 'on': if (n.live) return 'A channel cannot be wound from here.'; await l.tell('to', (n.at.inMilliseconds + (what == 'on' ? 10000 : -10000)).clamp(0, n.whole > 0 ? n.whole : 1 << 40));
      case 'louder' || 'quieter': if (n.volume == null) return '${s.name} does not let others change the volume.'; await l.tell('volume', (n.volume! + (what == 'louder' ? .05 : -.05)).clamp(0, 1));
      case 'next' || 'before':
        if (n.live && _favourites.length > 1) {
          final i = _favourites.indexWhere((f) => f.name == n.one?.title);
          return _onScreen(s, 'watch', _favourites[i < 0 ? 0 : (i + (what == 'next' ? 1 : -1)) % _favourites.length].id);
        }
        final to = n.item + (what == 'next' ? 1 : -1);
        if (to < 0 || to >= n.items.length) return 'There is nothing else.';
        await l.tell('item', to);
      default: return 'Not understood';
    }
    return '';
  }

  /// Phones only: others have no watch.
  static void start(Library lib, Plans plans, {Future<void> Function({Item? item, Episode? episode, Channel? channel})? open, bool Function()? front}) {
    if (!kIsWeb && (Platform.isIOS || Platform.isAndroid)) one = Wrist(lib, plans, open: open, front: front)..begin();
  }
}
