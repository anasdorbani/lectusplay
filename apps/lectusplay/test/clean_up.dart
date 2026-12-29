import 'dart:io';

/// Deletes a test's folder. The app may still be writing a last file into it, so it takes a moment if it has to.
void cleanUp(Directory d) {
  for (var i = 0; ; i++) {
    try { if (d.existsSync()) d.deleteSync(recursive: true); return; } on FileSystemException { if (i == 60) rethrow; sleep(const Duration(milliseconds: 50)); }
  }
}
