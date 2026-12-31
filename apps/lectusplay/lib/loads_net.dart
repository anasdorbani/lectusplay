import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:path_provider/path_provider.dart';

/// What the system knows and lib/real_loads.dart needs: which network there is, staying at work behind another app, and where films can go.
/// Phones, tablets and the Mac say each change themselves (Loading.kt, Loads.swift, Network.swift); Linux and Windows are asked now and then.
class Net {
  static const _system = MethodChannel('lectusplay/loads');
  static bool get _says => Platform.isAndroid || Platform.isIOS || Platform.isMacOS;

  /// 0 no connection, 1 Wi-Fi or a cable, 2 one that costs.
  int kind = 1;
  void Function(int kind) _tell = (_) {};
  Timer? _tick;
  String _had = '';
  bool _over = false;

  /// [own] is the folder for films: it stays out of the backup of an iPhone or a Mac.
  Future<void> begin(String own, void Function(int kind) tell) async {
    _tell = tell;
    if (_says) {
      _system.setMethodCallHandler((c) async { if (c.method == 'net') _now(c.arguments as int); if (c.method == 'brought') news(); });
      try { kind = await _system.invokeMethod<int>('begin', own) ?? 1; } catch (_) { /* then as if it were there */ }
      return;
    }
    kind = await _look();
    _tick = Timer.periodic(const Duration(seconds: 15), (_) async => _now(await _look()));
  }

  void _now(int k) { if (_over || k == kind) return; kind = k; _tell(k); }
  void end() { _over = true; _tick?.cancel(); }

  int _asked = 0;
  Future<int> _look() async {
    final l = [for (final i in await NetworkInterface.list().catchError((_) => const <NetworkInterface>[])) for (final a in i.addresses) if (!a.isLoopback && !a.isLinkLocal) '${i.name} ${a.address}']..sort();
    if (l.isEmpty) { _had = ''; return 0; }
    // Whether it costs is asked when the network is another one, and every five minutes.
    if ('$l' == _had && kind > 0 && ++_asked % 20 != 0) return kind;
    _had = '$l';
    return await _costs() ? 2 : 1;
  }

  static Future<bool> _costs() async {
    try {
      // NetworkManager says 1 for "yes" and 3 for "I think so".
      if (Platform.isLinux) return RegExp(r'^u [13]\s*$').hasMatch(await _run('busctl', const ['get-property', 'org.freedesktop.NetworkManager', '/org/freedesktop/NetworkManager', 'org.freedesktop.NetworkManager', 'Metered']));
      // 2 is a fixed amount, 3 pays for each byte.
      const ask = r'[void][Windows.Networking.Connectivity.NetworkInformation,Windows,ContentType=WindowsRuntime];[int][Windows.Networking.Connectivity.NetworkInformation]::GetInternetConnectionProfile().GetConnectionCost().NetworkCostType';
      return RegExp(r'^[23]\s*$').hasMatch(await _run('powershell', const ['-NoProfile', '-NonInteractive', '-Command', ask]));
    } catch (_) { return false; }
  }
  static Future<String> _run(String what, List<String> args) async => '${(await Process.run(what, args).timeout(const Duration(seconds: 10))).stdout}';

  /// The system goes on alone while the app sleeps, with files that lie ready somewhere (ios/Runner/Loads.swift).
  bool get alone => Platform.isIOS;
  /// It has something new to say.
  void Function() news = () {};
  Future<void> hand(List<Map<String, Object>> files, {required bool wifiOnly}) => _system.invokeMethod<void>('hand', {'files': files, 'wifiOnly': wifiOnly});
  /// "files" that came, and those still "running" with how much of each is here.
  Future<Map<Object?, Object?>> brought() async => await _system.invokeMethod<Map<Object?, Object?>>('brought') ?? const {};
  Future<void> drop(String id) async { if (alone) await _system.invokeMethod<void>('drop', id); }

  String _shown = '';
  bool get works => _shown.isNotEmpty;

  /// Something is on its way, by its name: Android shows it as long as it goes on in the background, an iPhone asks for a little more time. Null when nothing is.
  Future<void> working(String? name, double part, [String note = '']) async {
    if (!Platform.isAndroid && !Platform.isIOS) return;
    final n = name == null ? '' : '$name ${(part * 100).floor()} $note';
    if (n == _shown) return;
    _shown = n;
    try { await (name == null ? _system.invokeMethod<void>('off') : _system.invokeMethod<void>('on', {'title': name, 'part': (part * 100).floor(), 'note': note})); } catch (_) { /* it goes on as long as the app may */ }
  }

  /// This device, and a card in it. Only Android lets an app have a folder of its own on a card.
  Future<List<(String, String)>> places() async {
    if (!Platform.isAndroid) return const [];
    try {
      final own = await getApplicationSupportDirectory(), l = await getExternalStorageDirectories() ?? const <Directory>[];
      return l.length < 2 ? const [] : [('This device', '${own.path}/downloads'), for (final (i, d) in l.skip(1).indexed) (l.length > 2 ? 'Card ${i + 1}' : 'Card', d.path)];
    } catch (_) { return const []; }
  }
}

/// One that never changes, for tests.
@visibleForTesting
class StillNet extends Net {
  StillNet([int k = 1]) { kind = k; }
  void Function(int)? _hears;
  @override
  Future<void> begin(String own, void Function(int kind) tell) async => _hears = tell;
  void turn(int k) { kind = k; _hears?.call(k); }
}
