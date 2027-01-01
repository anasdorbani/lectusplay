import 'dart:async';
import 'dart:math';

import 'package:material_ui/material_ui.dart';

import '../browse.dart';
import '../data.dart';
import '../go.dart';
import '../home_data.dart';
import '../live_data.dart';
import '../loading.dart';
import '../look.dart';
import '../own_lists.dart' show ownListsOf;
import '../parts.dart';
import '../plug_rows.dart';
import '../shell.dart' show barSpace;
import '../start.dart' show Who;
import '../strip.dart';
import 'down_home.dart';
import 'front.dart';
import '../sport_art.dart';
import 'matches.dart';

class HomeScreen extends StatefulWidget {
  const HomeScreen({super.key});
  @override
  State<HomeScreen> createState() => _HomeScreenState();
}

class _HomeScreenState extends State<HomeScreen> with HomeRows {
  @override
  Widget build(BuildContext context) {
    final d = LibraryOf.of(context).downs;
    return ListenableBuilder(listenable: d, builder: (context, _) => _all(context, d.alone));
  }

  /// While nobody answers, what is on this device stands in place of the preview, and the rows stay as they were last.
  Widget _all(BuildContext context, bool alone) {
    final lib = LibraryOf.of(context);
    final lead = [for (final l in lib.latest) Slot(item: l.item, badge: l.word, trailer: l.trailer)];
    return Stack(fit: StackFit.expand, children: [Front(
      wide: true, lead: alone ? const [] : lead, above: alone ? const DownHome() : null, loading: !alone && coming, actions: !Room.of(context).aside(MediaQuery.sizeOf(context)) ? const [_Busy(), _Search(), _Gear(), Who(size: 44)] : Room.of(context) == Room.phone ? const [_Busy(), _Search(), _Gear()] : const [],
      empty: alone ? null : Text('Films, shows and channels appear here once your service has loaded.', style: type(17, 500, Hue.soft, 24)),
      lanes: lanes(context)),
      if (lib.arrivals.firstOrNull case final i?) Positioned(left: 16, right: 16, bottom: max(barSpace(context).bottom, 24), child: Center(child: _Arrived(i, key: ValueKey(i.id)))),
    ]);
  }
}

