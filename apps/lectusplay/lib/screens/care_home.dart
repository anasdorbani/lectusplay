import 'package:material_ui/material_ui.dart';

import '../care.dart';
import '../data.dart';
import '../faces.dart';
import '../home_sync.dart';
import '../look.dart';
import '../parts.dart';
import 'care_away.dart';
import 'care_copies.dart';
import 'care_disks.dart';
import 'care_guests.dart';
import 'care_keys.dart';
import 'care_log.dart';
import 'care_news.dart';
import 'care_parts.dart';
import 'care_plugins.dart';
import 'care_watched.dart';
import 'devices.dart' show HomeFront, homeOf;
import 'lib_smaller.dart';
import 'join_note.dart' show deviceIcon;
import 'services.dart' show Dot, Rule;

/// "Home itself": what needs somebody at the top, who watches now, the week, and everything else one press behind it.
class HomeItself extends StatefulWidget {
  const HomeItself({super.key});
  @override
  State<HomeItself> createState() => _HomeItselfState();
}

class _All {
  _All(this.version, this.seen, this.copies, this.disks, this.log, this.hooks, this.keys, this.guests, this.away, this.plugins);
  final String version;
  final Watching seen;
  final Copies copies;
  final List<DiskOf> disks;
  final List<Happened> log;
  final List<Hook> hooks;
  final int keys;
  final List<GuestLink> guests;
  final Away? away;

  /// Null when this Home is too old for them.
  final List<PluginOf>? plugins;
}

/// Something that wants to be looked at. [seen] is there for what is over by itself.
typedef _Need = ({String icon, String name, String words, bool bad, VoidCallback? open, VoidCallback? seen});

class _HomeItselfState extends State<HomeItself> {
  _All? last;
  int asked = 0;

  /// Who watches now is asked often, the rest once a minute.
  Future<_All> _ask(Care c) async {
    final had = last;
    if (had != null && ++asked % 6 != 0 && !again) {
      final seen = await c.watched();
      return last = _All(had.version, seen, had.copies, had.disks, had.log, had.hooks, had.keys, had.guests, had.away, had.plugins);
    }
    again = false;
    final version = await c.version(); // an older one says here that it cannot do any of it
    final seen = c.watched(), copies = c.copies(), disks = c.disks(), log = c.log(count: 200), hooks = c.hooks(), keys = c.keys(), guests = c.guests().catchError((_) => const <GuestLink>[]), away = c.away().then<Away?>((a) => a, onError: (_) => null), plugins = c.plugins().then<List<PluginOf>?>((p) => p.$1, onError: (_) => null);
    await Future.wait([seen, copies, disks, log, hooks, keys]);
    return last = _All(version, await seen, await copies, await disks, (await log).$1, (await hooks).$1, (await keys).$1.length, await guests, await away, await plugins);
  }
  bool again = false;

  void _open(String title, Widget page, {Widget? button}) { again = true; Further.to(context, title, page, button: button); }

