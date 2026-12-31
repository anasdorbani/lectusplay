import 'dart:io';

import 'package:flutter/services.dart';

import '../sound.dart';
import 'keys_linux.dart';

/// The media keys, the buttons of a headset, and what the system shows about the song.
class Keys {
  Keys();
  factory Keys.make() => Platform.isLinux ? LinuxKeys() : Platform.isIOS || Platform.isMacOS ? AppleKeys() : Keys();

  /// Null: the other way round.
  void Function(bool? on)? onRun;
  void Function()? onNext, onPrevious;
  void Function(Duration to)? onSeek;

  void shows(Cue c, Duration length) {}
  void runs(bool on, Duration at, double pace) {}
  void gone() {}
}

/// iPhone, iPad and Mac: ios/Runner/Playing.swift and macos/Runner/Playing.swift.
class AppleKeys extends Keys {
  AppleKeys() {
    _line.setMethodCallHandler((c) async {
      switch (c.method) {
        case 'run': onRun?.call(c.arguments as bool?);
        case 'next': onNext?.call();
        case 'previous': onPrevious?.call();
        case 'seek': onSeek?.call(Duration(milliseconds: ((c.arguments as num) * 1000).round()));
      }
    });
  }
  static const _line = MethodChannel('lectusplay/playing');
  void _tell(String what, [Object? v]) => _line.invokeMethod<void>(what, v).ignore();
  @override
  void shows(Cue c, Duration length) => _tell('shows', {'title': c.song.name, 'artist': c.song.artist, 'album': c.song.album, 'picture': c.picture, 'length': length.inMilliseconds / 1000});
  @override
  void runs(bool on, Duration at, double pace) => _tell('runs', {'on': on, 'at': at.inMilliseconds / 1000, 'pace': pace});
  @override
  void gone() => _tell('gone');
}
