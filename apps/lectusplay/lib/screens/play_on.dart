import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../home_sync.dart' show HomeSync, NoHome;
import '../look.dart';
import '../parts.dart';
import '../screens_out.dart';
import '../thing.dart';
import '../together.dart';
import 'devices.dart' show homeOf;
import 'player_line.dart' show Waiting;
import 'player_panel.dart' show SidePage, sidePanel;

Screens screensOf(Library lib) => Screens.of(lib, homeOf(lib), () => lib.me.id);
Rooms roomsOf(Library lib) => Rooms.of(lib, homeOf(lib), () => lib.me.id);

/// Whether this Home knows other screens and rooms.
bool canOthers(Library lib) => homeOf(lib).joined && roomsOf(lib).can == true;

/// Whether another screen can get this title: one of Home's library, or a film of a service.
bool canSend(Library lib, Item item) => canOthers(lib) && (item.kind == Kind.show ? [item.id, for (final v in item.versions) v.id].any((id) => lib.services.any((s) => s.kind == 'home' && id.startsWith('${s.id}:'))) : Thing.of(lib, item: item)?.onScreen(lib) != null);

/// A page of the player that also stands on its own: beside what is there on wide windows, as a sheet on phones.
Future<void> openPage(BuildContext context, SidePage page, {required Listenable news}) {
  final room = Room.of(context), size = MediaQuery.sizeOf(context);
  if (room != Room.phone && room != Room.upright) return sidePanel(context, page, news: news);
  return showModalBottomSheet<void>(
    context: context, useRootNavigator: true, isScrollControlled: true, backgroundColor: Hue.sheet, barrierColor: const Color(0x8C000000), elevation: 0, clipBehavior: Clip.antiAlias,
    shape: const RoundedRectangleBorder(borderRadius: BorderRadius.vertical(top: Radius.circular(32))), constraints: BoxConstraints(maxWidth: 560, maxHeight: size.height * .82),
    builder: (context) => Semantics(scopesRoute: true, namesRoute: true, label: page.title, explicitChildNodes: true, child: SafeArea(top: false, child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Padding(padding: const EdgeInsets.fromLTRB(28, 28, 28, 10), child: Text(page.title, style: type(26, 700))),
      Flexible(child: ListenableBuilder(listenable: news, builder: (context, _) => ListView(shrinkWrap: true, padding: const EdgeInsets.fromLTRB(14, 0, 14, 16), children: page.rows(context)))),
    ]))));
}

/// One line of such a page: an icon or a face, a name with a small line below it, and what stands at its end.
class PageRow extends StatelessWidget {
  const PageRow(this.lead, this.name, this.onTap, {super.key, this.note = '', this.end, this.on, this.tone = Hue.soft});
  final Widget lead;
  final String name, note;
  final Color tone;
  final Widget? end;
  final bool? on;
  final VoidCallback? onTap;
  @override
  Widget build(BuildContext context) => Press(label: [name, if (note.isNotEmpty) note].join(', '), chosen: on, onTap: onTap, radius: 16, child: Container(
    constraints: const BoxConstraints(minHeight: 66), padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 9),
    child: Row(children: [
      SizedBox(width: 44, child: Center(child: lead)), const SizedBox(width: 14),
      Expanded(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17.5, 600)),
        if (note.isNotEmpty) Text(note, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 500, tone)),
      ])),
      if (end != null) Padding(padding: const EdgeInsets.only(left: 12), child: end),
    ])));
}

/// This device, as a picture.
String get thisIcon => switch (HomeSync.deviceKind) { 'phone' || 'tablet' => 'phone', _ => 'desktop' };
String _thisOne() => switch (HomeSync.deviceKind) { 'phone' => 'This phone', 'tablet' => 'This tablet', 'browser' => 'This browser', _ => 'This computer' };
String _name(Library lib, String who) => lib.people.where((p) => p.id == who).firstOrNull?.name ?? 'Somebody';

