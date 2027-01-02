import 'dart:async';

import 'package:dbus/dbus.dart';

import '../keys.dart';

/// Linux: MPRIS, which the desktops know. They show what plays and send the media keys and the buttons of a headset here.
class LinuxKeys extends SystemKeys {
  DBusClient? _bus;
  late final _Player _player = _Player(this);
  Now? _now;
  Duration _at = Duration.zero;
  bool _on = false;
  double _pace = 1;
  final _since = Stopwatch();

  Duration get _place => _at + (_on ? _since.elapsed * _pace : Duration.zero);

  Future<void> _join() async {
    if (_bus != null) return;
    final b = _bus = DBusClient.session();
    try {
      await b.registerObject(_player);
      await b.requestName('org.mpris.MediaPlayer2.lectusplay');
    } catch (_) { /* no desktop: it plays without keys */ }
  }

  Map<String, DBusValue> get _about => {
    'Metadata': DBusDict.stringVariant({
      'mpris:trackid': DBusObjectPath('/app/lectusplay/now'), if (_now case final n? when !n.live) 'mpris:length': DBusInt64(n.length.inMicroseconds),
      if (_now case final n?) ...{'xesam:title': DBusString(n.title), 'xesam:album': DBusString(n.album), 'xesam:artist': DBusArray.string([if (n.by.isNotEmpty) n.by]), if (n.picture.isNotEmpty) 'mpris:artUrl': DBusString(n.picture)},
    }),
  };
  DBusString get _status => DBusString(_now == null ? 'Stopped' : _on ? 'Playing' : 'Paused');
  void _tell(Map<String, DBusValue> m) => unawaited(_join().then((_) => _player.client == null ? null : _player.emitPropertiesChanged(_Player.it, changedProperties: m)).catchError((_) {}));

  @override
  void shows(Now n) { _now = n; _at = Duration.zero; _since..reset()..start(); _tell(_about); }
  @override
  void runs(bool on, Duration at, double pace) {
    final far = (at - _place).abs() > const Duration(seconds: 1), pace0 = _pace;
    _at = at; _on = on; _pace = pace; _since..reset()..start();
    _tell({'PlaybackStatus': _status, if (pace != pace0) 'Rate': DBusDouble(pace)});
    if (far) unawaited(_join().then((_) => _player.client == null ? null : _player.emitSignal(_Player.it, 'Seeked', [DBusInt64(at.inMicroseconds)])).catchError((_) {}));
  }
  @override
  void gone() {
    _now = null; _on = false;
    final b = _bus;
    _bus = null;
    if (b != null) unawaited(b.close().catchError((_) {}));
  }
}

class _Player extends DBusObject {
  _Player(this.k) : super(DBusObjectPath('/org/mpris/MediaPlayer2'));
  final LinuxKeys k;
  static const it = 'org.mpris.MediaPlayer2.Player', app = 'org.mpris.MediaPlayer2';

  Map<String, DBusValue> _all(String of) => switch (of) {
    app => {'Identity': const DBusString('LectusPlay'), 'DesktopEntry': const DBusString('app.lectusplay.player'), 'CanQuit': const DBusBoolean(false), 'CanRaise': const DBusBoolean(false), 'HasTrackList': const DBusBoolean(false),
      'SupportedUriSchemes': DBusArray.string([]), 'SupportedMimeTypes': DBusArray.string([])},
    it => {'PlaybackStatus': k._status, 'Rate': DBusDouble(k._pace), ...k._about, 'Volume': const DBusDouble(1), 'Position': DBusInt64(k._place.inMicroseconds), 'MinimumRate': const DBusDouble(1), 'MaximumRate': const DBusDouble(1),
      for (final c in ['CanGoNext', 'CanGoPrevious', 'CanPlay', 'CanPause', 'CanSeek', 'CanControl']) c: const DBusBoolean(true)},
    _ => const {},
  };

  @override
  Future<DBusMethodResponse> getProperty(String interface, String name) async => switch (_all(interface)[name]) { final v? => DBusGetPropertyResponse(v), _ => DBusMethodErrorResponse.unknownProperty() };
  @override
  Future<DBusMethodResponse> getAllProperties(String interface) async => DBusGetAllPropertiesResponse(_all(interface));

  @override
  Future<DBusMethodResponse> handleMethodCall(DBusMethodCall c) async {
    if (c.interface != it && c.interface != app) return DBusMethodErrorResponse.unknownInterface();
    switch (c.name) {
      case 'Play': k.pressed?.call('run', true);
      case 'Pause' || 'Stop': k.pressed?.call('run', false);
      case 'PlayPause': k.pressed?.call('run');
      case 'Next': k.pressed?.call('next');
      case 'Previous': k.pressed?.call('previous');
      case 'Seek' when c.values.firstOrNull is DBusInt64: k.pressed?.call('seek', k._place + Duration(microseconds: c.values.first.asInt64()));
      case 'SetPosition' when c.values.length == 2 && c.values[1] is DBusInt64: k.pressed?.call('seek', Duration(microseconds: c.values[1].asInt64()));
      case 'Raise' || 'Quit': break;
      default: return DBusMethodErrorResponse.unknownMethod();
    }
    return DBusMethodSuccessResponse();
  }
}