/// What the rows of Home are made of. The search page has them, too, until somebody types.
mixin HomeRows<T extends StatefulWidget> on State<T> {
  // Keeps what is on now true while the page stays open.
  late final Timer minute = Timer.periodic(const Duration(minutes: 1), (_) { if (mounted) setState(() {}); });
  final shelves = <Kind, List<Shelf>>{};
  List<Channel> mine = const [], now = const [];
  List<Game> matches = const [];
  List<PlugRow> plugged = const [];
  DateTime? _plugged;
  Feed? films, episodes;
  String? source;

  @override
  void initState() { super.initState(); minute; }
  @override
  void dispose() { minute.cancel(); films?.gone = true; episodes?.gone = true; super.dispose(); }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final lib = LibraryOf.of(context), s = '${lib.me.id} ${lib.services.where((s) => s.on).map((s) => '${s.id} ${s.updated} ${s.movies}').join()}';
    if (s == source) { _channels(); _plugs(lib, s); return; }
    source = s; _plugged = null; plugged = const [];
    _plugs(lib, s);
    films?.gone = true; episodes?.gone = true;
    films = Feed(lib, Kind.movie, const Ask(all: true, sort: 1), _again);
    episodes = Feed(lib, Kind.show, const Ask(all: true, sort: 1), _again);
    for (final k in Kind.values) { lib.pages.shelves(k).then((l) { if (mounted && source == s) setState(() => shelves[k] = l); }, onError: (_) {}); }
    _channels();
    matchesOf(lib)?.matches().then((l) { if (mounted && source == s) { setState(() => matches = l); sportArt.want(l.take(24), allowed: lib.choice('sportart', 'true') == 'true'); unawaited(tellTeams(lib)); } }, onError: (_) {});
  }

  /// Rows of plug-ins, again after as long as Home keeps them itself.
  void _plugs(Library lib, String s) {
    if (_plugged case final t? when lib.now.difference(t).inMinutes.abs() < 10) return;
    _plugged = lib.now;
    plugRows(lib).then((l) { if (mounted && source == s && (l.isNotEmpty || plugged.isNotEmpty)) setState(() => plugged = l); });
  }

  /// Today's, those of one's teams first.
  List<Slot> _sport(Library lib) {
    final t = lib.now, end = DateTime(t.year, t.month, t.day + (t.hour < 5 ? 0 : 1), 5), teams = matchesOf(lib)?.teams ?? const <String>[];
    final l = [for (final m in matches) if (m.start == null || m.stop!.isAfter(t) && m.start!.isBefore(end)) Slot(match: m, done: m.has(teams))];
    return [for (final s in l) if (s.done) s, for (final s in l) if (!s.done) s].take(30).toList();
  }

  void _again() { if (mounted) setState(() {}); }

  Future<void> _channels() async {
    final lib = LibraryOf.read(context), r = lib.region;
    try {
      var a = lib is LiveLibrary ? await (lib as LiveLibrary).recent() : const <Channel>[];
      if (a.isEmpty) a = await lib.channels(group: 'Favourites');
      final b = r.isEmpty ? lib.onNow : (await lib.channels()).where((c) => c.region == r).take(40).toList();
      if (!mounted || r != lib.region || listEquals2(a, mine) && listEquals2(b, now)) return;
      setState(() { mine = a; now = b; });
    } catch (_) {}
  }

  bool get coming => shelves.length < 2;

  /// All rows, those with nothing in them as well.
  List<Lane> lanes(BuildContext context) {
    final lib = LibraryOf.of(context), regions = lib.regions, been = lib.pages.history, phone = !Room.of(context).big;
    final said = {for (final s in lib.suggestions('home')) s.title: s};
    Shelf? shelf(Kind k, String name) => shelves[k]?.where((s) => s.name == name).firstOrNull;
    List<Slot> items(Iterable<Item> l, [Map<String, String> notes = const {}]) => [for (final i in l) Slot(item: i, note: notes[i.id])];
    Lane mineLane(String id, String title, Kind k) {
      final own = said[title], s = shelf(k, 'For you');
      return Lane(id, title, note: own?.note ?? s?.note ?? '', slots: items(own?.items ?? s?.items ?? const [], own?.notes ?? const {}));
    }
    Iterable<Item> watched(Kind k) => [for (final b in been) if (b.item.kind == k) b.item];
    final apps = {for (final k in Kind.values) for (final a in shelf(k, 'Streaming services')?.apps ?? const <App>[]) a.name: a}.values;
    // It stands higher on a day when a team of theirs plays.
    final sport = Lane('sport', 'Sport today', cut: Cut.match, slots: _sport(lib), open: () => Go.to(context, const MatchesScreen())), mineToday = sport.slots.any((s) => s.done);
    return [
      Lane('continue', 'Continue', slots: [for (final r in lib.resume) Slot(item: r.item, resume: r, note: phone ? r.note.replaceFirst(RegExp(r' left$'), '') : null, said: r.note)]),
      Lane('channels', 'Channels you watch', cut: Cut.station, slots: [for (final c in mine) Slot(channel: c)]),
      if (mineToday) sport,
      Lane('top', 'Top 10 this week', cut: Cut.top, slots: items(lib.top.take(10))),
      mineLane('films', 'Films for you', Kind.movie), mineLane('shows', 'Shows for you', Kind.show),
      if (ownListsOf(lib) case final own?) for (final l in own.onHome) Lane('list ${l.key}', l.name, note: l.place, slots: items(own.ownRows[l.key] ?? const [])),
      for (final p in plugged) Lane('plug ${p.id}', p.name, note: p.from, slots: items(p.items)),
      Lane('soon', 'Soon in cinemas', cut: Cut.soon, slots: [for (final s in lib.soon) Slot(soon: s, trailer: s.trailer)]),
      Lane('now', 'On now', cut: Cut.station, slots: [for (final c in now) Slot(channel: c)], chips: regions.isEmpty ? const [] : ['All', for (final r in regions) r.name], chip: regions.indexWhere((r) => r.name == lib.region) + 1, onChip: (i) => lib.region = i == 0 ? '' : regions[i - 1].name),
      if (!mineToday) sport,
      Lane('tonight', 'Films on TV tonight', cut: Cut.tonight, slots: [for (final t in lib.tonight) if (t.programme.end.isAfter(lib.now)) Slot(tonight: t)]),
      if (said['New movies'] case final n?) Lane('new films', 'New films', note: n.note, slots: items(n.items, n.notes), open: () => Go.search(context, section: 'movies', ask: const Ask(all: true, sort: 1)))
      else Lane('new films', 'New films', feed: films, open: () => Go.search(context, section: 'movies', ask: const Ask(all: true, sort: 1))),
      if (said['New episodes'] case final n?) Lane('new episodes', 'New episodes', note: n.note, slots: items(n.items, n.notes))
      else Lane('new episodes', 'New episodes', feed: episodes, open: () => Go.search(context, section: 'shows', ask: const Ask(all: true, sort: 1))),
      Lane('apps', 'Streaming services', cut: Cut.app, slots: [for (final a in apps) Slot(app: a)]),
      Lane('awards', 'Award winners', slots: items(lib.awards)),
      Lane('short', 'Short enough for tonight', note: 'Under 90 minutes', slots: items(lib.short)),
      Lane('films watched', 'Films you watched', slots: items(watched(Kind.movie))), Lane('shows watched', 'Shows you watched', slots: items(watched(Kind.show))),
    ];
  }
}

