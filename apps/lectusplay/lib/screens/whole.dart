import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wakelock_plus/wakelock_plus.dart';

import '../care.dart' show CareFiles;
import '../data.dart';
import '../go.dart';
import '../parts.dart';
import '../shelf.dart';
import 'care_parts.dart' show careWhy;
import 'music_bar.dart' show BarRoutes;
import 'player.dart';

/// Opens a page that has the whole window to itself: a photo, a book. The bar of the music stays away from it.
Future<void> whole(BuildContext context, Widget page) => Navigator.of(context, rootNavigator: true).push(PageRouteBuilder<void>(settings: const RouteSettings(name: BarRoutes.now),
  pageBuilder: (_, _, _) => page, transitionDuration: const Duration(milliseconds: 220), transitionsBuilder: (_, a, _, child) => FadeTransition(opacity: a, child: child)));

/// The screen does not go dark while somebody reads or looks on.
void stayLit(bool on) { unawaited((on ? WakelockPlus.enable() : WakelockPlus.disable()).catchError((_) {})); }

/// Takes the file of a photo, a video or a book along, to wherever the system keeps files.
Future<void> saveIt(BuildContext context, AtHome home, String id) async {
  try {
    final (url, name) = await home.file(id);
    if (await CareFiles.save(url, name) && context.mounted) say(context, 'Saved.');
  } catch (e) { if (context.mounted) say(context, careWhy(e)); }
}

/// Plays a video of the photos. A browser gets it the way it can take it, everything else the file itself.
Future<void> playShot(BuildContext context, AtHome home, Photo p, String title) async {
  try {
    final url = kIsWeb ? await _inBrowser(home, p.id) : (await home.file(p.id)).$1;
    if (context.mounted) await Go.to(context, PlayerScreen(Playing(url, title: title, note: p.album)));
  } catch (e) { if (context.mounted) say(context, careWhy(e)); }
}

Future<String> _inBrowser(AtHome home, String id) async {
  final a = await home.home.request('POST', '/v1/tickets', {'who': home.who, 'items': [{'item': id}], 'profile': {
    'DirectPlayProfiles': [{'Type': 'Video', 'Container': 'mp4,m4v,mov', 'VideoCodec': 'h264', 'AudioCodec': 'aac,mp3'}, {'Type': 'Video', 'Container': 'webm', 'VideoCodec': 'vp8,vp9', 'AudioCodec': 'opus,vorbis'}],
    'TranscodingProfiles': [{'Type': 'Video', 'Container': 'mp4', 'Protocol': 'hls', 'VideoCodec': 'h264', 'AudioCodec': 'aac'}]}});
  final l = a is Map ? a['items'] : null, u = l is List && l.isNotEmpty && l.first is Map ? (l.first as Map)['url'] : null;
  return u is String ? u : throw StateError('This cannot be played now.');
}
