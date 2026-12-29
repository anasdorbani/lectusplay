import 'dart:convert';

import 'package:crypto/crypto.dart';

import '../rust/api/library.dart' show TypedLogin;

// What the core works out at once and nobody can wait for (apps/core/src/address.rs, folder.rs, home.rs), for a browser. test/web_typed_test.dart holds both to the same examples.

/// The name of a service on every device.
String sidOf(String of) => [for (final b in sha256.convert(utf8.encode(of)).bytes.take(8)) b.toRadixString(16).padLeft(2, '0')].join();

/// The number of a link in its list: as Java makes one of a text.
String linkId(String url) => url.codeUnits.fold(0, (h, c) => (h * 31 + c) & 0xffffffff).toRadixString(16);

const _video = {'mkv', 'mp4', 'm4v', 'mov', 'webm', 'avi', 'ts', 'm2ts', 'mts', 'mpg', 'mpeg', 'wmv', 'flv', 'ogv', 'divx', 'vob', '3gp', 'asf'};

/// Whether an address looks like a channel and not like a film with an end.
bool isChannelAt(String url) {
  final u = url.toLowerCase(), name = u.split(RegExp('[?#]')).first.split('/').last, dot = name.lastIndexOf('.'), end = dot < 0 ? '' : name.substring(dot + 1);
  return !u.startsWith('http') || end == 'ts' || end != 'mpd' && !_video.contains(end);
}

/// Everything in it in the same order, to compare.
Object? sorted(Object? v) => switch (v) { final Map m => {for (final k in [...m.keys.cast<String>()]..sort()) k: sorted(m[k])}, final List l => [for (final x in l) sorted(x)], _ => v };

final _scheme = RegExp('^https?://', caseSensitive: false);

/// Takes what people paste apart: with or without http, several addresses, with a player page on the end, or a whole playlist link with the login in it.
TypedLogin typedLogin(String addresses, String user, String password) {
  var u = user.trim(), p = password.trim();
  final out = <String>[], had = <String>{};
  var first = true;

  String bare(String a) {
    final x = _scheme.hasMatch(a.trim()) ? a.trim() : 'http://${a.trim()}', at = x.indexOf('?'), q = at < 0 ? '' : x.substring(at + 1).split('#').first;
    var b = at < 0 ? x : x.substring(0, at);
    String? get(String k) { for (final e in q.split('&')) { final i = e.indexOf('='); if (i >= 0 && e.substring(0, i) == k) return _decode(e.substring(i + 1)); } return null; }
    if ((get('username'), get('password')) case (final n?, final w?) when first || u.isEmpty) { u = n; p = w; }
    final t = b.endsWith('/') ? b.substring(0, b.length - 1) : b, cut = t.lastIndexOf('/');
    if (cut >= 0 && const {'get', 'player_api', 'panel_api', 'xmltv', 'c', 'index'}.contains(t.substring(cut + 1).toLowerCase().replaceFirst(RegExp(r'\.(php|html)$'), ''))) b = t.substring(0, cut);
    return b.replaceFirst(RegExp(r'/+$'), '');
  }

  for (final x in _pieces(addresses)) {
    for (final y in x.contains('?') ? [x] : x.split(RegExp('[,;|]'))) {
      if (y.isEmpty || had.length >= 30) continue;
      final a = bare(y), host = Uri.tryParse(a)?.host.toLowerCase() ?? '';
      if (!first && !(host == 'localhost' || host.contains(':') || RegExp(r'[^.]\.[^.]').hasMatch(host))) continue; // words between the addresses
      first = false;
      if (had.add(_same(a))) out.add(a);
    }
  }
  return TypedLogin(addresses: out, user: u, password: p);
}

/// The same address always in the same letters.
String _same(String a) {
  final u = Uri.tryParse(a);
  return (u == null || u.host.isEmpty ? a : '${u.scheme.toLowerCase()}://${u.host.toLowerCase()}${u.hasPort && u.port != (u.isScheme('https') ? 443 : 80) ? ':${u.port}' : ''}${u.path}').replaceFirst(RegExp(r'/+$'), '');
}

/// Between spaces, and in front of every "http://" that is not a part of a link.
Iterable<String> _pieces(String s) sync* {
  String cut(String x) => x.replaceFirst(RegExp(r'[,;|]+$'), '');
  for (final w in s.split(RegExp(r'\s+'))) {
    if (w.isEmpty) continue;
    var from = 0;
    for (final m in RegExp('https?://', caseSensitive: false).allMatches(w)) {
      if (m.start > from && !w.substring(0, m.start).endsWith('=')) { yield cut(w.substring(from, m.start)); from = m.start; }
    }
    yield cut(w.substring(from));
  }
}

/// A value out of a query; what is written wrong stays as it is.
String _decode(String s) {
  final b = utf8.encode(s), o = <int>[];
  int? hex(int i) => i < b.length ? int.tryParse(String.fromCharCode(b[i]), radix: 16) : null;
  for (var i = 0; i < b.length; i++) {
    if (b[i] == 0x25) { if ((hex(i + 1), hex(i + 2)) case (final h?, final l?)) { o.add(h * 16 + l); i += 2; continue; } }
    o.add(b[i] == 0x2b ? 0x20 : b[i]);
  }
  return utf8.decode(o, allowMalformed: true);
}
