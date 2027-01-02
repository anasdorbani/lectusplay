import 'dart:convert';
import 'dart:io';

import 'package:crypto/crypto.dart';
import 'package:flutter/services.dart';

import 'data.dart';
import 'outside.dart';

/// New versions of a copy that did not come from a store: found among the releases, fetched, checked, handed to the system.
class Releases {
  Releases({required this.mine, this.at = 'https://api.github.com/repos/anasdorbani/lectusplay/releases?per_page=20', String? system, String? image, bool? receipt}) : receipt = receipt ?? Outside.receipt, system = system ?? Platform.operatingSystem, image = image ?? Platform.environment['APPIMAGE'] ?? '';
  final String mine, at, system;
  /// Linux: the AppImage this copy runs from. Empty for one from a package.
  final String image;
  /// Mac: came from the App Store.
  final bool receipt;
  static const _phone = MethodChannel('lectusplay/install');
  String _url = '', _sum = '';

  static bool newer(String a, String b) {
    List<int> n(String s) => [for (final m in RegExp(r'\d+').allMatches(s)) int.parse(m[0]!)];
    final x = n(a), y = n(b);
    for (var i = 0; i < x.length || i < y.length; i++) {
      final p = i < x.length ? x[i] : 0, q = i < y.length ? y[i] : 0;
      if (p != q) return p > q;
    }
    return false;
  }

  /// The names never change (docs/home.md); the version is that of the release: v0.1.0.
  String? get _file => switch (system) { 'android' => 'LectusPlay-Android.apk', 'windows' => 'LectusPlay-Windows.exe', 'macos' => 'LectusPlay-Mac.dmg', 'linux' => 'LectusPlay-Linux.AppImage', _ => null };
  static final _tag = RegExp(r'^v(\d+(?:\.\d+)+)$');

  Fresh? read(String json) {
    Fresh? best;
    for (final r in (jsonDecode(json) as List).cast<Map<String, dynamic>>()) {
      final v = _tag.firstMatch(r['tag_name'] as String? ?? '')?[1];
      if (v == null || r['draft'] == true || r['prerelease'] == true || !newer(v, best?.version ?? mine)) continue;
      for (final a in (r['assets'] as List? ?? []).cast<Map<String, dynamic>>()) {
        final sum = a['digest'] as String? ?? '', url = a['browser_download_url'] as String? ?? '';
        if (a['name'] != _file || !sum.startsWith('sha256:') || !(url.startsWith('https://') || url.startsWith('http://127.0.0.1'))) continue;
        _url = url;
        _sum = sum.substring(7).toLowerCase();
        best = Fresh(v, news(r['body'] as String? ?? ''), bytes: a['size'] as int? ?? 0);
      }
    }
    return best;
  }

  static List<String> news(String body) => [
    for (final l in body.split('## Install').first.split(RegExp(r'\r?\n')))
      if (RegExp(r'^(?:\*\*(.+?)[.:]?\*\*.*|\s*[-*] (.+))$').firstMatch(l) case final m?) (m[1] ?? m[2]!).replaceAllMapped(RegExp(r'\[([^\]]*)\]\([^)]*\)'), (x) => x[1]!).replaceAll(RegExp(r'[*`]'), '').trim(),
  ].take(4).toList();

  /// Came from a store, or from a package of Linux: that keeps it up to date.
  Future<bool> fromStore() async => system == 'ios' || system == 'macos' && receipt || system == 'linux' && image.isEmpty || system == 'android' && await _phone.invokeMethod<bool>('store') == true;

  /// Came from the App Store or Google Play. Theirs are the rules about what may be kept (lib/loads.dart).
  Future<bool> shop() async => system != 'linux' && await fromStore();

  Future<Fresh?> look() async {
    if (await fromStore()) return null;
    final c = HttpClient()..connectionTimeout = const Duration(seconds: 12);
    try {
      final q = await c.getUrl(Uri.parse(at))..headers.set('User-Agent', 'LectusPlay')..headers.set('Accept', 'application/vnd.github+json');
      final r = await q.close();
      return r.statusCode == 200 ? read(await r.transform(utf8.decoder).join()) : null;
    } on Exception {
      return null; // no internet: ask at the next start
    } finally {
      c.close(force: true);
    }
  }

  Future<File> fetch(Fresh f, void Function(double) progress, Directory into) async {
    final to = File('${into.path}/${Uri.parse(_url).pathSegments.last}'), c = HttpClient();
    try {
      final r = await (await c.getUrl(Uri.parse(_url))).close();
      if (r.statusCode != 200) throw HttpException('answer ${r.statusCode}');
      final out = to.openWrite();
      var n = 0;
      try {
        await for (final b in r) { out.add(b); n += b.length; if (f.bytes > 0) progress(n / f.bytes); }
      } finally { await out.close(); }
      if ('${await sha256.bind(to.openRead()).first}' != _sum) { await to.delete(); throw const HttpException('not the same file'); }
      return to;
    } finally { c.close(force: true); }
  }

  /// Android asks once more where it has to; Windows and macOS open the installer. On Linux the new file takes the place of the old one and starts.
  Future<void> install(File f) async {
    if (system == 'android') return _phone.invokeMethod('install', f.path);
    if (system == 'linux') {
      final near = await f.copy('$image.new');
      if ((await Process.run('chmod', ['755', near.path])).exitCode != 0) throw const FileSystemException('cannot be made to run');
      await near.rename(image);
      if (Platform.environment['APPIMAGE'] == image) { await Process.start(image, const [], mode: ProcessStartMode.detached); exit(0); }
      return;
    }
    if (system == 'windows') { await Process.start(f.path, const [], mode: ProcessStartMode.detached); } else { await Process.run('open', [f.path]); }
  }
}
