import 'dart:io';

import 'package:file_picker/file_picker.dart';
import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/services.dart';

/// Choosing a folder with films or a playlist file with the system's own window. The tests put something else in its place.
class Folders {
  static Folders one = Folders();
  static const _mac = MethodChannel('lectusplay/folder');

  /// Phones and tablets keep every app in its own corner, so only computers have folders to choose.
  bool get there => !kIsWeb && (Platform.isLinux || Platform.isMacOS || Platform.isWindows);

  Future<({String path, String mark})?> choose() async {
    if (Platform.isMacOS) return _of(await _mac.invokeMapMethod<String, String>('choose'));
    final u = await FilePicker.pickDirectory(dialogTitle: 'Folder with films');
    return u == null ? null : (path: u.toFilePath().replaceFirst(RegExp(r'(?<=.)[/\\]$'), ''), mark: '');
  }

  /// Lets the app into a folder that was chosen before. [mark] comes back changed when macOS wants a new one.
  static Future<({String path, String mark})?> open(String mark) async {
    if (kIsWeb || !Platform.isMacOS) return null;
    try { return _of(await _mac.invokeMapMethod<String, String>('open', mark)); } catch (_) { return null; }
  }

  static ({String path, String mark})? _of(Map<String, String>? m) => m == null ? null : (path: m['path']!, mark: m['mark']!);

  /// A playlist: where it is now, and its name.
  Future<({String path, String name})?> playlist() async {
    // Android and iOS know no kind of file for playlists, so there everything can be chosen; the core says when it is none.
    final open = Platform.isAndroid || Platform.isIOS;
    final f = await FilePicker.pickFile(dialogTitle: 'Playlist', type: open ? FileType.any : FileType.custom, allowedExtensions: open ? null : const ['m3u', 'm3u8', 'txt']);
    return f?.path == null ? null : (path: f!.path!, name: f.name);
  }
}