/// The rows of Home on the search page, from which somebody can begin without typing. [live]: only what is on TV.
class SearchStart extends StatefulWidget {
  const SearchStart({super.key, this.live = false, this.above, required this.within});
  final bool live;
  final Widget? above;
  final Within within;
  @override
  State<SearchStart> createState() => _SearchStartState();
}

class _SearchStartState extends State<SearchStart> with HomeRows {
  static const _live = {'channels', 'now', 'sport', 'tonight'}, _not = {'continue', 'channels', 'soon', 'films watched', 'shows watched'};
  @override
  Widget build(BuildContext context) => Front(
    lanes: [for (final l in lanes(context)) if (widget.live ? _live.contains(l.id) : !_not.contains(l.id)) l], above: widget.above, within: widget.within, loading: !widget.live && coming,
    empty: widget.live ? null : Text('Films, shows and channels appear here once your service has loaded.', style: type(17, 500, Hue.soft, 24)));
}

/// A film somebody waited for can be watched now.
class _Arrived extends StatelessWidget {
  const _Arrived(this.item, {super.key});
  final Item item;
  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.read(context);
    return Container(
      constraints: const BoxConstraints(maxWidth: 460), padding: const EdgeInsets.fromLTRB(8, 8, 4, 8), decoration: BoxDecoration(color: const Color(0xF51C1626), borderRadius: BorderRadius.circular(20), boxShadow: const [BoxShadow(color: Color(0x99000000), blurRadius: 30)]),
      child: Row(mainAxisSize: MainAxisSize.min, children: [
        Flexible(child: Press(label: '${item.name} can be watched now', radius: 14, onTap: () { lib.arrivalSeen(item); Go.title(context, item); }, child: Row(mainAxisSize: MainAxisSize.min, children: [
          ClipRRect(borderRadius: BorderRadius.circular(8), child: SizedBox(width: 40, height: 60, child: Pic(item.poster, width: 40, other: ColoredBox(color: tone(item.name))))), const SizedBox(width: 14),
          Flexible(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [Text('You can watch it now', style: type(13, 600, Hue.lilac)), Text(item.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600))])),
        ]))),
        const SizedBox(width: 8), Round('remove', 'Close', () => lib.arrivalSeen(item), size: 44, inner: 16, color: const Color(0x00000000)),
      ]));
  }
}

bool listEquals2(List<Channel> a, List<Channel> b) => a.length == b.length && [for (var i = 0; i < a.length; i++) a[i].id == b[i].id].every((x) => x);

class _Search extends StatelessWidget {
  const _Search();
  @override
  Widget build(BuildContext context) => Round('search', 'Search', () => Go.search(context), size: 44, inner: 22, color: const Color(0x80000000));
}

/// The floating bar has no room for Settings.
class _Gear extends StatelessWidget {
  const _Gear();
  @override
  Widget build(BuildContext context) => Round('gear', 'Settings', () => Go.settings(context), size: 44, inner: 22, color: const Color(0x80000000));
}

/// On a phone the loading mark is only there while lists come, or when something is wrong.
class _Busy extends StatelessWidget {
  const _Busy();
  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: Loading.one, builder: (_, _) => !Loading.one.busy && Loading.one.wrong == null ? const SizedBox.shrink()
    : Press(label: LoadMark.words, radius: 22, onTap: () => LoadMark.show(context), child: const SizedBox.square(dimension: 44, child: Center(child: LoadMark(size: 34)))));
}
