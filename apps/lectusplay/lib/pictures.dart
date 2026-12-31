import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:crypto/crypto.dart' show sha256;
import 'package:flutter/foundation.dart';
import 'package:flutter/painting.dart';

/// Posters stay on the disk, so that rows have their pictures at once, and also while nobody answers.
class KeptPicture extends ImageProvider<KeptPicture> {
  const KeptPicture(this.url);
  final String url;

  /// None: nothing is kept, as in a browser, which does that itself.
  static Directory? folder;
  static const most = 200 << 20, days = 30;
  static final _client = HttpClient()..connectionTimeout = const Duration(seconds: 15);

  static Future<void> begin(Directory cache) async {
    try {
      final d = await Directory('${cache.path}/pictures').create(recursive: true);
      folder = d;
      unawaited(Future<void>.delayed(const Duration(seconds: 20), () => tidy(d)).catchError((_) {}));
    } on FileSystemException { /* then they come over the network each time */ }
  }

  /// Those that nobody saw for the longest time go first.
  @visibleForTesting
  static Future<void> tidy(Directory d, [int most = most]) async {
    final l = [await for (final f in d.list()) if (f is File) (f, await f.stat())]..sort((a, b) => b.$2.modified.compareTo(a.$2.modified));
    var all = 0;
    for (final (f, s) in l) { all += s.size; if (all > most) await f.delete(); }
  }

  /// Home has another address elsewhere, but its pictures are the same.
  @visibleForTesting
  static String name(String url) => sha256.convert(utf8.encode(url.replaceFirst(RegExp(r'^https?://[^/]+(?=/media/Items/)'), ''))).toString().substring(0, 32);

  @override
  Future<KeptPicture> obtainKey(ImageConfiguration configuration) => SynchronousFuture(this);
  @override
  ImageStreamCompleter loadImage(KeptPicture key, ImageDecoderCallback decode) => MultiFrameImageStreamCompleter(codec: _load(decode), scale: 1, debugLabel: url);

  Future<ui.Codec> _load(ImageDecoderCallback decode) async {
    try { return await decode(await ui.ImmutableBuffer.fromUint8List(await bytes())); } catch (_) {
      // Else it would never be asked for again.
      scheduleMicrotask(() => PaintingBinding.instance.imageCache.evict(this));
      rethrow;
    }
  }

  @visibleForTesting
  Future<Uint8List> bytes() async {
    final d = folder, f = d == null ? null : File('${d.path}/${name(url)}');
    DateTime? when;
    try { when = await f?.lastModified(); } on FileSystemException { /* not here yet */ }
    final old = when == null ? null : DateTime.now().difference(when);
    // One with a tag in its address never changes. Others may, so they are looked at again after a month.
    if (old != null && (old.inDays < days || url.contains('tag='))) {
      final b = await _read(f!);
      if (b != null) { if (old.inDays > 0) f.setLastModified(DateTime.now()).ignore(); return b; }
    }
    try {
      final a = await (await _client.getUrl(Uri.parse(url))).close();
      if (a.statusCode != 200) { a.drain<void>().ignore(); throw NetworkImageLoadException(statusCode: a.statusCode, uri: Uri.parse(url)); }
      final b = await consolidateHttpClientResponseBytes(a);
      if (b.isEmpty) throw NetworkImageLoadException(statusCode: a.statusCode, uri: Uri.parse(url));
      if (f != null) unawaited(_keep(f, b));
      return b;
    } catch (_) {
      final b = when == null ? null : await _read(f!);
      if (b != null) return b;
      rethrow;
    }
  }
  static Future<Uint8List?> _read(File f) async { try { final b = await f.readAsBytes(); return b.isEmpty ? null : b; } on FileSystemException { return null; } }
  static int _n = 0;
  static Future<void> _keep(File f, Uint8List b) async {
    try { await (await File('${f.path}.${_n++}').writeAsBytes(b)).rename(f.path); } on FileSystemException { /* no room: it plays without */ }
  }

  @override
  bool operator ==(Object other) => other is KeptPicture && other.url == url;
  @override
  int get hashCode => url.hashCode;
  @override
  String toString() => 'KeptPicture($url)';
}
