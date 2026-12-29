import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import 'home_sync.dart';
import 'rust/api/home.dart';

/// Somebody who can sign in: the number of the person, and the name of their login.
class LoginName {
  const LoginName(this.who, this.name);
  final String who, name;
}

/// Names and passwords of LectusPlay Home (docs/home.md, "Signing in with a name and a password"). Every [Homes] has them: `homeOf(library).login(...)`.
/// Without a home they are kept on this device, never as the password itself, and go to the first new home it joins.
/// What goes wrong is a [NoHome] with words for people. Its codes here: "login" the name or password is wrong, "many" too many tries (the words say how long to wait),
/// "name" somebody else has this name, "short" under six characters, "own" only the admin may change this one, "away" Home does not answer.
abstract interface class Logins {
  /// Joins and opens as this person, without their PIN. Gives the number of the person; people and services are here when it is done, long lists come after.
  Future<String> login(String address, String name, String password);

  /// The account of the admin that is kept on this device; null when there is none, and once a home has it.
  String? get account;

  /// Makes the first account of a new Home, for the admin of this device, and joins. "own" when it is not new any more.
  Future<void> setUp(String address, String name, String password);
  Future<List<LoginName>> logins();

  /// Makes or changes one. The app asks for the admin's PIN before it changes that of somebody else.
  Future<void> setLogin(String who, String name, String password);
  Future<void> removeLogin(String who);
}

/// "Use this computer as the home", or this phone or tablet: LectusPlay Home inside this app. It starts again with the app until it is stopped.
/// On a computer and on an iPhone it runs while the app is open; on Android it goes on in the background (HomeHere.kt).
class HomeHere extends ChangeNotifier {
  static HomeHere one = HomeHere();

  /// Its own folder in the data of the app; none before [begin].
  String? _dir;
  int _port = Homes.usualPort;
  bool _on = false, _busy = false;
  static const _android = MethodChannel('lectusplay/home');
  String _why = '';
  File get _mark => File('$_dir/on');

  /// Once, when the app starts: it runs again if it did before. [port] is for tests.
  Future<void> begin(String support, {int port = Homes.usualPort}) async {
    _dir = '$support/home'; _port = port;
    if (!_mark.existsSync()) return;
    try { await _turn(_open); } on NoHome catch (e) { _why = e.words; notifyListeners(); }
  }

  /// Whether it can be used here: once the app has begun.
  bool get there => !kIsWeb && _dir != null;

  /// What this device is called in "Use this ... as the home".
  String get it => kIsWeb ? 'browser' : Platform.isIOS ? HomeSync.deviceName : Platform.isAndroid ? HomeSync.deviceKind : 'computer';
  bool get on => _on;
  bool get busy => _busy;

  /// The app is in front again. An iPhone takes the port away from an app that slept, so it is opened anew when nobody answers there.
  Future<void> awake() async {
    if (!_on || _busy) return;
    await _hold('on');
    if (await _answers()) return;
    try { await _turn(() async { _on = false; await homeHereStop(); await _open(); }); } on NoHome catch (e) { _why = e.words; notifyListeners(); }
  }

  Future<bool> _answers() async {
    final c = HttpClient()..connectionTimeout = const Duration(seconds: 2);
    try { return (await (await c.getUrl(Uri.http(own, '/v1/hello'))).close().timeout(const Duration(seconds: 3))).statusCode == 200; } catch (_) { return false; } finally { c.close(force: true); }
  }

  Future<void> _open({bool ask = false}) async {
    await homeHereStart(data: _dir!, port: _port, name: 'LectusPlay Home');
    _on = true;
    await _hold('on', ask: ask);
  }

  /// Android lets it go on while another app is in front.
  Future<void> _hold(String what, {bool ask = false}) async { if (Platform.isAndroid) { try { await _android.invokeMethod<bool>(what, ask); } catch (_) { /* then only while the app is open */ } } }

  /// Where other devices find it, such as "192.168.1.31:18333"; empty while it is off.
  String get address => _on ? homeHereState().address : '';

  /// Why it does not run, for people; empty when all is well.
  String get why => _why;

  /// Starts it. This device then joins it like any other: `homes.join(HomeHere.one.own)`. Throws a [NoHome] with the code "port" when another program (perhaps another LectusPlay Home) has the port already.
  Future<void> start() => _turn(() async {
    await _open(ask: true);
    // Without the mark it only does not start again with the app.
    try { await _mark.writeAsString(''); } on FileSystemException { /* as it is */ }
  });
  Future<void> stop() => _turn(() async {
    try { await _mark.delete(); } on FileSystemException { /* there was none */ }
    await homeHereStop();
    _on = false;
    await _hold('off');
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