/// What a screen is doing: "Kids watch The General", or what it is.
String _doing(Library lib, ScreenOut s) {
  final n = s.now, t = n?.one?.title ?? '';
  if (n == null || !n.on) return s.kind;
  return n.hidden || t.isEmpty ? 'In use' : n.who == lib.me.id ? 'Plays $t' : '${_name(lib, n.who)} watches $t';
}

/// What goes there: the title, and the episodes after it when they go on by themselves. Home takes fifty.
Future<List<Thing>> _queue(Library lib, Thing first) async {
  final show = first.item, e = first.episode, l = [first];
  if (show == null || e == null || lib.choice('autonext', 'On') != 'On') return l;
  try {
    for (var s = e.season; s <= e.season + 1 && l.length < 50; s++) {
      for (final x in await lib.episodes(show, s)) { if ((x.season > e.season || x.number > e.number) && x.id.isNotEmpty && l.length < 50) l.add(Thing.of(lib, item: show, episode: x, version: first.version)!); }
    }
  } catch (_) { /* then this one only */ }
  return l;
}

/// "Play on": every screen of the home in one list. [from] is asked when somebody chose. [onPlays] hears that it plays over there; without it the page of the remote opens.
SidePage screensPage(Library lib, Thing what, {required Duration Function() from, required void Function(BuildContext context) onPlays}) {
  final s = screensOf(lib);
  var chosen = '', wrong = '';
  Future<void> play(BuildContext c, ScreenOut to) async {
    if (chosen.isNotEmpty) return;
    chosen = to.id; wrong = ''; s.stir();
    try {
      final l = [for (final t in await _queue(lib, what)) if (t.onScreen(lib) != null) t], items = [for (final t in l) t.onScreen(lib)!];
      if (items.isEmpty) throw const NoHome(code: 'form', words: 'This cannot be played on another screen.');
      await s.play(to, items, from: from(), things: l);
      if (c.mounted) onPlays(c);
    } on NoHome catch (e) { wrong = screenWhy(e, to.name); } catch (_) { wrong = '${to.name} does not answer.'; } finally { chosen = ''; s.stir(); }
  }
  return SidePage('Play on', (c) => [
    PageRow(Ic(thisIcon, size: 26), _thisOne(), () => Navigator.of(c).pop(), on: true, end: const Ic('check', size: 20)),
    for (final x in s.all) PageRow(Ic(x.icon, size: 26), x.name, () => play(c, x), note: _doing(lib, x), end: x.id == chosen ? const Waiting(true, size: 28) : null),
    if (wrong.isNotEmpty) Semantics(liveRegion: true, child: Padding(padding: const EdgeInsets.fromLTRB(16, 10, 16, 4), child: Text(wrong, style: type(16, 600, Hue.wait, 22)))),
    if (s.looking) const Padding(padding: EdgeInsets.all(18), child: Center(child: Waiting(true, size: 34)))
    else if (s.all.isEmpty) Padding(padding: const EdgeInsets.fromLTRB(16, 10, 16, 8), child: Text(s.problem.isNotEmpty ? s.problem : 'No other screen was found at home.', style: type(16, 500, Hue.soft, 22))),
  ]);
}

/// Why a screen does not play, in words.
String screenWhy(NoHome e, String name) => switch (e.code) {
  'screen' => '$name does not answer.', 'form' => '$name cannot play this.', 'busy' => 'Somebody else watches on $name.', 'other' => 'Another app uses $name.', 'cannot' => '$name cannot do this.', 'limit' => 'This is not for you.',
  'time' => 'That was enough for today.', 'away' => 'That only works at home.', 'ffmpeg' => 'Home cannot convert this just now.', 'stream' => 'Your TV service does not answer.', 'idle' => 'Nothing plays there any more.', _ => e.words.isEmpty ? '$name did not play it.' : e.words,
};

/// Opens the list, and looks for screens as long as it is open.
Future<void> playOn(BuildContext context, Thing what, {required Duration Function() from, required void Function(BuildContext context) onPlays}) async {
  final lib = LibraryOf.read(context), s = screensOf(lib);
  s.look();
  try { await openPage(context, screensPage(lib, what, from: from, onPlays: onPlays), news: s); } finally { s.rest(); }
}