  List<_Need> _needs(Library lib, Homes home, _All a) {
    final now = lib.now, week = now.subtract(const Duration(days: 7)), old = DateTime.fromMillisecondsSinceEpoch(int.tryParse(lib.choice('careseen', '0')) ?? 0), out = <_Need>[];
    void need(String icon, String name, String words, {bool bad = false, VoidCallback? open, VoidCallback? seen}) => out.add((icon: icon, name: name, words: words, bad: bad, open: open, seen: seen));
    void copies() => _open('Backup', const CopiesPane());
    for (final g in home.guests) { need(deviceIcon(g.kind), '${g.name} wants to join', 'The same number is on it: ${g.digits}', open: () => HomeFront.ask?.call(g)); }
    for (final d in a.disks.where((d) => !d.good)) { need('disk', '${diskName(d.place)}: ${d.state == 'full' ? 'full' : 'nearly full'}', '${bytesWords(d.free)} of ${bytesWords(d.all)} left', bad: d.state == 'full', open: () => _open('Disks', const DisksPane())); }
    if (!a.copies.there) { need('save_copy', 'The folder for the copies cannot be found', a.copies.at, bad: true, open: copies); }
    else if (a.copies.problem.isNotEmpty) { need('save_copy', 'The last copy could not be made', a.copies.problem, bad: true, open: copies); }
    else if (a.copies.last == null) { need('save_copy', 'There is no copy yet', 'One press makes it', open: copies); }
    else if (now.difference(a.copies.last!).inDays > 21) { need('save_copy', 'The last copy is old', dayWords(a.copies.last!, now), open: copies); }
    for (final h in a.hooks.where((h) => h.on && !h.good)) { need('send', 'News to ${h.name} does not arrive', h.words, open: () => _open('News to other programs', const NewsPane())); }
    for (final p in a.plugins ?? const <PluginOf>[]) { if (p.paused) need('unplug', 'The plug-in ${p.name} is paused', p.words, open: () => _open('Plug-ins', const PluginsPane())); }
    if (a.away case final w? when w.on && w.refused.isNotEmpty) need('globe', 'Your own address does not work yet', whyRefused(w), open: () => _open('Away from home', const AwayPane()));
    // What has a place above is not said twice, and what is good again not at all.
    final said = <String>{};
    for (final (i, e) in a.log.indexed) {
      if (!e.bad || e.at.isBefore(week) || !e.at.isAfter(old) || const {'disk', 'backup', 'news'}.contains(e.kind) || !said.add('${e.what} ${e.about}')) continue;
      if (e.what == 'folder_gone' && a.log.take(i).any((x) => x.what == 'folder_back' && x.about == e.about)) continue;
      need('alert', e.words, e.todo, open: () => _open('What happened', const LogPane(), button: const HelpButton()), seen: () => lib.choose('careseen', '${e.at.millisecondsSinceEpoch}'));
    }
    return out;
  }

  @override
  Widget build(BuildContext context) => CarePane<_All>(ask: _ask, every: const Duration(seconds: 10), build: (context, a, now) {
    final lib = LibraryOf.of(context), home = homeOf(lib), needs = _needs(lib, home, a), bad = a.log.where((e) => e.bad && e.at.isAfter(lib.now.subtract(const Duration(days: 7)))).length, last = a.copies.last;
    final full = a.disks.where((d) => !d.good).firstOrNull, room = [...a.disks]..sort((x, y) => x.free.compareTo(y.free)), news = a.hooks.where((h) => h.on);
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Inside([
        if (needs.isEmpty) const Row(children: [Dot(Health.good), SizedBox(width: 14), Expanded(child: Words('Everything is fine.', big: true))])
        else for (final n in needs.take(6)) Padding(padding: const EdgeInsets.only(bottom: 10), child: _NeedCard(n)),
        const Over('Now'),
        if (a.seen.now.isEmpty) const Words('Nobody watches at the moment.', dim: true),
      ]),
      if (a.seen.now.isNotEmpty) _Now(a.seen.now),
      Inside([
        const Over('The last 7 days', above: 34),
        const SizedBox(height: 8),
        WeekChart(a.seen, () => _open('What was watched', const WatchedPane())),
        const Rule(30, 10),
        On('sync', 'Backup', () => _open('Backup', const CopiesPane()), value: last == null ? 'None yet' : whenWords(last, lib.now), health: last == null || a.copies.problem.isNotEmpty || !a.copies.there ? Health.wait : Health.good),
        if (room.isNotEmpty) On('disk', 'Disks', () => _open('Disks', const DisksPane()), value: '${bytesWords(room.first.free)} free', health: full == null ? Health.good : full.state == 'full' ? Health.bad : Health.wait),
        On('film', 'Smaller movies', () => _open('Smaller movies', const SmallerPane())),
        On('link', 'Links for guests', () => _open('Links for guests', const GuestsPane()), value: a.guests.isEmpty ? 'None' : '${a.guests.length}'),
        On('key', 'Keys for programs', () => _open('Keys for programs', const KeysPane()), value: a.keys == 0 ? 'None' : '${a.keys}'),
        On('send', 'News to other programs', () => _open('News to other programs', const NewsPane()), value: news.isEmpty ? 'None' : '${news.length}', health: news.isEmpty ? null : news.any((h) => !h.good) ? Health.wait : Health.good),
        if (a.plugins case final l?) On('unplug', 'Plug-ins', () => _open('Plug-ins', const PluginsPane()), value: l.isEmpty ? 'None' : '${l.length}', health: !l.any((p) => p.on) ? null : l.any((p) => p.on && (p.paused || !p.good)) ? Health.wait : Health.good),
        On('list', 'What happened', () => _open('What happened', const LogPane(), button: const HelpButton()), value: bad == 0 ? 'No problems' : '$bad problem${bad == 1 ? '' : 's'}', health: bad == 0 ? Health.good : Health.wait),
        Padding(padding: const EdgeInsets.only(top: 18), child: Words('${home.name}, version ${a.version}', dim: true)),
      ]),
    ]);
  });
}

