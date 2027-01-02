import 'package:flutter/widgets.dart';

import '../browse.dart';
import '../data.dart';
import '../go.dart';
import '../outside.dart';
import '../own_lists.dart' show ownListsOf;
import '../parts.dart';
import '../thing.dart';
import '../version_pick.dart';
import 'down.dart' show downMenu, takeAlong;
import '../record.dart' show plans;
import 'care_guests.dart' show sharedOf, shareTitle;
import 'play_on.dart' show canOthers, canSend, playOn;
import 'remote_now.dart' show openRemote;
import 'watch_together.dart' show startTogether;
import 'lib_edit.dart' show changeTitle, changedAt;
import 'library.dart' show Choice, choose;
import 'own_lists.dart' show rateIt;

Resume? resumeOf(Library lib, String id) => lib.resume.where((r) => r.item.id == id).firstOrNull;

/// Plays a title: a film from where it was, a show the episode that is next.
Future<void> playItem(BuildContext context, Item item, {Version? version, bool fromStart = false}) async {
  final lib = LibraryOf.read(context), r = resumeOf(lib, item.id);
  var e = r?.episode;
  if (item.kind == Kind.show && (e == null || fromStart)) {
    try { e = (await Go.during(context, lib.episodes(item, e?.season ?? 1))).firstOrNull; } catch (_) {}
    if (!context.mounted) return;
    if (e == null) return say(context, 'No episodes yet.');
    if (fromStart && r?.episode != null) e = r!.episode;
  }
  await Go.play(context, item: item, episode: e, version: version, fromStart: fromStart);
}

/// The title as it would play now: the episode that is next, and where it was left.
Future<(Thing, Duration)?> _whatNow(BuildContext context, Item item, Version? version) async {
  final lib = LibraryOf.read(context);
  try {
    final p = await Go.during(context, lib.open(item: item, version: version)), t = Thing.of(lib, item: p.item ?? item, episode: p.episode, version: version ?? p.version);
    return t == null ? null : (t, p.from);
  } catch (e) { if (context.mounted) say(context, whyNot(e)); return null; }
}

/// "Play on": straight from a title to another screen.
Future<void> sendItem(BuildContext context, Item item, {Version? version}) async {
  final w = await _whatNow(context, item, version);
  if (w == null || !context.mounted) return;
  await playOn(context, w.$1, from: () => w.$2, onPlays: (c) { Navigator.of(c).pop(); if (context.mounted) openRemote(context); });
}
Future<void> togetherItem(BuildContext context, Item item, {Version? version}) async {
  final w = await _whatNow(context, item, version);
  if (w != null && context.mounted) await startTogether(context, w.$1, at: w.$2);
}

/// "Continue S1 E3", "Play"
String playWords(Library lib, Item item) {
  final r = resumeOf(lib, item.id), e = r?.episode;
  return r == null ? 'Play' : e == null ? 'Continue' : 'Continue S${e.season} E${e.number}';
}

/// All that can be done with a title: a right click, a long press or the menu key. [all] opens the row it is in.
Future<void> options(BuildContext context, Item item, {VoidCallback? all, String allName = '', bool page = true, Version? version, ValueChanged<Version>? onVersion, VoidCallback? onChanged}) async {
  final lib = LibraryOf.read(context), pages = lib.pages, r = resumeOf(lib, item.id), saved = lib.saved(item.id), done = pages.watchedAll(item.id), show = item.kind == Kind.show;
  final been = pages.history.any((b) => b.item.id == item.id);
  Future<void> versions() async {
    var full = item;
    if (full.versions.any((v) => v.name.isEmpty)) { try { full = await lib.item(item.id); } catch (_) {} }
    if (!context.mounted) return;
    final v = await VersionPick.open(context, versions: full.versions, chosen: version ?? full.versions.firstOrNull);
    if (v == null || !context.mounted) return;
    onVersion != null ? onVersion(v) : playItem(context, full, version: v);
  }

  Future<void> watched() async {
    if (!show) return pages.mark(item, !done);
    final l = <Episode>[];
    try { final full = await lib.item(item.id); for (var s = 1; s <= full.seasons; s++) { l.addAll(await lib.episodes(full, s)); } } catch (_) {}
    if (l.isNotEmpty) pages.mark(item, !done, episodes: l);
  }

  final l = [
    (Choice(playWords(lib, item), icon: 'play', note: r == null || show ? '' : r.note), () => playItem(context, item)),
    if (r != null) (const Choice('Play from the start', icon: 'restart'), () => playItem(context, item, fromStart: true)),
    if (page) (const Choice('Details', icon: 'info'), () => Go.title(context, item)),
    (Choice(saved ? 'Remove from my list' : 'Save to my list', icon: saved ? 'heart_full' : 'heart'), () => lib.save(item.id, !saved)),
    if (lib.downs.may(item) && !show) lib.downs.of(item) == null ? (const Choice('Download', icon: 'download'), () => takeAlong(context, item, version: version)) : (const Choice('Your download', icon: 'download'), () => downMenu(context, lib.downs.of(item)!)),
    (Choice(done ? 'Mark as not watched' : 'Mark as watched', icon: done ? 'eye_off' : 'eye'), () => watched()),
    if (ownListsOf(lib) case final own?) (Choice('Rate', icon: 'star', note: own.rated(item) == 0 ? '' : '${own.rated(item)} of 10'), () => rateIt(context, item)),
    if (item.versions.length > 1) (const Choice('Versions', icon: 'version'), () => versions()),
    (const Choice('Trailer', icon: 'trailer'), () => Outside.trailer(context, item: item)),
    if (canSend(lib, item)) (const Choice('Play on another screen', icon: 'cast'), () => sendItem(context, item, version: version)),
    if (canOthers(lib) && (Thing.of(lib, item: item)?.shared ?? false)) (const Choice('Watch together', icon: 'users'), () => togetherItem(context, item, version: version)),
    if (sharedOf(lib, item) case final shared?) (const Choice('A link for a guest', icon: 'share'), () => shareTitle(context, item, shared)),
    if (changedAt(lib, item) case final id?) (const Choice('Change', icon: 'pencil'), () async { if (await changeTitle(context, item, id)) onChanged?.call(); }),
    if (r != null) (const Choice('Remove from Continue', icon: 'trash'), () => lib.forget(r))
    else if (been) (const Choice('Remove from history', icon: 'trash'), () => pages.forgetTitle(item.id)),
    if (all != null) (Choice('All of $allName', icon: 'grid'), all),
  ];
  final i = await choose(context, title: item.name, choices: [for (final (c, _) in l) c]);
  if (i != null && context.mounted) l[i].$2();
}

/// What can be done with a film that is on this evening.
Future<void> tonightMenu(BuildContext context, Tonight t) => airingMenu(context, t.channel, t.programme, item: t.film);

Future<void> airingMenu(BuildContext context, Channel channel, Programme programme, {Item? item}) async {
  final lib = LibraryOf.read(context), at = clock(programme.start), can = programme.start.isAfter(lib.now), set = can && plans.reminded(channel, programme);
  final l = [
    if (can) (Choice(set ? 'No reminder' : 'Remind me at $at', icon: 'bell'), () => plans.remind(channel, programme, !set)),
    (Choice('Watch ${channel.name} now', icon: 'play'), () => Go.play(context, channel: channel)),
    if (item != null) (const Choice('Watch the film from my service', icon: 'film'), () => Go.title(context, item)),
  ];
  final i = await choose(context, title: programme.name, text: '$at to ${clock(programme.end)}, ${channel.name}', choices: [for (final (c, _) in l) c]);
  if (i != null && context.mounted) l[i].$2();
}
