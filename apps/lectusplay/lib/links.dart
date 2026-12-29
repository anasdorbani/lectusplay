import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

/// lectusplay:// links, which the pages of LectusPlay Home open the app with. Android and iOS hand them over as a route, macOS over a channel of its own (AppDelegate.swift).
abstract final class Links {
  static const _mac = MethodChannel('lectusplay/links');
  static void Function(Uri)? _to;
  static Uri? _waiting;
  static bool _began = false;
  static Uri? _last;
  static DateTime _when = DateTime(0);

  /// Before runApp, so that links come here and not to the navigator, which has no such page.
  static void begin() {
    if (_began) return;
    _began = true;
    WidgetsBinding.instance.addObserver(_Ear());
    take(WidgetsBinding.instance.platformDispatcher.defaultRouteName);
    if (!kIsWeb && Platform.isMacOS) {
      _mac.setMethodCallHandler((c) async => take(c.arguments));
      unawaited(_mac.invokeMethod<String>('first').then(take, onError: (_) => false));
    }
  }

  static bool take(Object? link) {
    final u = link is Uri ? link : link is String ? Uri.tryParse(link) : null;
    if (u?.scheme != 'lectusplay') return false;
    // A start can bring the same one in two ways.
    if (u == _last && DateTime.now().difference(_when) < const Duration(seconds: 5)) return true;
    _last = u; _when = DateTime.now();
    _to == null ? _waiting = u : _to!(u!);
    return true;
  }

  /// The one who opens them; gets the one that waits, too.
  static void listen(void Function(Uri)? to) {
    _to = to;
    final w = _waiting;
    if (to != null && w != null) { _waiting = null; to(w); }
  }
}

class _Ear with WidgetsBindingObserver {
  @override
  Future<bool> didPushRouteInformation(RouteInformation route) async { Links.take(route.uri); return true; } // no page of the app has a name, so nothing else is for the navigator
}
