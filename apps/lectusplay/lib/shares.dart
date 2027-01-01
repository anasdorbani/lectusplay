import 'data.dart';
import 'home_sync.dart' show Homes;

/// A TV service whose channels the household watches together: Home fetches a channel once and gives it to everybody who watches it, so the service sees one screen (docs/home.md, "One screen for everybody"). The admin turns it on for a service.
abstract interface class Shares {
  bool shares(String sid);
  void share(String sid, bool on);

  /// Home can only do it with those, and only an admin may choose.
  static bool can(Homes home, Service s) => home.joined && home.admin && (s.kind == 'xtream' || s.kind == 'm3u');

  /// Where a channel plays by Home; null when it is not shared or Home does not answer: then the service is asked as ever. [channel] is its number at the service.
  static Future<String?> at(Library lib, Homes home, String sid, String channel) async {
    if (!home.joined || home.away || lib is! Shares || !(lib as Shares).shares(sid)) return null;
    try {
      final a = await home.request('POST', '/v1/shared?userId=${Uri.encodeQueryComponent(lib.me.id)}', {'sid': sid, 'channel': channel}).timeout(const Duration(seconds: 5));
      final at = a is Map ? a['at'] : null;
      return at is String ? '${await home.base().timeout(const Duration(seconds: 5))}$at' : null;
    } catch (_) { return null; }
  }
}
