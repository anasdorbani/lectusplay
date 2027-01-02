import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../channels.dart';
import '../data.dart';
import '../engine.dart';
import '../keys.dart';
import '../live_data.dart';
import '../look.dart';
import '../parts.dart';
import '../record.dart';
import '../shell.dart';
import 'channel_own.dart';
import 'channel_page.dart';
import 'live_groups.dart';
import 'live_guide.dart';
import 'live_more.dart';
import 'live_rows.dart';
import 'live_stage.dart';
import 'matches.dart';
import 'multi.dart';
import 'own_groups.dart';
import 'player.dart';
import 'player_panel.dart';
import 'recordings.dart';
import 'regions.dart';
import 'pin.dart';
import 'taping.dart';

part 'live_wide.dart';

/// Live TV. What is on melts into the page and lights it; pressing it lets the same picture grow over the whole screen.
/// On a wide window there are three levels from left to right, as on the TV: groups, channels, programmes. See live_wide.dart.
class LiveScreen extends StatefulWidget {
  /// Live TV was opened since the app began: only the first time may start the last channel.
  static bool begun = false;
  const LiveScreen({super.key, this.events});

  /// The way back to what is live, for who came from there.
  final VoidCallback? events;
  @override
  State<LiveScreen> createState() => _LiveScreenState();
}

class _LiveScreenState extends State<LiveScreen> {
  late final Library lib;
  late final guides = Guides(lib);
  late Place group = Place(_firstGroup());
  late final places = Places(lib);

  /// The channels of the group, and those of them in the chosen language or region.
  List<Channel>? _group, channels;
  String _region = '';
  Channel? _before; // what was on before this one

  /// The channel that was just hidden: its row says so where it was, and brings it back, until one moves on.
  Channel? _hid;
  int _hidAt = 0;
  late int _made = ownOf(lib)?.channelTurn ?? 0; // what was made of the channels, as it was last asked for
  late String _from = channelsOf(lib); // the services that [channels] come from
  late final wide = _Wide(lib.now);
  Channel? chosen;
  Channel? _want;
  bool _seen = false, _begun = false;
  String trouble = ''; // why [chosen] won't open
  late bool _byName;
  final stage = Stage();
  final rows = ScrollController();
  bool low = false; // the list has moved, and on a phone what is on takes less room

  // The search, on this same page: the picture goes on.
  bool searching = false, looking = false;
  final field = TextEditingController();
  final typing = FocusNode();
  List<Channel>? names;
  List<Airing> later = const [];
  String asked = '';
  int _turn = 0;
  Timer? _wait;
  late final Timer _tick;
  late final AppLifecycleListener _life;

  String _firstGroup() { final all = lib.groups('live'); return all.where((g) => g.startsWith('All')).firstOrNull ?? all.firstOrNull ?? 'All channels'; }

  @override
  void initState() {
    super.initState();
    lib = LibraryOf.read(context);
    _byName = lib.byName;
    _region = lib.region;
    recorders.addListener(_onDeck);
    wide.keys.addListener(_onDeck);
    deck.addListener(_onDeck);
    Buttons.hold(_hands);
    rows.addListener(_moved);
    stage.addListener(_grew);
    _tick = Timer.periodic(const Duration(seconds: 30), (_) { if (mounted && _seen) setState(() {}); });
    _life = AppLifecycleListener(
      onPause: () { if (_seen && deck.playing?.live == true && !(deck.engine?.floating ?? false) && (deck.engine?.elsewhere ?? '').isEmpty) deck.close(); },
      onResume: () { if (_seen) _again(); });
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    LibraryOf.of(context);
    if (ownOf(lib)?.channelTurn case final n? when n != _made) { _made = n; if (_begun) _fresh(); }
    if (channelsOf(lib) case final n when n != _from) { _from = n; if (_begun) _others(); }
    if (_begun && _byName != lib.byName) { _byName = lib.byName; _load(); }
    if (_region != lib.region) { _region = lib.region; _sift(); if (searching) _typed(field.text); _show(); }
    final seen = TickerMode.valuesOf(context).enabled;
    if (!_begun) { _begun = true; _seen = seen; _load(first: true); if (seen && !LiveScreen.begun) { LiveScreen.begun = true; if (lib.choice('startwith', 'home') == 'channel') unawaited(_lastOne()); } return; }
    if (seen == _seen) return;
    _seen = seen;
    // The sound of a channel stops when you go elsewhere, and comes back with you.
    if (seen) { _again(); } else { _hid = null; _sift(); }
    if (!seen && !deck.kept) { PlayerScreen.slept = false; _want = null; if (searching) _close(); if (deck.playing?.live == true) deck.close(); }
  }

