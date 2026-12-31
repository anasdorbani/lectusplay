import 'dart:convert';

import 'package:material_ui/material_ui.dart';

import '../care.dart' show CareFiles;
import '../casts.dart';
import '../go.dart';
import '../parts.dart';
import '../shelf.dart';
import 'library.dart' show Choice, choose;
import 'music_parts.dart' show tried;
import 'services.dart' show sure, typed;

/// For admins: follows a podcast by its address, or all of a list from another app. Gives whether there is a new one.
Future<bool> followOne(BuildContext context, AtHome home) async {
  final n = await choose(context, title: 'Follow a podcast', choices: const [Choice('By its address', icon: 'link'), Choice('From a file of another app', icon: 'folder', note: 'OPML')]);
  if (n == null || !context.mounted) return false;
  if (n == 1) return _all(context, home);
  var done = false;
  await typed(context, 'Follow a podcast', [('The address of its feed', '', false)], (f) async {
    final url = f.first.trim();
    if (url.isEmpty) return 'Type the address first.';
    try { await home.follow(url.contains('://') ? url : 'https://$url'); done = true; return null; } catch (e) { return whyNot(e); }
  }, button: 'Follow it', keyboard: TextInputType.url, words: 'It stands on the page of the podcast, often behind the sign for RSS.');
  return done;
}

/// The largest list that makes sense; a film chosen by mistake is not read.
const _most = 2 << 20;

Future<bool> _all(BuildContext context, AtHome home) async {
  var n = -1;
  final ok = await tried(context, () async {
    final f = await CareFiles.open();
    if (f == null) return;
    if (f.bytes > _most) throw 'This is no list of podcasts.';
    n = await home.followAll(utf8.decode(await f.read(0, f.bytes), allowMalformed: true));
  });
  if (!ok || n < 0) return false;
  if (context.mounted) say(context, n == 0 ? 'All of them are followed already.' : '$n new podcast${n == 1 ? '' : 's'}. Home reads ${n == 1 ? 'it' : 'them'} now.');
  return n > 0;
}

/// Shows the address of a podcast to an admin, who can give another one.
Future<void> changeAddress(BuildContext context, AtHome home, Podcast p) async {
  Followed? f;
  if (!await tried(context, () async => f = (await home.followed()).where((x) => x.id == p.id).firstOrNull) || !context.mounted) return;
  if (f == null) return say(context, 'It is not followed any more.');
  await typed(context, p.name, [('The address of its feed', f!.url, false)], (l) async {
    if (l.first.trim().isEmpty) return 'Type the address first.';
    try { await home.moveTo(p.id, l.first.trim()); return null; } catch (e) { return whyNot(e); }
  }, keyboard: TextInputType.url, words: f!.trouble.isEmpty ? null : f!.trouble);
}

Future<bool> leavePodcast(BuildContext context, AtHome home, Podcast p) async =>
  await sure(context, 'Do not follow it any more?', 'Its episodes at home are deleted, also those somebody keeps.', 'Do not follow it') && context.mounted && await tried(context, () => home.unfollow(p.id));
