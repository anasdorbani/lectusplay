import 'dart:async';

import 'package:flutter/services.dart';

import '../sound.dart';

/// Android: Media3 in a service of its own (Listening.kt), which plays with the screen off and stands on the lock screen.
class Media3Sounder extends Sounder {
  Media3Sounder() { _line.setMethodCallHandler(_told); }
  static const _line = MethodChannel('lectusplay/sound');
  static void start() => Sounder.make = Media3Sounder.new;

  int _last = 0;

  /// The number of the one that plays, as this gave it to the service, and those behind it.
  String _now = '';
  List<(String, Cue)> _next = const [];

  Map<String, Object?> _item(String id, Cue c) => {'id': id, 'url': c.url, 'picture': c.picture, 'volume': c.volume, 'title': c.song.name, 'artist': c.song.artist, 'album': c.song.album};

  /// Those that are there already keep their number, so the service leaves them as they are.
  List<(String, Cue)> _numbered(List<Cue> l) {
    final old = _next;
    var same = 0;
    while (same < l.length && same < old.length && old[same].$2.url == l[same].url && old[same].$2.volume == l[same].volume) { same++; }
    return [...old.take(same), for (final c in l.skip(same)) ('${++_last}', c)];
  }

  Future<void> _told(MethodCall c) async {
    switch (c.method) {
      case 'at':
        final m = c.arguments as Map;
        if (m['id'] == _now) onAt?.call(Duration(milliseconds: m['at'] as int), Duration(milliseconds: m['length'] as int));
      case 'runs': onRuns?.call(c.arguments as bool);
      case 'went':
        final i = _next.indexWhere((n) => n.$1 == c.arguments);
        if (i < 0) return;
        _now = _next[i].$1; _next = _next.sublist(i + 1);
        for (var k = 0; k <= i; k++) { onWent?.call(); }
      case 'ended': onEnded?.call();
      case 'failed':
        final m = c.arguments as Map, code = m['code'] as int;
        // The numbers of Media3's PlaybackException: no network, no time left, the sound of the device.
        if (m['id'] == _now || m['id'] == null) onFailed?.call(code == 2001 || code == 2002 ? Fault.home : code ~/ 1000 == 5 ? Fault.silent : Fault.song);
      case 'next': onNext?.call();
      case 'previous': onPrevious?.call();
    }
  }

  void _tell(String what, Object? v) => unawaited(_line.invokeMethod<void>(what, v).catchError((_) {}));

  @override
  Future<void> open(List<Cue> cues, Duration from, {required bool on}) {
    _next = const [];
    final l = _numbered(cues);
    _now = l.first.$1; _next = l.sublist(1);
    return _line.invokeMethod<void>('open', {'items': [for (final (id, c) in l) _item(id, c)], 'from': from.inMilliseconds, 'on': on});
  }

  @override
  Future<void> follow(List<Cue> next) {
    _next = _numbered(next);
    return _line.invokeMethod<void>('follow', {'now': _now, 'items': [for (final (id, c) in _next) _item(id, c)]});
  }

  @override
  void run(bool on) => _tell('run', on);
  @override
  void seek(Duration to) => _tell('seek', to.inMilliseconds);
  @override
  void speed(double v) => _tell('speed', v);
  @override
  Future<void> stop() async { _now = ''; _next = const []; await _line.invokeMethod<void>('stop'); }
}