  @override
  void dispose() {
    _tick.cancel();
    _wait?.cancel();
    recorders.removeListener(_onDeck);
    for (final d in [stage, rows, field, typing, places]) { d.dispose(); }
    wide.dispose();
    barsAway.value = false;
    barsGone.value = 0;
    _life.dispose();
    deck.removeListener(_onDeck);
    Buttons.let(_hands);
    deck.kept = false;
    if (deck.playing?.live == true) deck.close();
    super.dispose();
  }

  void _onDeck() { if (mounted) setState(() {}); }
  void _set(VoidCallback f) => setState(f);
  void _grew() => barsGone.value = 1 - stage.page;
  bool _jump = false;
  double _high = 0; // of the list
  void _moved() { final now = (pixels(rows) ?? 0) > 24; if (now != low && !_jump) setState(() => low = now); }

  /// Brings the chosen channel into sight.
  void _show({bool glided = false}) => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (!mounted) return;
    final broad = _broad(context), step = broad ? Span.row : ChannelRow.step;
    final i = broad ? wide.row : channels?.indexWhere((c) => c.id == chosen?.id) ?? -1;
    if (i < 0 || i >= (channels?.length ?? 0) || !rows.hasClients) return;
    final at = rows.position, y = i * step;
    if (y >= at.pixels && y + step <= at.pixels + at.viewportDimension - barSpace(context).bottom + 4) return;
    var to = (glided && y < at.pixels ? y : broad && glided ? y + step - at.viewportDimension + 40 : y - step).clamp(0.0, at.maxScrollExtent);
    // Near the end the first row would be cut under the heading: a whole row stands there, unless the chosen one would be hidden.
    final whole = to - to % step;
    if (y + step <= whole + at.viewportDimension - barSpace(context).bottom) to = whole;
    _jump = true;
    if (glided && !calm(context)) { rows.animateTo(to, duration: glideTime, curve: glide).whenComplete(() => _jump = false); } else { rows.jumpTo(to); _jump = false; }
  });

  // ---- the search
  void _open() {
    _moveOn();
    setState(() { searching = true; low = false; });
    typing.requestFocus();
  }

  void _close() {
    _turn++;
    _wait?.cancel();
    unawaited(lib.programmes('').catchError((_) => const <Airing>[]));
    field.clear();
    typing.unfocus();
    if (mounted) setState(() { searching = looking = false; names = null; later = const []; });
    _show();
  }

  void _typed(String s) {
    final text = s.trim(), mine = ++_turn;
    _wait?.cancel();
    unawaited(lib.programmes('').catchError((_) => const <Airing>[])); // the search before this one is of no use now
    if (text.isEmpty) return setState(() { names = null; later = const []; looking = false; });
    _wait = Timer(const Duration(milliseconds: 100), () async {
      // The names are there at once; what the channels show comes after them.
      var l = const <Channel>[];
      try { l = lib.within((await lib.find(text)).channels); } catch (_) {}
      if (!mounted || mine != _turn) return;
      setState(() { names = l; asked = text; later = const []; looking = true; });
      var p = const <Airing>[];
      try { p = await lib.programmes(text); } catch (_) {}
      if (mounted && mine == _turn) setState(() { later = _region.isEmpty ? p : [for (final a in p) if (a.channel.region == _region) a]; looking = false; });
    });
  }

  Future<void> _pressed(Airing a) async {
    if (a.programme.on(lib.now)) return pick(a.channel);
    await press(a.channel, a.programme);
  }


  /// Names, guides, groups or hidden channels are others: the same place is asked for again, and nothing moves.
  Future<void> _fresh() async {
    guides.forget();
    if (group.own.isNotEmpty) {
      final g = ownOf(lib)!.ownGroups.where((g) => g.id == group.own).firstOrNull;
      if (g == null) { setState(() { group = Place(_firstGroup()); _group = channels = null; }); return _load(); }
      group = Place(g.name, own: g.id);
    }
    unawaited(places.load());
    final g = group;
    try {
      final all = await g.channels(lib);
      if (!mounted || g != group) return;
      setState(() {
        final at = channels?.elementAtOrNull(wide.row)?.id;
        _group = all; _sift();
        if (channels?.indexWhere((c) => c.id == at) case final i? when i >= 0) wide.row = i;
      });
    } catch (_) {}
  }

  /// The services are others: their groups, their channels, and no picture from one that is switched off.
  Future<void> _others() async {
    bool off(Channel? c) => int.tryParse(c?.id.split(':').first ?? '') is int && !lib.services.any((s) => s.on && c!.id.startsWith('${s.id}:'));
    if (off(chosen)) {
      if (deck.playing?.live == true && !deck.kept) deck.close();
      _hid = null; chosen = _want = null; trouble = '';
    }
    if (off(_before)) _before = null;
    final g = group;
    if (g.own.isEmpty && g != Place.recent) {
      // A group that the other service has too stays open.
      final there = {...lib.groups('live')};
      if (g.inside != null || ![g.whole.isEmpty ? g.name : g.whole, ...g.from].any(there.contains)) group = Place(_firstGroup());
    }
    await _fresh();
    if (!mounted) return;
    if (searching) _typed(field.text);
    if (chosen == null && _seen) _again();
  }

  Future<void> _hide(Channel c) async {
    setState(() { _hidAt = math.max(0, channels?.indexWhere((x) => x.id == c.id) ?? 0); _hid = c; });
    if (!await did(context, ownOf(lib)!.hide([c.id], true)) && mounted) setState(() => _hid = null);
  }
  void _undo(Channel c) { setState(() => _hid = null); did(context, ownOf(lib)!.hide([c.id], false)); }
  void _moveOn() { if (_hid != null) setState(() { _hid = null; _sift(); }); }

  /// The guide and the times of a channel, beside its picture: that is how one sees whether they fit.
  Future<void> _page(Channel c, bool times) async {
    if (deck.playing?.channel?.id != c.id) await _play(c);
    if (!mounted) return;
    deck.kept = true;
    await Navigator.of(context, rootNavigator: true).push(MaterialPageRoute<void>(builder: (_) => ChannelPage(c, times: times)));
    deck.kept = false;
    if (mounted) _again();
  }

  Future<void> _load({bool first = false}) async {
    final g = group;
    var all = const <Channel>[];
    try { all = await g.channels(lib); } catch (_) {}
    if (!mounted || g != group) return;
    setState(() { _group = all; low = false; _sift(); });
    _show();
    if (first) {
      var last = const <Channel>[];
      if (lib case final LiveLibrary l) { try { last = await l.recent(); } catch (_) {} }
      if (!mounted) return;
      if (last.firstOrNull ?? lib.onNow.firstOrNull ?? all.firstOrNull case final c? when chosen == null) { _before = last.elementAtOrNull(1); _play(c); }
    }
  }

  /// Leaves what is in the chosen language, and puts the highlight on what plays.
  void _sift() {
    var l = _group == null ? null : lib.within(_group!);
    if (_hid case final h? when l != null) { l = [for (final c in l) if (c.id != h.id) c]; l.insert(math.min(_hidAt, l.length), h); }
    channels = l;
    if (l?.where((c) => c.id == chosen?.id).firstOrNull case final c?) chosen = c; // it may have another name now
    wide.row = math.max(0, l?.indexWhere((c) => c.id == chosen?.id) ?? 0);
  }

  /// Not after the sleep timer: then it waits for a press, or for coming back to this page.
  void _again() {
    if (chosen == null && channels?.firstOrNull != null && !PlayerScreen.slept && !deck.kept) { _play(channels!.first); return; }
    if (chosen case final c? when !PlayerScreen.slept && !deck.kept && deck.playing?.channel?.id != c.id) _play(c);
  }

  Future<void> _play(Channel c) async {
    if (_want?.id == c.id) return;
    PlayerScreen.slept = false;
    _moveOn();
    if (chosen != null && chosen!.id != c.id) _before = chosen;
    setState(() {
      chosen = _want = c; trouble = '';
      final i = channels?.indexWhere((x) => x.id == c.id) ?? -1;
      if (i >= 0) wide.row = i;
    });
    if (!searching) _show(glided: true);
    try {
      final s = await lib.open(channel: c);
      Engine.untouched = lib.choice('untouched', 'Off') == 'On';
      if (mounted && _seen && identical(_want, c)) { deck.play(s); if (_whole) { _whole = false; unawaited(fill()); } }
    } catch (e) {
      // The library and the core answer in plain words; anything else is a fault of the app.
      if (mounted && identical(_want, c)) { if (deck.playing?.live == true) deck.close(); setState(() => trouble = switch (e) { String() => e, StateError() => e.message, _ => 'It could not be opened.' }); }
    } finally {
      if (identical(_want, c)) _want = null;
    }
  }

  /// The buttons of a headset go through the list.
  late final _hands = Hands(step: (by) {
    final l = channels, i = l?.indexWhere((c) => c.id == chosen?.id) ?? -1;
    if (!_seen || i < 0 || deck.playing?.live != true) return false;
    _play(l![(i + by) % l.length]);
    return true;
  });

  /// The first press shows a channel in the small picture, the second one fills the screen.
  void pick(Channel c) => chosen?.id == c.id && deck.playing?.channel?.id == c.id ? fill() : _play(c);

  /// The picture on the page grows to the whole screen. Something from the archive is another picture: it fades in.
  Future<void> fill([Playing? replay]) async {
    final s = replay ?? deck.playing, e = deck.engine;
    if (s == null || deck.kept || e?.failure != null && replay == null) return;
    deck.kept = true;
    typing.unfocus();
    stage..picture = e?.size ?? const Size(16, 9)..fit = switch (e?.fit) { Fit.fill => BoxFit.cover, Fit.stretch => BoxFit.fill, _ => BoxFit.contain }..window = MediaQuery.sizeOf(context);
    await Navigator.of(context, rootNavigator: true).push(StageRoute(stage, replay == null ? PlayerScreen(s, playing: e) : PlayerScreen(s), still: replay != null || calm(context)));
    deck.kept = false;
    if (!mounted) return;
    final now = deck.playing;
    if (now != null && now.live && now.channel != null) { setState(() { chosen = now.channel; _sift(); }); _show(); } else { _again(); }
  }

  Future<void> press(Channel c, Programme p) async {
    if (p.on(lib.now)) return pick(c);
    if (canReplay(lib, c, p)) {
      await _replay(c, p);
    } else if (p.start.isAfter(lib.now)) {
      if (mayTape(c)) return _more(c, p, null);
      final on = !plans.reminded(c, p);
      plans.remind(c, p, on);
      say(context, on ? 'You will be reminded' : 'No reminder');
    }
  }

  Future<void> _replay(Channel c, Programme p) async {
    try { final s = await (lib as Replays).replay(c, p); if (mounted) await fill(s); }
    catch (e) { if (mounted) say(context, switch (e) { String() => e, StateError() => e.message, _ => 'It could not be opened.' }); }
  }

  Future<void> _more(Channel c, Programme? p, Offset? at) => more(context, lib, c, programme: p, guides: guides, at: at, watch: () => pick(c), replay: (p) => _replay(c, p), earlier: () => _earlier(c), several: () => _several(c),
    hide: () => _hide(c), page: (times) => _page(c, times));
  void _earlier(Channel c) => _broad(context) ? _past(c) : _programmes(c);

  /// The app begins with the channel that was watched last, on the whole screen. Only once: coming back to Live TV later does not.
  bool _whole = false;
  Future<void> _lastOne() async {
    try {
      final c = (await (lib as LiveLibrary).recent()).firstOrNull;
      if (c == null || !mounted || !_seen) return;
      // The page opens a channel by itself at the same time. Whichever is there first takes the whole screen.
      if (deck.playing?.live == true && _want == null) return await fill();
      _whole = true;
      await _play(c);
    } catch (_) { /* then the channels are there */ }
  }

  /// Two or four channels take the whole screen, and the connections with it.
  Future<void> _several(Channel c, {List<Channel> rest = const [], OwnGroup? kept}) async {
    deck.kept = true;
    deck.close();
    final full = await Navigator.of(context, rootNavigator: true).push(PageRouteBuilder<Channel>(pageBuilder: (_, _, _) => MultiScreen(c, rest: rest, kept: kept), transitionDuration: const Duration(milliseconds: 220), transitionsBuilder: (_, a, _, child) => FadeTransition(opacity: a, child: child)));
    deck.kept = false;
    if (!mounted) return;
    if (full == null) return _again();
    await _play(full);
    if (mounted) await fill();
  }

  /// What was kept opens as it was, as far as the service allows.
  Future<void> _view(Place p) async {
    try {
      final l = await p.channels(lib), g = ownOf(lib)!.ownGroups.firstWhere((g) => g.id == p.own);
      if (!mounted) return;
      if (l.isEmpty) return say(context, 'Its channels are gone.');
      await _several(l.first, rest: l.sublist(1), kept: g);
    } catch (_) { if (mounted) say(context, 'It could not be opened.'); }
  }

  /// A group opens what is inside it, or shows its channels. Says whether it was chosen.
  bool _take(Place p) {
    if (p.door) { _door(p); return true; }
    if (p.view) { unawaited(_view(p)); return true; }
    if (places.opens(p)) { places.turn(p); return false; }
    if (p != group) { _moveOn(); setState(() { group = p; _group = channels = null; }); _load(); }
    return true;
  }

  Future<void> _door(Place p) async {
    var id = '';
    if (p == Place.hidden && hiddenLocked(lib) && !await askPin(context) || !mounted) return;
    if (p == Place.newGroup) { id = await newGroup(context, lib, const []) ?? ''; if (id.isEmpty || !mounted) return; }
    _push(p == Place.recordings ? const RecordingsScreen() : p == Place.sport ? const MatchesScreen() : p == Place.hidden ? const HiddenScreen() : _wideGroups ? OwnGroupsScreen(open: id) : OwnGroupScreen(id));
  }
  bool get _wideGroups => MediaQuery.sizeOf(context).width >= 1000;
  void _push(Widget page) => Navigator.of(context, rootNavigator: true).push(MaterialPageRoute<void>(builder: (_) => page));

  /// A group of one's own that is held opens what can be done with it.
  void _held(Place p) { if (p.own.isNotEmpty) _push(_wideGroups ? OwnGroupsScreen(open: p.own) : OwnGroupScreen(p.own)); }

  void _groups() {
    places..reveal(group)..load();
    if (_broad(context)) return _level(wide.level == 0 ? 1 : 0);
    panel<void>(context, label: 'Groups', left: MediaQuery.sizeOf(context).width > MediaQuery.sizeOf(context).height, build: (context) => Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Padding(padding: const EdgeInsets.fromLTRB(18, 6, 14, 10), child: SizedBox(height: 44, child: Row(children: [
        Expanded(child: Semantics(header: true, child: Text('Groups', style: type(20, 700)))),
        if (ownOf(lib)?.ownGroups.isNotEmpty ?? false) Round('order', 'Your groups', () { Navigator.pop(context); _push(const OwnGroupsScreen()); }, inner: 20),
      ]))),
      Flexible(child: PlaceList(places, chosen: group, hold: (p) { if (p.own.isNotEmpty) Navigator.pop(context); _held(p); }, onTap: (p) { if (places.opens(p)) { places.turn(p); } else { Navigator.pop(context); _take(p); } })),
    ]));
  }

  void _programmes(Channel c) => panel<void>(context, label: 'Guide of ${c.name}', build: (context) => Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    Padding(padding: const EdgeInsets.fromLTRB(16, 6, 16, 10), child: Semantics(header: true, child: Text(c.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(20, 700)))),
    Flexible(child: SizedBox(height: 440, child: ListenableBuilder(listenable: recorders, builder: (_, _) => DayList(c, guides, onPress: (p) { if (p.end.isBefore(lib.now) || p.on(lib.now)) Navigator.pop(context); press(c, p); }, onMore: (p) => _more(c, p, null))))),
  ]));

  // ---- parts
  Widget _heart(Channel c) { final on = lib.saved(c.id); return Round(on ? 'heart_full' : 'heart', on ? 'Remove from favourites' : 'Add to favourites', () => setState(() => lib.save(c.id, !on)), inner: 22, color: _none); }
  static const _none = Color(0x00000000);
  bool get _touch => defaultTargetPlatform == TargetPlatform.iOS || defaultTargetPlatform == TargetPlatform.android;

  /// The group, the order and the search; or the field to search in.
  Widget _head(double size) => Row(children: [
    if (widget.events case final back?) Padding(padding: const EdgeInsets.only(right: 10), child: Round('back', 'Live events', back)),
    Expanded(child: Align(alignment: Alignment.centerLeft, child: Press(
      label: '${group.name}, choose a group', onTap: _groups,
      child: SizedBox(height: 44, child: Row(mainAxisSize: MainAxisSize.min, children: [Flexible(child: group.name.length < 15 ? FittedBox(fit: BoxFit.scaleDown, alignment: Alignment.centerLeft, child: Text(group.name, maxLines: 1, style: type(size, 700))) : Text(group.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(size, 700))), const SizedBox(width: 8), Ic('down', size: size)]))))),
    Round('order', lib.byName ? 'Order: by name' : 'Order: by number', () { lib.byName = !lib.byName; say(context, lib.byName ? 'By name' : 'By number'); }, inner: 22, color: _none),
    Round('search', 'Search channels and programmes', _open, inner: 22, color: _none),
  ]);

  Widget _field() => Container(
    height: 50, padding: const EdgeInsets.only(left: 16, right: 3), decoration: BoxDecoration(color: const Color(0x24FFFFFF), borderRadius: BorderRadius.circular(25)),
    child: Row(children: [
      const Ic('search', size: 20), const SizedBox(width: 10),
      Expanded(child: TextField(
        controller: field, focusNode: typing, autocorrect: false, textInputAction: TextInputAction.search, onChanged: _typed, onEditingComplete: () { if (_touch) typing.unfocus(); }, cursorColor: Hue.lilac, style: type(17, 600),
        onSubmitted: (_) { if (names?.firstOrNull case final c?) { pick(c); } else if (later.firstOrNull case final a?) { _pressed(a); } },
        decoration: InputDecoration.collapsed(hintStyle: type(17, 500, Hue.soft), hintMaxLines: 1, hintText: 'Channel or programme'))),
      Round('remove', 'Clear', () { if (field.text.isEmpty) return _close(); field.clear(); _typed(''); typing.requestFocus(); }, inner: 20, color: _none),
    ]));

  Widget _channel(Channel c) => c.id == _hid?.id ? GoneRow(c, () => _undo(c)) : ChannelRow(c, guides, on: c.id == chosen?.id, numbered: !lib.byName, onTap: () => pick(c), hold: () => _more(c, null, null));

  String get _nothing => _region.isNotEmpty && (_group?.isNotEmpty ?? false) ? 'No $_region channels here.' : group.name.startsWith('Fav') ? 'Press the heart of a channel to keep it here.' : 'This group has no channels.';

  Widget _list(EdgeInsets padding) {
    if (searching && names != null) return _found(padding);
    final all = channels;
    if (all == null) return const SizedBox.shrink();
    if (all.isEmpty) return Padding(padding: padding + const EdgeInsets.all(12), child: Text(_nothing, style: type(16, 500, Hue.soft)));
    final list = ListView.builder(key: ValueKey((group, lib.byName)), controller: rows, padding: padding, itemExtent: ChannelRow.step, itemCount: all.length, itemBuilder: (_, i) => Align(alignment: Alignment.topCenter, child: _channel(all[i])));
    // What is on takes more room once its programmes are known: the chosen channel stays in sight, until somebody scrolls.
    return NotificationListener<ScrollMetricsNotification>(onNotification: (n) {
      final high = n.metrics.viewportDimension, less = high < _high;
      _high = high;
      if (less && !low && !searching) _show();
      return false;
    }, child: list);
  }

  /// Channels of that name first, then what is on now or later with it in the title.
  Widget _found(EdgeInsets padding) {
    final l = names!, day = lib.now;
    if (l.isEmpty && later.isEmpty && !looking) return Padding(padding: padding + const EdgeInsets.all(12), child: Semantics(liveRegion: true, child: Text('Nothing is called “$asked”.', style: type(16, 500, Hue.soft, 23))));
    final programmes = looking ? [for (var i = 0; i < 2; i++) const _Bone()] : [for (final a in later) AiringRow(a, day, onTap: () => _pressed(a), hold: () => _more(a.channel, a.programme, null), set: dotOf(a.channel, a.programme) != null)];
    return ListView(padding: padding, keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag, children: [for (final w in [for (final c in l) _channel(c), ...programmes]) SizedBox(height: ChannelRow.step, child: Align(alignment: Alignment.topCenter, child: w))]);
  }

  /// What is on, and what comes next. [short] keeps one line of it.
  Widget _info(double size, {int lines = 1, bool next = false, bool short = false, bool day = true, double line = 200}) => chosen == null ? const SizedBox.shrink() : Guided(chosen!, guides, builder: (context, g) {
    final c = chosen!, i = (g ?? const <Programme>[]).indexWhere((p) => p.on(lib.now)), now = i < 0 ? null : g![i], big = size > 25;
    final name = Text(short && now != null ? now.name : c.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: short ? type(17, 700) : type(15, 600, Hue.soft));
    return Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      SizedBox(height: 44, child: Row(children: [
        MarkOf(c, size: 30), const SizedBox(width: 10), if (big) Flexible(child: name) else Expanded(child: name), const SizedBox(width: 10),
        _heart(c), if (day) Round('calendar', 'Programmes of this channel', () => _programmes(c), inner: 22, color: _none),
        if (taping(context, c) case final t?) Round('record', t.stop == null ? 'Is being recorded' : 'Stop recording', t.stop ?? () {}, inner: 22, color: _none, ink: Hue.bad),
        if (!short) Round('more', 'More', () => _more(c, null, null), inner: 22, color: _none),
      ])),
      if (!short) ...[
        SizedBox(height: size * .12),
        Semantics(header: true, child: Text(now?.name ?? c.name, maxLines: lines, overflow: TextOverflow.ellipsis, style: type(size, 700, const Color(0xFFFFFFFF), (size * 1.18).roundToDouble(), size * -.01))),
        SizedBox(height: size * .36),
        if (now != null) Row(children: [
          Text(clock(now.start), style: type(14, 600, Hue.soft)), const SizedBox(width: 12), Flexible(child: ConstrainedBox(constraints: BoxConstraints(maxWidth: line), child: Far(now.part(lib.now), height: 4))), const SizedBox(width: 12),
          Text(clock(now.end), style: type(14, 600, Hue.soft)), const SizedBox(width: 12), Text('${spell(now.end.difference(lib.now).inMinutes + 1)} left', maxLines: 1, style: type(14, 500, Hue.dim)),
        ]),
        if (next && i >= 0 && i + 1 < g!.length) Padding(padding: const EdgeInsets.only(top: 16), child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          for (final p in g.skip(i + 1).take(3)) Flexible(child: Padding(padding: const EdgeInsets.only(right: 24), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Text(clock(p.start), style: type(13, 600, Hue.lilac, 17)), Text(p.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 600, const Color(0xFFFFFFFF), 20))]))),
        ])),
      ],
    ]);
  });

  /// How much of the picture's lower end is too dark or under words: subtitles go above it.
  double _under(Room room, Size s, Rect home, Melt melt, EdgeInsets safe) {
    final words = switch (room) {
      Room.phone when s.width > s.height => home.bottom - (s.height - 12 - safe.bottom - (_tall(s) ? 162 : 109)),
      Room.phone => 10.0, Room.upright => 60.0, _ => searching || wide.level == 2 ? 8.0 : (wide.level == 0 ? 34 : 86) * Sizes.of(context).k,
    };
    return [words, home.height * melt.bottom * .6].reduce((a, b) => a > b ? a : b).clamp(0, home.height * .6);
  }

  /// A phone on its side has room for what comes next.
  bool _tall(Size s) => s.height > 350;

  /// Where the picture stands on the page.
  (Rect, Melt) _home(Room room, Size s, EdgeInsets safe) {
    // On whole dots, or a line would show at the edge.
    Rect right(double w, double h) { final k = w * 9 / 16 > h ? h / (w * 9 / 16) : 1.0, x = (s.width - w * k).roundToDouble(); return Rect.fromLTRB(x, 0, s.width, ((s.width - x) * 9 / 16).roundToDouble()); }
    switch (room) {
      case Room.phone when s.width > s.height: return (right(s.width * .664, s.height * .82), const Melt(left: .34, bottom: .42));
      case Room.phone when searching: final w = (s.width * .554).roundToDouble(); return (Rect.fromLTWH(s.width - w, safe.top, w, w * 9 / 16), const Melt(left: .34, top: .1, bottom: .3));
      // Broad and low, such as an iPhone Duo that is closed: a lower picture at the right, or hardly a channel would be in sight.
      case Room.phone when s.width > 430 && s.height < 720: final w = (s.height * .3 * 16 / 9).roundToDouble(); return (Rect.fromLTWH(s.width - w, safe.top, w, w * 9 / 16), const Melt(left: .3, top: .08, bottom: .32));
      case Room.phone || Room.upright: return (Rect.fromLTWH(0, safe.top, s.width, s.width * 9 / 16), const Melt(top: .08, bottom: .32));
      case Room.wide || Room.desk: final (w, h) = searching ? (.5, .5) : const [(.604, .56), (.667, .62), (.479, .43)][wide.level]; return (right(s.width * w, s.height * h), const Melt(left: .36, bottom: .42));
    }
  }

  @override
  Widget build(BuildContext context) {
    final room = Room.of(context), size = MediaQuery.sizeOf(context), safe = MediaQuery.paddingOf(context), still = calm(context);
    final c = chosen;
    final (home, melt) = _home(room, size, safe);
    WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted && _seen) barsAway.value = searching && !room.aside(size); });
    final page = switch (room) { Room.phone when size.width > size.height => _side(home, safe), Room.phone => _phone(home, size), Room.upright => _upright(home), _ => _broadPage(home, size, safe) };
    final level = room == Room.wide || room == Room.desk ? wide.level : 1;
    return PopScope(
      canPop: !searching && level == 1 && widget.events == null, onPopInvokedWithResult: (gone, _) { if (!gone) searching ? _close() : level != 1 ? _level(1) : widget.events!(); },
      child: Focus(canRequestFocus: false, skipTraversal: true, onKeyEvent: _key, child: ColoredBox(color: const Color(0xFF000000), child: TweenAnimationBuilder<Rect?>(
        // It glides to its new place when the search opens, but is simply there when the window changes.
        key: ValueKey((size, safe)), tween: RectTween(end: home), duration: still ? Duration.zero : glideTime, curve: glide, child: page,
        builder: (_, place, page) { stage..home = place!..window = size; return ListenableBuilder(listenable: stage, child: page, builder: (_, page) => Stack(clipBehavior: Clip.none, children: [
          Positioned.fromRect(rect: stage.place, child: StagePicture(
            channel: c, melt: melt, under: _under(room, size, home, melt, safe), edges: stage.page, trouble: trouble.isEmpty ? null : trouble, onAgain: () { if (c != null) { deck.close(); _play(c); } },
            label: c == null ? '' : '${c.name}, full screen', onTap: c != null && deck.playing?.channel?.id == c.id ? fill : null)),
          Positioned.fill(child: IgnorePointer(ignoring: stage.page < 1, child: Opacity(opacity: stage.page, child: Stack(children: [
            if (c != null) Positioned.fill(child: Glow(Color.lerp(Color(c.color), Hue.purple, .35)!, Offset(place.center.dx, place.bottom), Size(place.width * .95, place.height * 1.15))),
            Positioned.fill(child: page!),
            if (wide.typed.isNotEmpty) Positioned(top: 28 + safe.top, left: 0, right: 0, child: Center(child: _Number(wide.typed, wide.found))),
          ])))),
        ])); }))));
  }

  Widget _sized(Widget child) => calm(context) ? child : AnimatedSize(duration: glideTime, curve: glide, alignment: Alignment.topCenter, child: child);

  Widget _phone(Rect home, Size size) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    AnimatedContainer(duration: calm(context) ? Duration.zero : glideTime, curve: glide, height: searching ? home.bottom + 2 : home.bottom - 8, alignment: Alignment.topLeft, child: !searching || chosen == null ? null : Padding(padding: EdgeInsets.fromLTRB(20, home.top + 10, home.width * .9, 0), child: Guided(chosen!, guides, builder: (_, g) {
      final now = g?.where((p) => p.on(lib.now)).firstOrNull;
      return Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(chosen!.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(13, 600, Hue.soft)), const SizedBox(height: 2),
        Text(now?.name ?? '', maxLines: 2, overflow: TextOverflow.ellipsis, style: type(16, 700, const Color(0xFFFFFFFF), 21)), if (now != null) ...[const SizedBox(height: 10), Far(now.part(lib.now), height: 4)],
      ]);
    }))),
    if (searching) ...[Padding(padding: const EdgeInsets.symmetric(horizontal: 12), child: _field()), if (lib.regions.isNotEmpty) const SizedBox(height: 10), const RegionChips(pad: EdgeInsets.symmetric(horizontal: 20))]
    else ...[
      Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: _sized(_info(24, short: low, next: size.height > 720))),
      SizedBox(height: low ? 0 : 12), const RegionChips(pad: EdgeInsets.symmetric(horizontal: 20), after: 4), Padding(padding: const EdgeInsets.only(left: 20, right: 8), child: _head(22)),
    ],
    const SizedBox(height: 6),
    Expanded(child: _list(EdgeInsets.fromLTRB(10, 0, 10, searching ? 16 : barSpace(context).bottom))),
  ]);

  /// A phone on its side: the list at the left, what is on at the right.
  Widget _side(Rect home, EdgeInsets safe) {
    final left = barSpace(context).left;
    return Stack(children: [
      Positioned(left: left, top: 8, bottom: 0, width: home.left + home.width * .06 - left + 30, child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Padding(padding: const EdgeInsets.only(left: 10), child: searching ? _field() : _head(22)), const SizedBox(height: 4), const RegionChips(pad: EdgeInsets.only(left: 10), after: 6), Expanded(child: _list(EdgeInsets.only(bottom: 12 + safe.bottom))),
      ])),
      Positioned(left: home.left + home.width * .06 + 54, right: 20 + safe.right, bottom: 12 + safe.bottom, child: _info(26, next: _tall(MediaQuery.sizeOf(context)))),
    ]);
  }

  Widget _upright(Rect home) => Padding(padding: EdgeInsets.only(top: home.bottom - 56), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    Padding(padding: const EdgeInsets.symmetric(horizontal: 36), child: _info(38, day: false, line: 300)), const SizedBox(height: 24),
    Expanded(child: Row(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [Padding(padding: const EdgeInsets.only(left: 36), child: searching ? _field() : _head(26)), const SizedBox(height: 10), ClipRect(child: const RegionChips(pad: EdgeInsets.only(left: 36), after: 10)), Expanded(child: _list(EdgeInsets.fromLTRB(26, 0, 0, barSpace(context).bottom)))])),
      const SizedBox(width: 24),
      Expanded(child: Padding(padding: const EdgeInsets.only(right: 26, top: 54), child: _day(barSpace(context).bottom))),
    ])),
  ]));

  Widget _day(double bottom) => chosen == null ? const SizedBox.shrink() : DayList(chosen!, guides, bottom: bottom, onPress: (p) => press(chosen!, p), onMore: (p) => _more(chosen!, p, null));
}

/// The place of something that is still being looked for.
class _Bone extends StatelessWidget {
  const _Bone();
  @override
  Widget build(BuildContext context) => Padding(padding: const EdgeInsets.symmetric(horizontal: 10), child: SizedBox(height: ChannelRow.high, child: Row(children: [
    Container(width: 46, height: 46, decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(11))), const SizedBox(width: 14),
    Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.start, spacing: 8, children: [for (final w in const [168.0, 96.0]) Container(width: w, height: 11, decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(6)))]),
  ])));
}
