import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import 'rust/api/copies.dart' as lock;

/// Where backups go by themselves. What goes wrong is thrown as one sentence.
abstract class Shelf {
  const Shelf();

  /// The newest first.
  Future<List<String>> all();
  Future<void> put(String name, Uint8List bytes);
  Future<Uint8List> get(String name);
  Future<void> drop(String name);
}

/// A folder. On a computer that can be one that Google Drive, iCloud, OneDrive or Dropbox keeps in step.
class FolderShelf extends Shelf {
  const FolderShelf(this.path);
  final String path;
  static const _gone = 'The folder for the backup is not there.';
  @override
  Future<List<String>> all() async {
    try { return [await for (final f in Directory(path).list()) if (f is File && named.hasMatch(f.uri.pathSegments.last)) f.uri.pathSegments.last]..sort((a, b) => b.compareTo(a)); } on FileSystemException { throw _gone; }
  }
  @override
  Future<void> put(String name, Uint8List bytes) async {
    // Whole or not at all: a name of its own until every byte is there.
    try { final f = await File('$path/$name.part').writeAsBytes(bytes, flush: true); await f.rename('$path/$name'); } on FileSystemException { throw await Directory(path).exists() ? 'The backup could not be written to the folder.' : _gone; }
  }
  @override
  Future<Uint8List> get(String name) async { try { return await File('$path/$name').readAsBytes(); } on FileSystemException { throw 'The backup could not be read.'; } }
  @override
  Future<void> drop(String name) async { try { await File('$path/$name').delete(); } on FileSystemException { /* next time */ } }
  static final named = RegExp(r'^LectusPlay \d{4}-\d{2}-\d{2} \d{2}\.\d{2}\.(json|locked)$');
}

/// One file that Android opened for us, for good: on the phone, in Google Drive, or wherever an app offers room. It is written over each time.
class FileShelf extends Shelf {
  const FileShelf(this.uri, this.name);
  final String uri, name;
  static const line = MethodChannel('lectusplay/keep');
  static Future<({String uri, String name})?> choose() async { final m = await line.invokeMapMethod<String, String>('choose', 'LectusPlay backup'); return m == null ? null : (uri: m['uri']!, name: m['name']!); }
  @override
  Future<List<String>> all() async => [name];
  @override
  Future<void> put(String name, Uint8List bytes) async { try { await line.invokeMethod<void>('write', {'uri': uri, 'bytes': bytes}); } on PlatformException { throw 'The file for the backup is not there any more. Choose it again.'; } }
  @override
  Future<Uint8List> get(String name) async { try { return (await line.invokeMethod<Uint8List>('read', {'uri': uri}))!; } on PlatformException { throw 'The backup could not be read.'; } }
  @override
  Future<void> drop(String name) async {}
}

/// A folder on a WebDAV server, such as Nextcloud, or a disk at home.
class DavShelf extends Shelf {
  DavShelf(String address, this.user, this.password) : base = Uri.parse(address.endsWith('/') ? address : '$address/');
  final Uri base;
  final String user, password;

  Future<(int, Uint8List)> _ask(String method, Uri at, {Uint8List? body, Map<String, String> heads = const {}}) async {
    final c = HttpClient()..connectionTimeout = const Duration(seconds: 15)..userAgent = 'LectusPlay';
    try {
      // Digest when the server wants that; else the plain way.
      c.authenticate = (url, scheme, realm) async {
        if (scheme.toLowerCase() != 'digest' || _tried) return false;
        _tried = true;
        c.addCredentials(url, realm ?? '', HttpClientDigestCredentials(user, password));
        return true;
      };
      _tried = false;
      final r = await c.openUrl(method, at);
      r.followRedirects = false;
      heads.forEach(r.headers.set);
      if (user.isNotEmpty) r.headers.set('Authorization', 'Basic ${base64Encode(utf8.encode('$user:$password'))}');
      if (body != null) { r.contentLength = body.length; r.add(body); }
      final a = await r.close().timeout(const Duration(seconds: 60));
      final all = BytesBuilder(copy: false);
      await for (final p in a.timeout(const Duration(seconds: 60))) { all.add(p); if (all.length > 64 << 20) throw 'This is not a backup of LectusPlay.'; }
      return (a.statusCode, all.takeBytes());
    } on String { rethrow; } catch (_) { throw 'The server for the backup does not answer.'; } finally { c.close(force: true); }
  }
  bool _tried = false;

  static Never _no(int code) => throw switch (code) { 401 || 403 => 'The server for the backup did not accept the name and password.', 404 || 409 => 'This folder is not on the server.', 507 => 'The server for the backup is full.', _ => 'The server for the backup said no ($code).' };
  Uri _at(String name) => base.resolve(Uri.encodeComponent(name));
  @override
  Future<List<String>> all() async {
    final (code, b) = await _ask('PROPFIND', base, heads: const {'Depth': '1', 'Content-Type': 'application/xml'}, body: utf8.encode('<?xml version="1.0"?><propfind xmlns="DAV:"><prop><resourcetype/></prop></propfind>'));
    if (code != 207) _no(code);
    final names = {for (final m in RegExp(r'<(?:\w+:)?href[^>]*>([^<]+)</').allMatches(utf8.decode(b, allowMalformed: true))) _last(m[1]!)};
    return [for (final n in names) if (FolderShelf.named.hasMatch(n)) n]..sort((a, b) => b.compareTo(a));
  }
  static String _last(String href) { try { return Uri.decodeComponent(href.split('/').last); } catch (_) { return ''; } }
  @override
  Future<void> put(String name, Uint8List bytes) async { final (code, _) = await _ask('PUT', _at(name), body: bytes); if (code < 200 || code > 299) _no(code); }
  @override
  Future<Uint8List> get(String name) async { final (code, b) = await _ask('GET', _at(name)); return code == 200 ? b : _no(code); }
  @override
  Future<void> drop(String name) async { await _ask('DELETE', _at(name)); }
}