class _NeedCard extends StatelessWidget {
  const _NeedCard(this.n);
  final _Need n;
  @override
  Widget build(BuildContext context) => Container(padding: const EdgeInsets.fromLTRB(18, 4, 8, 4), decoration: BoxDecoration(color: const Color(0xFF131313), borderRadius: BorderRadius.circular(20)), child: Two(
    Ic(n.icon == 'save_copy' ? 'sync' : n.icon, color: n.bad ? Hue.bad : Hue.wait), n.name, n.words, onTap: n.open,
    end: n.open == null ? null : const Ic('right', size: 20, color: Hue.dim), button: n.seen == null ? const SizedBox(width: 6) : Round('check', 'Seen', n.seen, size: 40, color: careClear, named: true)));
}

/// Who watches now, side by side.
class _Now extends StatelessWidget {
  const _Now(this.all);
  final List<Plays> all;

  static String how(Plays p) => [p.device.isEmpty ? '' : p.device, if (p.paused) 'Paused' else switch (p.way) { 'direct' => 'As it is', 'sound' => 'Sound made simpler', 'converted' => 'Made smaller', _ => '' }].where((s) => s.isNotEmpty).join('. ');

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), w = Room.of(context) == Room.phone ? 210.0 : 236.0;
    return SingleChildScrollView(scrollDirection: Axis.horizontal, padding: const EdgeInsets.fromLTRB(20, 8, 20, 0), child: Row(crossAxisAlignment: CrossAxisAlignment.start, spacing: 16, children: [
      for (final p in all) MergeSemantics(child: SizedBox(key: ValueKey('${p.device} ${p.name}'), width: w, child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        ClipRRect(borderRadius: BorderRadius.circular(14), child: SizedBox(width: w, height: w * 9 / 16, child: Stack(fit: StackFit.expand, children: [
          _Picture(p, w), if (p.part > 0) Positioned(left: 12, right: 12, bottom: 11, child: Far(p.part)),
        ]))),
        const SizedBox(height: 10),
        Text(p.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 600)),
        if (p.sub.isNotEmpty) Text(p.sub, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(14, 500, Hue.soft, 20)),
        const SizedBox(height: 8),
        Row(children: [
          if (lib.people.where((x) => x.id == p.who).firstOrNull case final who?) Face.of(who, size: 28) else const SizedBox(width: 28, height: 28, child: Center(child: Ic('user', size: 20, color: Hue.soft))),
          const SizedBox(width: 9), Expanded(child: Text([p.person, how(p)].where((s) => s.isNotEmpty).join('. '), maxLines: 2, overflow: TextOverflow.ellipsis, style: type(14, 500, Hue.soft, 19))),
        ]),
      ]))),
    ]));
  }
}

/// The picture of a title by its name, when this device has it.
class _Picture extends StatefulWidget {
  const _Picture(this.p, this.width);
  final Plays p;
  final double width;
  @override
  State<_Picture> createState() => _PictureState();
}

class _PictureState extends State<_Picture> {
  String at = '';
  @override
  void initState() { super.initState(); _find(); }
  @override
  void didUpdateWidget(_Picture old) { super.didUpdateWidget(old); if (old.p.name != widget.p.name) { at = ''; _find(); } }

  Future<void> _find() async {
    final name = widget.p.name, lib = LibraryOf.read(context);
    if (widget.p.live || name.isEmpty) return;
    try {
      final f = await lib.find(name), i = [...f.movies, ...f.shows].where((i) => i.name.toLowerCase() == name.toLowerCase()).firstOrNull;
      if (mounted && i != null && name == widget.p.name) setState(() => at = i.wide.isEmpty ? i.poster : i.wide);
    } catch (_) { /* then without */ }
  }

  @override
  Widget build(BuildContext context) {
    final none = Container(color: Hue.field, alignment: Alignment.center, child: Ic(widget.p.live ? 'tv' : 'film', size: 34, color: Hue.dim));
    return at.isEmpty ? none : Pic(at, width: widget.width, other: none);
  }
}
