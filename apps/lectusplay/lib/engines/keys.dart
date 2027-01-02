import 'dart:io';

import 'package:flutter/services.dart';

import '../keys.dart';
import 'keys_linux.dart';

/// Plugs in the line to the system. Android has it in its own players (Listening.kt, Players.kt), and on Windows mpv talks to the system by itself.
void startKeys() { Keys.make = () => Platform.isLinux ? LinuxKeys() : Platform.isIOS || Platform.isMacOS ? AppleKeys() : SystemKeys(); Buttons.start(); }

/// iPhone, iPad and Mac: ios/Runner/Playing.swift and macos/Runner/Playing.swift.
class AppleKeys extends SystemKeys {
  AppleKeys() {
    _line.setMethodCallHandler((c) async => switch (c.method) {
      'seek' => pressed?.call('seek', Duration(milliseconds: ((c.arguments as num) * 1000).round())),
      final what => pressed?.call(what, c.arguments),
    });
  }
  static const _line = MethodChannel('lectusplay/playing');
  void _tell(String what, [Object? v]) => _line.invokeMethod<void>(what, v).ignore();
  @override
  void shows(Now n) => _tell('shows', {'title': n.title, 'artist': n.by, 'album': n.album, 'picture': n.picture, 'length': n.length.inMilliseconds / 1000, 'live': n.live, 'film': n.film});
  @override
  void runs(bool on, Duration at, double pace) => _tell('runs', {'on': on, 'at': at.inMilliseconds / 1000, 'pace': pace});
  @override
  void gone() => _tell('gone');
}