/// The backup by itself: every day or every week, while the app is open or the next time it is. How it is set belongs to this device and is in no backup.
class AutoBackup extends ChangeNotifier {
  AutoBackup(this._file, this._keep, this._make, this._open, {DateTime Function()? now}) : _now = now ?? DateTime.now;
  static AutoBackup? one;

  /// The person's file, writing it, and a backup as text.
  final Map<String, dynamic> Function() _file;
  final void Function() _keep;
  final String Function() _make;

  /// Lets the app into a folder again after a start: the mark that macOS and iOS gave, to the path.
  final Future<String?> Function(String mark) _open;
  final DateTime Function() _now;
  static const most = 5, head = 'LectusPlay locked copy';

  Map<String, dynamic> get _set => (_file()['auto'] as Map?)?.cast<String, dynamic>() ?? const {};
  bool get on => _set['where'] != null;
  bool get weekly => _set['often'] == 'week';
  bool get hasPassword => '${_set['lock'] ?? ''}'.isNotEmpty;
  String get place => '${_set['place'] ?? ''}';
  String get problem => '${_set['problem'] ?? ''}';
  DateTime? get last => switch (_set['last']) { final int t => DateTime.fromMillisecondsSinceEpoch(t), _ => null };
  bool busy = false;

  /// [where] is folder (path, mark), file (uri, name) or dav (url, user, pass). The first backup is made at once; when that fails, nothing is set.
  Future<void> begin(Map<String, String> where, {required String password}) async {
    final was = _file()['auto'];
    _file()['auto'] = <String, dynamic>{...where, 'lock': password, 'often': (was as Map?)?['often'] ?? 'day'};
    try { await run(); } catch (_) { was == null ? _file().remove('auto') : _file()['auto'] = was; _keep(); notifyListeners(); rethrow; }
  }
  void often({required bool week}) { _change({'often': week ? 'week' : 'day'}); look(); }
  void off() { _file().remove('auto'); _keep(); notifyListeners(); }
  void _change(Map<String, Object?> m) { _file()['auto'] = <String, dynamic>{..._set, ...m}; _keep(); notifyListeners(); }

  bool get due { final l = last; return on && (l == null || _now().difference(l).inHours >= (weekly ? 7 * 24 : 24) - 1 || l.isAfter(_now().add(const Duration(days: 1)))); }

  /// When it is time. What goes wrong is kept for the page, and it tries again the next hour.
  Future<void> look() async { if (!due || busy || _make2() == null) return; try { await run(); } catch (e) { if (on) _change({'problem': e is String ? e : 'The backup could not be made.'}); } }

  /// Nothing set up yet, such as after a new start: that does not take the place of a good one.
  String? _make2() { final f = _file(); return (f['services'] as List? ?? const []).isEmpty && (f['saved'] as Map? ?? const {}).isEmpty ? null : _make(); }

  Future<Shelf> _shelf() async {
    final s = _set;
    String v(String k) => '${s[k] ?? ''}';
    return switch (v('where')) {
      'folder' => FolderShelf(v('mark').isEmpty ? v('path') : await _open(v('mark')) ?? (throw 'The folder for the backup is not there.')),
      'file' => FileShelf(v('uri'), v('place')),
      'dav' => DavShelf(v('url'), v('user'), v('pass')),
      _ => throw 'No backup is set up.',
    };
  }

  Future<void> run() async {
    if (busy) return;
    busy = true; notifyListeners();
    try {
      final text = _make2() ?? (throw 'There is nothing to keep yet.'), password = '${_set['lock'] ?? ''}', t = _now();
      final bytes = password.isEmpty ? utf8.encode(text) : await lock.lockCopy(password: password, text: text) ?? (throw 'The password needs 8 characters.');
      final shelf = await _shelf();
      String two(int n) => '$n'.padLeft(2, '0');
      await shelf.put('LectusPlay ${t.year}-${two(t.month)}-${two(t.day)} ${two(t.hour)}.${two(t.minute)}.${password.isEmpty ? 'json' : 'locked'}', bytes);
      _change({'last': t.millisecondsSinceEpoch, 'problem': ''});
      // Only then the oldest go.
      try { for (final n in (await shelf.all()).skip(most)) { await shelf.drop(n); } } catch (_) { /* next time */ }
    } finally { busy = false; notifyListeners(); }
  }

  Future<List<String>> all() async => (await _shelf()).all();
  Future<Uint8List> get(String name) async => (await _shelf()).get(name);

  /// The text of a file. A locked one is tried with [password] first, then [ask] asks for one. Null when nobody typed it.
  static Future<String?> read(Uint8List bytes, String password, Future<String?> Function(Future<String?> Function(String) tries) ask) async {
    if (!_starts(bytes, head)) return utf8.decode(bytes, allowMalformed: true);
    Future<String?> tries(String p) => lock.openCopy(password: p, file: bytes);
    return (password.isEmpty ? null : await tries(password)) ?? await ask(tries);
  }
  static bool _starts(Uint8List b, String s) { final h = utf8.encode(s); return b.length > h.length && listEquals(b.sublist(0, h.length), h); }

  /// The password that is set, for its own backups.
  String get password => '${_set['lock'] ?? ''}';
}
