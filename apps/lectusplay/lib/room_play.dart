import 'dart:async';
import 'dart:math';

import 'engine.dart';
import 'follow.dart';
import 'together.dart';

/// Keeps the player of this device with its room: four times a second it looks where the others are (docs/home.md, "What a device does").
class RoomPlay {
  RoomPlay(this.rooms, {required this.engine, required this.ready});
  final Rooms rooms;

  /// The engine that plays now, and whether it plays what the room watches.
  final Engine Function() engine;
  final bool Function() ready;

  /// The step it did, how long the last jumps took, and the last looks at how far it is ahead of the others.
  int _step = -1;
  final _costs = <int>[], _looks = <int>[];
  bool _fixing = false;

  /// On its way since then, to this place.
  int? _left;
  int _to = 0;

  String _said = '';
  int _saidAt = 0, _saidStep = -1;
  bool _tells = false;

  int get _cost => _costs.isEmpty ? 1000 : _costs.reduce((a, b) => a + b) ~/ _costs.length;

  /// It has nothing to show, or is still on its way.
  bool get loads => !ready() || engine().waiting || _left != null;

  /// Something else is opened now: it has to find its place again.
  void anew() { _step = -1; _looks.clear(); _left = null; }

  void tick() {
    final r = rooms.room;
    if (r == null) return;
    if (r.title.live) { _step = r.place.step; return _am(ready() && !engine().waiting); }
    if (ready() && rooms.clock.knows) _follow(r);
    _am(!loads && _step == r.place.step);
  }

  void _follow(TheRoom r) {
    final e = engine(), now = rooms.now, ms = e.position.inMilliseconds;
    if (e.ended || e.failure != null) return;
    _arrive(r, e, ms);
    final to = r.place.now(now);
    _looks.add(ms - to);
    if (_looks.length > 5) _looks.removeAt(0);
    final middle = ([..._looks]..sort())[_looks.length ~/ 2];
    switch (follow(r.place, Me(ms: to + middle, step: _step, plays: e.playing, loads: e.waiting || _left != null, speeds: true, fixing: _fixing, cost: _cost), now)) {
      case Jumps(:final to):
        final most = e.length.inMilliseconds;
        _to = most > 0 ? min(to, max(0, most - 500)) : to;
        _step = r.place.step; _looks.clear(); _left = rooms.here;
        _speed(e, 1);
        e.seek(Duration(milliseconds: _to));
        r.place.runs ? e.play() : e.pause();
      case Stands(): _speed(e, 1); if (e.playing) { e.pause(); _looks.clear(); }
      case Plays(:final speed): _speed(e, speed / 100); if (!e.playing) { e.play(); _looks.clear(); }
      case Waits(): break;
    }
  }

  void _speed(Engine e, double v) { _fixing = v != 1; if ((e.speed - v).abs() > .001) e.speed = v; }

  /// After a jump it is there once the picture stands or moves at the new place. How long that took counts for the next one.
  void _arrive(TheRoom r, Engine e, int ms) {
    final left = _left;
    if (left == null) return;
    final took = rooms.here - left;
    if (e.waiting || took < 150) return;
    final there = e.playing ? ms > _to && ms < _to + 5000 : (ms - _to).abs() < 1500;
    if (!there && took < 15000) return;
    _left = null;
    if (there && e.playing) { _costs.add(max(0, took - (ms - _to))); if (_costs.length > 3) _costs.removeAt(0); }
  }

  /// Tells how it is here: at once when that changes, else every five seconds.
  void _am(bool ready) {
    final how = ready ? 'in' : 'loading', now = rooms.here;
    if (_tells || how == _said && _step == _saidStep && now - _saidAt < 5000) return;
    _said = how; _saidAt = now; _saidStep = _step; _tells = true;
    unawaited(rooms.say('am', {'is': how, 'at': max(0, engine().position.inMilliseconds), 'step': max(0, _step), 'trip': rooms.clock.trip}).catchError((_) {}).whenComplete(() => _tells = false));
  }

  /// Out of the room: it plays on as it is meant.
  void over() { anew(); _said = ''; final e = engine(); if (e.speed != 1 && _fixing) e.speed = 1; _fixing = false; }
}
