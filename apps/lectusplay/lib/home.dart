import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart';

import 'home_sync.dart';
import 'rust/api/home.dart';

/// Somebody who can sign in: the number of the person, and the name of their login.
class LoginName {
  const LoginName(this.who, this.name);
  final String who, name;
}

/// Names and passwords of LectusPlay Home (docs/home.md, "Signing in with a name and a password"). Every [Homes] has them: `homeOf(library).login(...)`.
/// What goes wrong is a [NoHome] with words for people. Its codes here: "login" the name or password is wrong, "many" too many tries (the words say how long to wait),
/// "name" somebody else has this name, "short" under six characters, "own" only the admin may change this one, "away" Home does not answer.
abstract interface class Logins {
  /// Joins and opens as this person, without their PIN. Gives the number of the person; people and services are here when it is done, long lists come after.
  Future<String> login(String address, String name, String password);

  /// The login of the admin on a new Home, after [Homes.join] without a code.
  Future<void> firstLogin(String who, String name, String password);
  Future<List<LoginName>> logins();

  /// Makes or changes one. The app asks for the admin's PIN before it changes that of somebody else.
  Future<void> setLogin(String who, String name, String password);
  Future<void> removeLogin(String who);
}

/// "Use this computer as the home": LectusPlay Home inside this app, for as long as it is open. It starts again with the app until it is stopped.
class HomeHere extends ChangeNotifier {
  static HomeHere one = HomeHere();

  /// Its own folder in the data of the app; none before [begin].
  String? _dir;
  int _port = Homes.usualPort;
  bool _on = false, _busy = false;
  String _why = '';
  File get _mark => File('$_dir/on');

  /// Once, when the app starts: it runs again if it did before. [port] is for tests.
  Future<void> begin(String support, {int port = Homes.usualPort}) async {
    if (!Platform.isLinux && !Platform.isWindows && !Platform.isMacOS) return;
    _dir = '$support/home'; _port = port;
    if (!_mark.existsSync()) return;
    try { await start(); } on NoHome catch (e) { _why = e.words; notifyListeners(); }
  }

  /// Only computers can: Linux, Windows and macOS.
  bool get there => _dir != null;
  bool get on => _on;
  bool get busy => _busy;

  /// Where other devices find it, such as "192.168.1.31:18333"; empty while it is off.
  String get address => _on ? homeHereState().address : '';

  /// Why it does not run, for people; empty when all is well.
  String get why => _why;

  /// Starts it. This device then joins it like any other: `homes.join(HomeHere.one.own)`. Throws a [NoHome] with the code "port" when another program (perhaps another LectusPlay Home) has the port already.
  Future<void> start() => _turn(() async {
    await homeHereStart(data: _dir!, port: _port, name: 'LectusPlay Home');
    _on = true;
    // Without the mark it only does not start again with the app.
    try { await _mark.writeAsString(''); } on FileSystemException { /* as it is */ }
  });
  Future<void> stop() => _turn(() async {
    try { await _mark.delete(); } on FileSystemException { /* there was none */ }
    await homeHereStop();
    _on = false;
  });

  Future<void> _turn(Future<void> Function() f) async {
    if (_busy || _dir == null) return;
    _busy = true; _why = ''; notifyListeners();
    try { await f(); } finally { _busy = false; notifyListeners(); }
  }

  /// Lets this device in at the home it is itself, also when others have joined it before.
  String keyFor(String address) => _on && address == own ? homeHereKey() : '';

  /// The address for this device itself.
  String get own => '127.0.0.1:$_port';
}
