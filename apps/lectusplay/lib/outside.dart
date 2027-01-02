import 'dart:io';

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'data.dart';
import 'parts.dart';

/// Opens a page in the browser of the device.
abstract final class Outside {
  static const _phone = MethodChannel('lectusplay/install');

  /// A copy from the Mac App Store carries a receipt. The store brings its new versions.
  static final bool receipt = !kIsWeb && Platform.isMacOS && File('${File(Platform.resolvedExecutable).parent.parent.path}/_MASReceipt/receipt').existsSync();

  /// A test puts its own here.
  static Future<bool> Function(String url) open = _open;
  static Future<bool> _open(String url) async {
    final u = Uri.tryParse(url);
    if (u == null || u.scheme != 'https' && u.scheme != 'http') return false;
    try {
      if (Platform.isAndroid || Platform.isIOS) return await _phone.invokeMethod<bool>('web', '$u') ?? false;
      if (Platform.isWindows) { await Process.start('rundll32', ['url.dll,FileProtocolHandler', '$u'], mode: ProcessStartMode.detached); } else { await Process.start(Platform.isMacOS ? 'open' : 'xdg-open', ['$u'], mode: ProcessStartMode.detached); }
      return true;
    } catch (_) { return false; }
  }

  /// The trailer of a title: what is known of it, or a search for it at YouTube.
  static Future<void> trailer(BuildContext context, {Item? item, String url = '', String name = '', int? year}) async {
    var u = url;
    if (u.isEmpty && item != null) { try { u = (await LibraryOf.read(context).reviews(item)).trailer; } catch (_) {} }
    if (u.isEmpty) u = '${Uri.https('www.youtube.com', '/results', {'search_query': [item?.name ?? name, ?item?.year ?? year, 'trailer'].join(' ')})}';
    if (!await open(u) && context.mounted) say(context, 'No browser could be opened.');
  }
}
