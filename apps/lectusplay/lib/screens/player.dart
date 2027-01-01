import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' show PointerDeviceKind;

import 'package:file_picker/file_picker.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/gestures.dart' show PointerScrollEvent;
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../apple_way.dart';
import '../engine.dart';
import '../engines/apple.dart';
import '../go.dart';
import '../live_data.dart' show LiveLibrary;
import '../look.dart';
import '../parts.dart';
import '../room_play.dart';
import '../screens_out.dart' show Screens;
import '../skip.dart';
import '../subtitles.dart';
import '../suit.dart';
import '../thing.dart';
import '../timeline.dart';
import '../together.dart';
import '../version_pick.dart';
import 'devices.dart' show homeOf;
import 'play_on.dart';
import 'player_head.dart';
import 'player_line.dart';
import 'player_panel.dart';
import 'player_strip.dart';
import 'remote_now.dart' show openRemote;
import 'watch_together.dart';
import 'taping.dart';
import 'zap.dart';
import 'live_groups.dart' show channelsIn;

part 'player_room.dart';
part 'player_more.dart';
part 'player_picture.dart';

const _clear = Color(0x00000000), _white = Color(0xFFFFFFFF), _point = Color(0x24FFFFFF);

class PlayerScreen extends StatefulWidget {
  const PlayerScreen(this.what, {this.playing, this.ask = false, super.key});
  final Playing what;

  /// Already plays [what] on the page below. The player then neither opens nor closes it.
  final Engine? playing;

  /// It was watched before: asks whether to continue or to begin again. Without an answer it continues.
  final bool ask;

  /// A file from this device: its name and what is in it; null when nobody chose one. The tests put something else in its place.
  static Future<(String, List<int>)?> Function() pickFile = _pick;
  static Future<(String, List<int>)?> _pick() async {
    // Phones know no kind of file for subtitles, so there everything can be chosen.
    final open = defaultTargetPlatform == TargetPlatform.android || defaultTargetPlatform == TargetPlatform.iOS;
    final f = await FilePicker.pickFile(dialogTitle: 'Subtitles', type: open ? FileType.any : FileType.custom, allowedExtensions: open ? null : const ['srt', 'vtt', 'ass', 'ssa', 'sub', 'txt']);
    return f == null ? null : (f.name, await f.readAsBytes());
  }


  /// Stops whatever plays after a while; null: never. The phone remote may set it too.
  /// The sleep timer ended a channel: Live TV does not start it again below.
  static bool slept = false;
  static void sleep(Duration? after) { _PlayerScreenState.sleepAt = after == null ? null : DateTime.now().add(after); _PlayerScreenState.sleepFor = after?.inMinutes ?? 0; }
  @override
  State<PlayerScreen> createState() => _PlayerScreenState();
}

class _News extends ChangeNotifier { void stir() => notifyListeners(); }

class _PlayerScreenState extends State<PlayerScreen> with SingleTickerProviderStateMixin {
  static const speeds = [.5, .75, 1.0, 1.25, 1.5, 1.75, 2.0];

  /// Outlives an episode, and the player itself.
  static DateTime? sleepAt;
  static int sleepFor = 0;

  late final Library lib;
  late Playing playing = widget.what;
  late Version? version = _versionOf(playing);
  Engine get e => deck.engine ?? _last;
  late Engine _last;
  final keys = FocusNode();
  final news = _News();
  late final AppLifecycleListener _life;
  late final _answer = AnimationController(vsync: this, duration: const Duration(seconds: 6))..addStatusListener((s) { if (s == AnimationStatus.completed) _continue(); });

  Duration at = Duration.zero, length = Duration.zero;
  Duration? landing;
  bool shown = true, held = false, strip = false, similar = false, full = false, left = false, closed = false, finished = false, side = false, asking = false, coming = false;
  Episode? before, next;
  Episode? episode;
  Item? item;
  List<Programme> guide = const [];
  String? group;
  double _loud = 1;
  String _noted = '';
  Timer? _hide, _clock, _tap, _markOff, _gather;
  int _tapSide = 0, _ticks = 0;
  bool _wasShown = true;
  ({String icon, String text, double x})? mark;
  bool _phone = false, _turned = false;

  // ---- other people and other screens (player_room.dart): the room this player is in, what somebody did a moment ago
  String? _inRoom;
  String _saidNow = '';
  int _seenSaid = 0;
  Timer? _saidOff;
  Rooms? _ears;
  Screens? _list;
  bool _outside = false, _fetching = false;

  /// It went to another screen: from then on Home writes down where it is.
  bool _quiet = false;
  late final _along = RoomPlay(roomsOf(lib), engine: () => e, ready: () => deck.ready && !_fetching && _together);

  // ---- one suggestion at a time, top right
  List<Part>? _parts;
  Skip? _tip;
  bool _nextTip = false, _refused = false, _ending = false;
  double _tipFor = 0;

  // ---- a channel: how far behind it is wanted, the number that is typed, and the one before
  Duration? _aim;
  bool _aimed = false;
  Timer? _wind, _number;
  String _typed = '';
  Channel? _lastOne;

  // ---- the size of the picture (player_picture.dart)
  Suit suit = Suit();

  /// The height that plays now, 0 for the film as it is; whether another one is being asked for; and whether nothing was seen since it was opened or wound.
  int _made = 0;
  bool _changing = false, _unseen = true;

  /// The sound and the subtitles that were on, by name, when only the size of the picture changes.
  (String?, String?)? _tracks;

  // ---- moving along the line: the pointer is on it, and keys show the place for a moment
  bool _aims = false;

  /// What the line gave when the picture last stopped; 0 when it never did.
  int _tight = 0;
  Timer? _shows;
  bool get _jumping => _shows?.isActive ?? false;

  bool get touch => defaultTargetPlatform == TargetPlatform.iOS || defaultTargetPlatform == TargetPlatform.android;
  bool get _every => lib.choice('everyepisode', 'On') == 'On';
  bool get _itself => lib.choice('autonext', 'On') == 'On';

  /// From Settings, Player: how far a jump goes, and the languages that are taken when a film has several.
  int get _far => int.tryParse(lib.choice('keys.jump', '10')) ?? 10;
  bool _asked = false;
  void _wished() {
    if (_asked || playing.live || e.sounds.isEmpty) return;
    _asked = true;
    Track? of(List<Track> l, String key) => switch (Online.languages[lib.choice(key, '')]) { final n? => l.where((t) => t.name.startsWith(n)).firstOrNull, _ => null };
    final had = _tracks;
    _tracks = null;
    scheduleMicrotask(() {
      if (left) return;
      if (had case (final sound, final words)?) {
        if (e.sounds.where((t) => t.name == sound).firstOrNull case final t? when t.id != e.sound?.id) e.chooseSound(t);
        final t = e.subtitles.where((t) => t.name == words).firstOrNull;
        if (t?.id != e.subtitle?.id) e.chooseSubtitle(t);
        return;
      }
      if (of(e.sounds, 'audiolang') case final t? when t.id != e.sound?.id) e.chooseSound(t);
      if (of(e.subtitles, 'sublang') case final t? when t.id != e.subtitle?.id) e.chooseSubtitle(t);
    });
  }

  /// What marks are kept under; '' when it is no show.
  String get _show => playing.episode == null ? '' : playing.item?.id ?? '';

  @override
  void initState() {
    super.initState();
    lib = LibraryOf.read(context);
    Engine.look.value = WordsLook(size: lib.choice('subtitles', 'Medium'), color: lib.choice('subcolor', 'White'), back: lib.choice('subback', 'Outline'), place: lib.choice('subplace', 'Low'));
    Engine.look.addListener(news.stir);
    Engine.untouched = lib.choice('untouched', 'Off') == 'On';
    if (widget.playing case final lent?) deck.adopt(lent, playing);
    if (!deck.has(playing)) { asking = widget.ask && !playing.live && playing.from > Duration.zero; deck.play(playing, still: asking); } else { playing = deck.playing!; }
    _last = deck.engine!..addListener(_onEngine);
    final delay = Duration(milliseconds: int.tryParse(lib.choice('sounddelay', '')) ?? 0), shape = Fit.of(lib.choice('shape', 'Fit')), mine = _last;
    // Later, as others listen to it who are being built now.
    scheduleMicrotask(() { if (left) return; if (mine.fit != shape) mine.fit = shape; if (mine.soundDelay != delay) mine.soundDelay = delay; });
    deck.addListener(_onDeck);
    _recorders.addListener(_onPlans);
    _clock = Timer.periodic(const Duration(milliseconds: 250), (_) => _tick());
    _life = AppLifecycleListener(onPause: () { _tellWatched(); if (!e.floating && e.elsewhere.isEmpty) e.pause(); }, onHide: () { if (kIsWeb) _tellWatched(); });
    _beginOthers();
    if (_together) asking = false;
    if (asking) _answer.forward();
    _begin();
    wake();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_turned) return;
    _turned = true;
    _phone = touch && Room.of(context) == Room.phone;
    if (touch) SystemChrome.setEnabledSystemUIMode(SystemUiMode.immersiveSticky);
    if (_phone) SystemChrome.setPreferredOrientations([DeviceOrientation.landscapeLeft, DeviceOrientation.landscapeRight]);
  }

  @override
  void dispose() {
    _leave();
    _last.removeListener(_onEngine);
    deck.removeListener(_onDeck);
    _recorders.removeListener(_onPlans);
    Engine.look.removeListener(news.stir);
    for (final t in [_hide, _clock, _tap, _markOff, _gather, _wind, _number, _shows]) { t?.cancel(); }
    _answer.dispose();
    _life.dispose();
    keys.dispose();
    news.dispose();
    super.dispose();
  }

  void _leave() {
    if (left) return;
    left = true;
    _tellWatched();
    _endOthers();
    if (full) Engine.fullScreen?.call(false);
    if (touch) SystemChrome.setEnabledSystemUIMode(SystemUiMode.edgeToEdge);
    if (_phone) SystemChrome.setPreferredOrientations([]);
    if (widget.playing == null && (!playing.live || !deck.kept)) { closed = true; deck.close(playing); }
  }

  Version? _versionOf(Playing p) {
    final all = p.item?.versions ?? const <Version>[];
    return all.where((v) => v.id == p.version?.id).firstOrNull ?? all.where((v) => p.note.endsWith(v.name)).firstOrNull ?? all.firstOrNull;
  }

  // ---- what is playing
  void _begin() {
    final p = playing, i = p.item, ep = p.episode;
    at = p.from; length = Duration.zero; landing = null; finished = false; _unseen = true; _tracks = null; before = next = null; guide = const []; _parts = null;
    _wind?.cancel(); _aim = null; _aimed = false;
    _tip = null; _nextTip = _refused = _ending = false; _tipFor = 0; _asked = widget.playing != null && identical(p, widget.playing);
    if (item?.id != i?.id) item = i;
    if (episode?.season != ep?.season || episode?.number != ep?.number) episode = ep;
    void set(VoidCallback f) { if (mounted && p == playing) setState(f); }
    coming = true;
    void done() => set(() => coming = false);
    if (p.live && p.channel != null) {
      lib.guide(p.channel!).then((g) => set(() { guide = g; coming = false; }), onError: (_) => done());
    } else if (i != null && ep != null) {
      _around(i, ep).then((_) => done(), onError: (_) => done());
    } else if (i != null && (i.plot.isEmpty || i.minutes == null)) {
      // From a row such as "Continue" only the name and the poster are known.
      lib.item(i.id).then((full) => set(() { item = full; coming = false; _parts = null; }), onError: (_) => done());
    } else { coming = false; }
  }

  /// The episode with all that is known of it, and the ones beside it.
  Future<void> _around(Item show, Episode ep) async {
    final p = playing, all = await lib.episodes(show, ep.season), i = all.indexWhere((x) => x.number == ep.number);
    if (!mounted || p != playing) return;
    if (i >= 0) setState(() { episode = all[i]; _parts = null; if (i > 0) before = all[i - 1]; if (i + 1 < all.length) next = all[i + 1]; });
    if (i == 0 && ep.season > 1) { final l = await lib.episodes(show, ep.season - 1); if (mounted && p == playing) setState(() => before = l.lastOrNull); }
    if (i == all.length - 1) {
      final seasons = show.seasons > 0 ? show.seasons : (await lib.item(show.id)).seasons;
      final l = ep.season < seasons ? await lib.episodes(show, ep.season + 1) : const <Episode>[];
      if (mounted && p == playing) setState(() => next = l.firstOrNull);
    }
  }

  void _start(Playing s) {
    if (!mounted || left) return;
    setState(() { playing = s; _begin(); });
    deck.play(s);
    wake();
  }

  Playing _from(Playing s, Duration from) => Playing(s.url, title: s.title, note: s.note, live: s.live, from: from, item: s.item, episode: s.episode, channel: s.channel, version: s.version, headers: s.headers, more: s.more);

  Future<void> _change({Item? item, Episode? episode, Channel? channel}) async {
    if (_together) return _roomChange(item: item, episode: episode, channel: channel);
    _tellWatched();
    final p = playing, show = item != null && item.id == p.item?.id, version = show ? this.version : item?.versions.firstOrNull;
    Future<Playing> open(Version? v) => lib.open(item: item, episode: episode, channel: channel, version: v);
    final s = await _ask(() async {
      try { return await open(version); } catch (_) {
        // This version may lack the episode; another one has it.
        for (final v in show ? item.versions : const <Version>[]) { if (v.id != version?.id) { try { return await open(v); } catch (_) { /* nor this one */ } } }
        rethrow;
      }
    });
    if (s == null || p != playing) return;
    final (fits, made) = await _alike(s, same: show);
    if (p != playing || !mounted) return;
    if (!show) suit = Suit();
    suit.pick(_made = made, auto: suit.auto);
    this.version = version ?? s.version;
    if (p.live && channel != null && p.channel?.id != channel.id) _lastOne = p.channel;
    if (mounted) setState(() => strip = false);
    _start(fits);
  }

  /// Another version at the same place. Without [every] it is only for this episode, and the next one comes in the version before.
  Future<void> _use(Version v, {bool every = true}) async {
    _tellWatched();
    final here = at, p = playing, was = version;
    final s = await _ask(() => lib.open(item: p.item, episode: p.episode, version: v));
    if (s == null || p != playing) return;
    final (fits, made) = await _alike(s, same: true);
    if (p != playing || !mounted) return;
    suit.pick(_made = made, auto: suit.auto);
    version = every ? v : was;
    _start(_from(fits, here));
  }

  /// Null when it can't be opened, and then it says why. What plays goes on.
  Future<Playing?> _ask(Future<Playing> Function() open) async {
    try { return await open(); } catch (e) {
      if (!mounted || left) return null;
      say(context, whyNot(e));
      if (finished) { _refused = true; _over(); }
      return null;
    }
  }

  void _to(Episode? x) { if (x != null) _change(item: playing.item, episode: x); }

  Future<void> _channel(int by) async { if (await _beside(by) case final c?) await _change(channel: c); }

  /// The one so many places further on in the group it was chosen from.
  Future<Channel?> _beside(int by) async {
    final c = playing.channel;
    if (c == null) return null;
    var all = await channelsIn(lib, group ?? (c.group.isEmpty ? null : c.group)), i = all.indexWhere((x) => x.id == c.id);
    if (i < 0) { all = await lib.channels(); i = all.indexWhere((x) => x.id == c.id); }
    return all.length > 1 ? all[(i + by) % all.length] : null;
  }

  /// The channel that was on before, here or on the page.
  Future<void> _back() async {
    var c = _lastOne;
    if (c == null) { if (lib case final LiveLibrary l) { try { c = (await l.recent()).where((x) => x.id != playing.channel?.id).firstOrNull; } catch (_) { /* then there is none */ } } }
    if (c != null && mounted && !left) await _change(channel: c);
  }

  /// The number of a channel, typed digit by digit.
  Future<void> _digit(int d) async {
    if (_typed.length > 4) return;
    _number?.cancel(); _markOff?.cancel();
    final typed = _typed += '$d';
    void show(String name) => setState(() => mark = (icon: 'live', text: name.isEmpty ? typed : '$typed  $name', x: 0));
    show('');
    _number = Timer(const Duration(milliseconds: 1300), () async {
      _typed = '';
      final c = await _numbered(typed);
      if (!mounted || left) return;
      setState(() => mark = null);
      if (c == null) { say(context, 'No channel $typed'); } else if (c.id != playing.channel?.id) { _change(channel: c); }
    });
    final c = await _numbered(typed);
    if (c != null && mounted && _typed == typed) show(c.name);
  }

  Future<Channel?> _numbered(String typed) async { try { return (await lib.channels()).where((c) => c.number == int.parse(typed)).firstOrNull; } catch (_) { return null; } }

  // ---- winding a channel back
  static const _near = Duration(seconds: 5);
  Duration get _lag { final d = _aim ?? e.late; return d < _near ? Duration.zero : d; }

  /// How far back it goes from what is sent now; nothing where the player keeps nothing.
  Duration get _room { final all = e.behind + e.late - const Duration(seconds: 2); return !playing.live || !deck.ready || all < _near ? Duration.zero : all; }
  Duration _within(Duration lag) => lag < _near ? Duration.zero : lag > _room ? _room : lag;
  static String _ago(Duration lag) => lag < _near ? 'Live' : '-${span(lag)}';

  void _windBy(int seconds) {
    if (_room == Duration.zero) return seconds < 0 ? say(context, 'This channel can’t be wound back') : null;
    final aim = _lag - Duration(seconds: seconds);
    setState(() => _aim = seconds < 0 && aim > _room ? _room : _within(aim));
    _say(seconds < 0 ? 'back$_far' : 'forward$_far', _ago(_aim!), seconds < 0 ? -.7 : .7);
    _wind?.cancel();
    _wind = Timer(const Duration(milliseconds: 350), _land);
  }

  void _live() { setState(() => _aim = Duration.zero); _land(); if (!e.playing) e.play(); wake(); }

  /// Many presses are one jump. The wish stays on the line until the player tells where it is.
  void _land() {
    _wind?.cancel();
    final aim = _aim;
    if (aim == null || !mounted || left) return;
    // To the very end there would be nothing loaded to go on with.
    final by = e.late - aim, most = e.ahead - const Duration(seconds: 1);
    e.seek(e.position + (by > most ? most : by));
    setState(() => _aimed = false);
    _wind = Timer(const Duration(milliseconds: 700), () { if (mounted) setState(() => _aim = null); });
  }

  void _step(int by) => playing.live ? _channel(by) : _to(by < 0 ? before : next);

  void _tellWatched() {
    if (playing.live || at <= Duration.zero || asking || _quiet) return;
    // For one episode only: the version of the show stays what it was.
    final p = playing, v = version;
    lib.watched(v == null || p.version == null || v.id == p.version!.id ? p : Playing(p.url, title: p.title, note: p.note, from: p.from, item: p.item, episode: p.episode, channel: p.channel, version: v, headers: p.headers, more: p.more), at, length);
  }

  void _draw() { if (mounted) setState(() {}); }
  final _recorders = recorders;
  void _onPlans() { if (mounted) setState(() {}); }

  void _onDeck() {
    if (!mounted) return;
    // A recording began or ended: the same channel goes on through another address.
    if (deck.playing case final p? when p.live && playing.live && !identical(p, playing) && p.channel != null && p.channel!.id == playing.channel?.id) playing = p;
    if (deck.engine != null && deck.engine != _last) { _last.removeListener(_onEngine); _last = deck.engine!..addListener(_onEngine); }
    if (deck.word case final w when w.isNotEmpty) say(context, w);
    setState(() {});
    news.stir();
  }

  void _onEngine() {
    if (!mounted || left || !deck.ready || !identical(deck.playing, playing)) return;
    if (e.note != _noted) { _noted = e.note; if (_noted.isNotEmpty) { final words = _noted; WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted && !left) say(context, words); }); } }
    _wished();
    if (e.failure != null) _look();
    if (e.failure == null && !finished) {
      if (e.length > Duration.zero) length = e.length;
      if (e.position > Duration.zero && _gather == null) at = e.position;
    }
    if (!playing.live && !finished) {
      final near = length > Duration.zero && at.inMilliseconds / length.inMilliseconds > .92;
      if (e.ended || e.failure != null && near) {
        finished = true; at = length; _tellWatched();
        if (next == null || _refused || !_itself) return _over();
        _to(next);
      }
    }
    setState(() {});
    if (side) news.stir();
  }

  void _over() { if (ModalRoute.of(context)?.isCurrent ?? false) Navigator.of(context).maybePop(); }

  // ---- four times a second: what it offers, the place that is remembered, the sleep timer
  void _tick() {
    if (!mounted || left) return;
    if (_together) _along.tick();
    if (++_ticks % 40 == 0) _tellWatched();
    if (_ticks.isEven) _look();
    if (sleepAt case final t? when DateTime.now().isAfter(t)) { sleepAt = null; PlayerScreen.slept = playing.live; e.pause(); Navigator.of(context).popUntil((r) => r.isFirst || r == ModalRoute.of(context)); _over(); if (playing.live) deck.close(playing); return; }
    _offers();
  }

  List<Part> get parts => _parts ??= _find();
  List<Part> _find() {
    final len = length.inMilliseconds, k = _show;
    // The page of a film may not know what came with its stream.
    final film = (item?.times ?? '').isNotEmpty ? item!.times : playing.item?.times ?? '';
    return Part.choose([
      Part.chapters(e.chapters, len), Part.sent((episode?.times ?? '').isNotEmpty ? episode!.times : k.isEmpty ? film : '', len),
      if (k.isNotEmpty) Part.marked(lib.choice('intro:$k', ''), lib.choice('recap:$k', ''), lib.choice('credits:$k', ''), len),
    ]);
  }

  int _known = -1;
  void _offers() {
    final len = length.inMilliseconds, ms = at.inMilliseconds, was = (_tip, _nextTip, _tipFor);
    if (_known != Object.hash(len, e.chapters.length)) { _known = Object.hash(len, e.chapters.length); _parts = null; }
    if (playing.live || playing.item == null || !deck.ready || e.failure != null || landing != null || len <= 0 || finished || asking) { _tip = null; _nextTip = false; if (was != (_tip, _nextTip, _tipFor)) setState(() {}); return; }
    final p = Part.at(parts, ms);
    _ending = p != null && p.kind == Skip.credits && len - p.to < 5000;
    final wantNext = next != null && (_ending || len - ms <= Part.tail(len)), want = wantNext || _ending ? null : p?.kind;
    if (want != _tip || wantNext != _nextTip) { _tip = want; _nextTip = wantNext; _tipFor = 0; if (!wantNext) _refused = false; }
    if ((_tip != null || _nextTip) && e.playing && !strip && !side) _tipFor += .25;
    if (_nextTip && _ending && _itself && !_refused && _tipFor >= 8) { _nextTip = false; return _to(next); }
    if (was != (_tip, _nextTip, _tipFor)) setState(() {});
  }

  /// How full the button for the next episode is. Known credits: eight seconds. Otherwise the last eight, so nothing is cut off.
  double? get _filled => !_itself ? null : _ending ? _tipFor / 8 : (8000 - (length - at).inMilliseconds) / 8000;
  void _skip() { final p = Part.at(parts, at.inMilliseconds); if (p != null) _seek(Duration(milliseconds: p.to)); setState(() => _tip = null); keys.requestFocus(); }

  // ---- "continue or from the start"
  void _continue() { if (!asking) return; setState(() => asking = false); _answer.stop(); e.play(); keys.requestFocus(); wake(); }
  void _again() { if (!asking) return; _seek(Duration.zero); _continue(); }

  // ---- the controls
  void wake() {
    if (!shown) setState(() => shown = true);
    _hide?.cancel();
    _hide = Timer(Duration(seconds: int.tryParse(lib.choice('panelhide', '3')) ?? 3), () {
      if (!mounted) return;
      if (held || strip || asking || landing != null || _aimed || !e.playing || e.failure != null || MediaQuery.accessibleNavigationOf(context)) return wake();
      setState(() => shown = false);
      if (ModalRoute.of(context)?.isCurrent ?? false) keys.requestFocus();
    });
  }

  void _jump(int seconds) {
    if (playing.live) return _windBy(seconds);
    _seek(at + Duration(seconds: seconds), gather: true);
    _shows?.cancel();
    _shows = Timer(const Duration(milliseconds: 1400), () { if (mounted) setState(() {}); });
    _say(seconds < 0 ? 'back$_far' : 'forward$_far', '', seconds < 0 ? -.7 : .7);
  }

  /// Many presses in a row are one jump: the first goes at once, the rest when the fingers rest.
  void _seek(Duration to, {bool gather = false}) {
    if (_together) return _roomSeek(to);
    final d = to < Duration.zero ? Duration.zero : length > Duration.zero && to > length ? length : to, more = gather && _gather != null;
    finished = false; _unseen = true;
    setState(() => at = d);
    if (!more) e.seek(d);
    _gather?.cancel();
    _gather = !gather ? null : Timer(const Duration(milliseconds: 350), () { _gather = null; if (more && mounted && !left) e.seek(at); });
  }

  void _say(String icon, String text, double x) {
    setState(() => mark = (icon: icon, text: text, x: x));
    _markOff?.cancel();
    _markOff = Timer(const Duration(milliseconds: 650), () { if (mounted) setState(() => mark = null); });
  }

  void _toggle() {
    if (asking) return _continue();
    if (_together) return _roomToggle();
    if (e.playing) { e.pause(); } else { if (finished) _seek(Duration.zero); e.play(); }
    setState(() {});
    wake();
  }

  void _volume(double v) {
    final x = (v.clamp(0, 1) * 20).round() / 20;
    if (x > 0) _loud = x;
    e.volume = x;
    _say(x == 0 ? 'off' : 'sound', x == 0 ? 'Sound off' : '${(x * 100).round()}%', 0);
  }

  void _faster(int by) {
    if (playing.live || _together) return;
    final i = speeds.indexWhere((s) => s >= e.speed - .01);
    e.speed = speeds[(i + by).clamp(0, speeds.length - 1)];
    _say('speed', '${_More._plain(e.speed)}×', 0);
  }

  void _screen() { setState(() => full = !full); Engine.fullScreen?.call(full); }
  // ---- Apple's own player, for AirPlay and the small window of an iPhone
  Future<bool> _apple() async {
    if (e is AppleEngine) return true;
    final s = playing, home = canOthers(lib) ? homeOf(lib) : null;
    Future<Way> way(Playing p) => appleWay(lib, p, home: home);
    try {
      final w = await Go.during(context, way(s));
      if (!mounted || left || !identical(playing, s) || !identical(deck.playing, s)) return false;
      deck.over(AppleEngine.new, w, way);
      return true;
    } catch (x) { if (mounted) say(context, whyNot(x)); return false; }
  }
  Future<void> _air() async { if (await _apple()) AppleEngine.pick(); }
  Future<void> _small() async {
    if (full) _screen();
    if (AppleEngine.floats && !await _apple()) return;
    await e.float();
  }
  void _open({bool similar = false}) => setState(() { strip = true; this.similar = similar; });

  void _onTap(TapUpDetails d, double width) {
    if (d.kind == PointerDeviceKind.mouse) {
      _toggle();
      if (_tap != null) { _tap!.cancel(); _tap = null; return _screen(); }
      _tap = Timer(const Duration(milliseconds: 300), () => _tap = null);
      return;
    }
    final side = d.localPosition.dx < width / 3 ? -1 : d.localPosition.dx > width * 2 / 3 ? 1 : 0;
    if (_tap != null && side != 0 && side == _tapSide && (!playing.live || _room > Duration.zero)) {
      _tap!.cancel();
      setState(() => shown = _wasShown);
      _jump(side * _far);
    } else {
      _tap?.cancel();
      _wasShown = shown;
      if (shown) { _hide?.cancel(); setState(() => shown = false); } else { wake(); }
    }
    _tapSide = side;
    _tap = Timer(const Duration(milliseconds: 300), () => _tap = null);
  }

  KeyEventResult _onKey(FocusNode _, KeyEvent k) {
    if (k is KeyUpEvent) return KeyEventResult.ignored;
    final key = k.logicalKey, board = HardwareKeyboard.instance;
    if (key == LogicalKeyboardKey.escape) { strip ? setState(() => strip = false) : full ? _screen() : Navigator.of(context).maybePop(); return KeyEventResult.handled; }
    if (strip || board.isControlPressed || board.isMetaPressed || board.isAltPressed) return KeyEventResult.ignored;
    if (key == LogicalKeyboardKey.enter && asking) return KeyEventResult.ignored;
    final digit = k is KeyDownEvent ? int.tryParse(k.character ?? '') : null, once = k is KeyDownEvent;
    final VoidCallback? act = switch (k.character) { '<' => () => _faster(-1), '>' => () => _faster(1), _ => null } ?? switch (key) {
      LogicalKeyboardKey.space || LogicalKeyboardKey.mediaPlayPause || LogicalKeyboardKey.keyK => once ? _toggle : () {},
      LogicalKeyboardKey.mediaPlay => () { if (!e.playing) _toggle(); },
      LogicalKeyboardKey.mediaPause => () { if (e.playing) _toggle(); },
      LogicalKeyboardKey.mediaStop => () => Navigator.of(context).maybePop(),
      LogicalKeyboardKey.mediaTrackNext => () => _step(1),
      LogicalKeyboardKey.mediaTrackPrevious => () => _step(-1),
      LogicalKeyboardKey.arrowLeft || LogicalKeyboardKey.keyJ || LogicalKeyboardKey.mediaRewind => () => _jump(-_far),
      LogicalKeyboardKey.arrowRight || LogicalKeyboardKey.keyL || LogicalKeyboardKey.mediaFastForward => () => _jump(_far),
      LogicalKeyboardKey.arrowUp => () => _volume(e.volume + .05),
      LogicalKeyboardKey.arrowDown => () => _volume(e.volume - .05),
      LogicalKeyboardKey.keyF => _screen,
      LogicalKeyboardKey.keyM => () => _volume(e.volume > 0 ? 0 : _loud),
      LogicalKeyboardKey.keyN => once ? () => _step(1) : () {},
      LogicalKeyboardKey.keyP => once ? () => _step(-1) : () {},
      LogicalKeyboardKey.keyC => _nextSubtitle,
      LogicalKeyboardKey.pageDown || LogicalKeyboardKey.channelDown => playing.live ? () => _channel(1) : null,
      LogicalKeyboardKey.pageUp || LogicalKeyboardKey.channelUp => playing.live ? () => _channel(-1) : null,
      LogicalKeyboardKey.backspace => playing.live && once ? _back : null,
      LogicalKeyboardKey.keyE => playing.live || playing.item != null ? _open : null,
      LogicalKeyboardKey.keyI => () => _side(_linkPage),
      _ => digit != null && playing.live ? () => _digit(digit) : digit != null && length > Duration.zero ? () => _seek(length * (digit / 10)) : null,
    };
    wake();
    if (act == null) return KeyEventResult.ignored;
    act();
    return KeyEventResult.handled;
  }

  /// Off, the first, the second, and off again.
  void _nextSubtitle() {
    final l = e.subtitles, i = l.indexWhere((t) => t.id == e.subtitle?.id), t = i + 1 < l.length ? l[i + 1] : null;
    e.chooseSubtitle(t);
    _say('subs', t?.name ?? (l.isEmpty ? 'No subtitles' : 'Subtitles off'), 0);
  }

  /// The controls make room while something else is open.
  Future<void> _side(SidePage page) async {
    setState(() => held = side = true);
    await sidePanel(context, page, news: news);
    if (!mounted) return;
    setState(() => held = side = false);
    keys.requestFocus();
    wake();
  }

  Future<void> _versions(BuildContext button) async {
    final box = button.findRenderObject()! as RenderBox, p = playing, on = p.version?.id ?? version?.id;
    held = true;
    final all = p.item?.versions ?? const <Version>[], v = await VersionPick.open(context, versions: all, chosen: all.where((v) => v.id == on).firstOrNull, beside: box.localToGlobal(Offset.zero) & box.size);
    held = false;
    if (!mounted) return;
    wake();
    if (v != null && v.id != on && p == playing) _use(v, every: p.episode == null || _every);
  }

  Future<void> _remote() async { e.pause(); Go.remote(context); }

  // ---- the picture and everything over it
  /// What the picture shows, which may be from a while ago.
  Programme? get _now { if (!playing.live) return null; final t = lib.now.subtract(_lag); return guide.where((p) => p.on(t)).firstOrNull; }

  @override
  Widget build(BuildContext context) {
    final size = MediaQuery.sizeOf(context), safe = MediaQuery.viewPaddingOf(context), scale = MediaQuery.textScalerOf(context).scale(16) / 16;
    final small = size.height < 500, narrow = size.width < 520 + 140 * scale, pad = narrow ? 20.0 : small ? 41.0 : 48.0;
    final edge = EdgeInsets.fromLTRB(math.max(pad, safe.left), math.max(small ? 14 : 30, safe.top + (narrow ? 6 : 0)), math.max(pad, safe.right), math.max(small ? 14 : 24, safe.bottom));
    final failed = deck.ready && !finished && !_changing ? e.failure : null, waiting = (!deck.ready || e.waiting || _waitsFor.isNotEmpty) && failed == null, on = (shown || strip || failed != null || asking) && !side;
    final about = About.of(playing, now: _now, item: item, episode: episode, asking: coming);

    // The middle keeps its place, and the block takes what is left between it and the line.
    final foot = (narrow ? 24.0 + 26 * scale + 48 : 24.0 + 6 + (small ? 44 : 52)) + edge.bottom, half = small ? 40.0 : 44.0, y = math.min(size.height * (small ? .56 : narrow || size.height > size.width ? .5 : .42), size.height - foot - half - 4);
    final hung = small && !narrow, room = hung ? y - half - 10 - edge.top : size.height - foot - 16 - y - half - 12;
    final fit = HeadFit.of(room, hung ? math.min(size.width - edge.left - edge.right - 40, 520) : size.width - edge.left - edge.right, small: small, narrow: narrow, wide: about.wide, scale: scale, picture: about.channel != null || about.picture.isNotEmpty, story: about.story.isNotEmpty || about.asking);
    final low = foot + (hung || fit.nothing ? 0 : fit.height + 16);

    return PopScope(
      canPop: !strip,
      onPopInvokedWithResult: (gone, _) { if (gone) { setState(_leave); } else { setState(() => strip = false); wake(); } },
      child: ColoredBox(color: const Color(0xFF000000), child: Focus(focusNode: keys, autofocus: true, onKeyEvent: _onKey, child: MouseRegion(
        cursor: shown || strip || side ? MouseCursor.defer : SystemMouseCursors.none, onHover: (d) { if (d.delta != Offset.zero) wake(); },
        child: Listener(
          onPointerSignal: (s) { if (s is PointerScrollEvent && !strip) { wake(); _volume(e.volume - s.scrollDelta.dy.sign * .05); } },
          child: Zap(on: playing.live && playing.channel != null && !strip && !side && !asking, onlyUp: widget.playing != null && size.height > size.width && const {TargetPlatform.iOS, TargetPlatform.android}.contains(defaultTargetPlatform), lib: lib, beside: _beside, go: (c) => _change(channel: c), onStart: () => setState(() => shown = false),
            picture: closed ? const SizedBox() : RepaintBoundary(child: Covered(strip ? size.height * .5 : on ? low : 0, child: e.picture())),
            child: Stack(fit: StackFit.expand, children: [
            Semantics(label: shown ? 'Hide the controls' : 'Show the controls', child: GestureDetector(behavior: HitTestBehavior.opaque, onTapUp: asking ? null : strip ? (_) => setState(() => strip = false) : (d) => _onTap(d, size.width))),
            _faded(on, Stack(fit: StackFit.expand, children: [
              IgnorePointer(child: AnimatedSwitcher(duration: const Duration(milliseconds: 220), child: Fade(key: ValueKey(strip), LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter,
                colors: strip ? const [Color(0x80000000), Color(0x0D000000), Color(0xF0000000), Color(0xFF000000)] : const [Color(0xB8000000), Color(0x1A000000), Color(0x1F000000), Color(0xF0000000)], stops: strip ? const [0, .3, .62, 1] : [0, hung ? .5 : .24, .5, 1])))),
              if (failed != null) const IgnorePointer(child: ColoredBox(color: Color(0x8C000000))),
              Positioned(left: edge.left - 12, top: edge.top, child: Round('left', strip ? 'Close the list' : 'Back', () => Navigator.of(context).maybePop(), inner: 24, color: _clear)),
              if (!strip) ...[
                if (hung) Positioned(left: edge.left + 42, right: edge.right, top: edge.top, child: IgnorePointer(child: PlayerHead(about, fit, top: true)))
                else if (failed == null) Positioned(left: edge.left, right: edge.right, bottom: foot + 16, child: IgnorePointer(child: _away(_card, PlayerHead(about, fit)))),
                if (failed != null) Center(child: Padding(padding: EdgeInsets.symmetric(horizontal: edge.left), child: _failure(failed)))
                else if (!asking) ...[
                  Positioned(left: 0, right: 0, top: y - half, height: half * 2, child: _away(_card && (small || narrow), _middle(size, half * 2))),
                  Positioned(left: edge.left, right: edge.right, bottom: edge.bottom, child: _foot(size, small, narrow)),
                ],
              ],
            ])),
            if (asking) Positioned(left: edge.left, right: edge.right, top: y - half, child: _question()),
            Positioned(left: 0, right: 0, top: y - half - 8, height: half * 2 + 16, child: Center(child: Waiting(waiting && !asking && !strip && !side, size: half * 2 + 12))),
            if (mark case final m?) IgnorePointer(child: Align(alignment: Alignment(m.x, m.text.isEmpty ? y / size.height * 2 - 1 : -.6), child: Container(
              height: 72, constraints: const BoxConstraints(minWidth: 72), padding: const EdgeInsets.symmetric(horizontal: 18), decoration: BoxDecoration(color: Hue.shade, borderRadius: BorderRadius.circular(36)),
              child: Row(mainAxisSize: MainAxisSize.min, mainAxisAlignment: MainAxisAlignment.center, children: [Ic(m.icon, size: 34), if (m.text.isNotEmpty) ...[const SizedBox(width: 12), Flexible(child: Text(m.text, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(18, 600)))]])))),
            if (strip) Positioned(left: 0, right: 0, bottom: math.max(small ? 14 : 26, safe.bottom), child: PlayerStrip(playing: playing, side: edge.left, similar: similar, group: group, onGroup: (g) => group = g, onPick: _change)),
            if (_together && !strip && !side && (shown || _saidNow.isNotEmpty || _waitsFor.isNotEmpty)) Positioned(left: edge.left + 40, right: edge.right, top: edge.top, child: Align(alignment: Alignment.topRight, child: AlongSign(_rooms.room!, _waitsFor.isNotEmpty ? _waitsFor : _saidNow, () => _side(whoPage(lib, onMore: (c) { Navigator.of(c).pop(); _askAlong(); }, onOut: _out))))),
            if (!strip && !side && failed == null && (_nextTip && !_refused || _tip != null && (_tipFor < 10 || shown))) Positioned(right: edge.right, top: edge.top + (_together ? 60 : 0), child: _suggest()),
          ])))))));
  }

  Widget _faded(bool on, Widget child) => IgnorePointer(ignoring: !on, child: ExcludeFocus(excluding: !on, child: AnimatedOpacity(opacity: on ? 1 : 0, duration: Duration(milliseconds: on ? 140 : 260), curve: Curves.easeOut, child: child)));

  /// The picture above the line needs the room.
  bool get _card => (playing.more?.timeline != null || e.chapters.isNotEmpty) && (_aims || landing != null || _jumping);
  Widget _away(bool on, Widget child) => AnimatedOpacity(opacity: on ? 0 : 1, duration: const Duration(milliseconds: 140), child: child);

  /// What lies at this place: its picture, the time, and the name of the chapter.
  Widget _place(double part, double width) {
    final t = length * part, line = playing.more?.timeline, i = _chapterAt(t);
    const dark = [Shadow(blurRadius: 8, color: Color(0xCC000000))];
    return Column(mainAxisSize: MainAxisSize.min, children: [
      if (line != null) Moment(line, t, width: width),
      const SizedBox(height: 10),
      Text.rich(_time(span(t), 700, _white, 18), style: const TextStyle(shadows: dark)),
      if (i >= 0) Text(_named(i), maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 500, Hue.bright).copyWith(shadows: dark)),
    ]);
  }

  Widget _suggest() => Semantics(liveRegion: true, child: Row(mainAxisSize: MainAxisSize.min, children: [
    if (_nextTip) ...[_Offer('Next episode', 'following', () => _to(next), part: _filled), const SizedBox(width: 4), Round('remove', 'Stay here', () { setState(() => _refused = true); keys.requestFocus(); }, inner: 20, color: _clear)]
    else _Offer(_tip!.words, 'following', _skip),
  ]));

  Widget _question() => Center(child: Wrap(alignment: WrapAlignment.center, spacing: 12, runSpacing: 12, children: [
    AnimatedBuilder(animation: _answer, builder: (_, _) => _Offer('Continue from ${span(playing.from)}', 'play', _continue, part: _answer.value, autofocus: true)),
    _Offer('From the start', 'restart', _again),
  ]));

  Widget _middle(Size size, double high) {
    final small = size.width < 600, box = small ? 52.0 : high < 84 ? 62.0 : 72.0, gap = SizedBox(width: small ? 4 : high < 84 ? 22 : 26), glyph = high < 84 ? 56.0 : 64.0, live = playing.live, going = _together ? _rooms.room!.want : e.playing;
    final steps = live ? playing.channel != null : playing.episode != null;
    Widget step(String icon, String label, bool on, int by) => AnimatedOpacity(opacity: on ? 1 : .35, duration: const Duration(milliseconds: 140), child: Round(icon, label, on ? () { _step(by); wake(); } : null, size: box, inner: small ? 26 : 30, color: _clear, named: false));
    Widget jump(String icon, String label, int by) => Round(icon, label, () { _jump(by); wake(); }, size: box, inner: small ? 32 : 36, color: _clear, named: false);
    return Row(mainAxisAlignment: MainAxisAlignment.center, children: [
      if (steps) ...[step('previous', live ? 'Previous channel' : 'Previous episode', live || before != null, -1), gap],
      if (!live) ...[jump('back$_far', 'Back $_far seconds', -_far), gap],
      Press(label: going ? 'Pause' : 'Play', onTap: _toggle, radius: high / 2, child: SizedBox.square(dimension: high, child: Center(child: PlayGlyph(going, size: glyph)))),
      if (!live) ...[gap, jump('forward$_far', 'Forward $_far seconds', _far)],
      if (steps) ...[gap, step('next', live ? 'Next channel' : 'Next episode', live || next != null, 1)],
    ]);
  }

  /// Digits of one width, so nothing trembles while they count; the font would make the colons wide too.
  TextSpan _time(String s, int weight, Color color, [double size = 16]) => TextSpan(children: [for (final (i, p) in s.split(':').indexed) ...[if (i > 0) TextSpan(text: ':', style: type(size, weight, color)), TextSpan(text: p, style: type(size, weight, color).copyWith(fontFeatures: const [FontFeature.tabularFigures()]))]]);

  Widget _foot(Size size, bool small, bool narrow) {
    final now = _now, live = playing.live, total = length.inMilliseconds, hit = narrow ? 48.0 : small ? 44.0 : 52.0;
    final left = now?.end.difference(lib.now).inMinutes ?? 0, lag = _lag, late = live && lag > Duration.zero;
    final times = Text.rich(late ? _time(_ago(lag), 600, _white) : live ? TextSpan(text: now == null ? 'Live' : left < 1 ? 'Ends now' : '${spell(left)} left', style: type(16, 600)) : TextSpan(children: [_time(span(landing ?? at), 600, _white), if (total > 0) ...[TextSpan(text: ' / ', style: type(16, 500, Hue.soft)), _time(span(length), 500, Hue.soft)]]), maxLines: 1);
    Widget button(String icon, String label, void Function(BuildContext) tap, {bool? named, Color ink = _white}) => Builder(builder: (b) => _Pointed(child: Round(icon, label, () => tap(b), size: hit, inner: 24, color: _clear, ink: ink, named: named)));
    final buttons = [
      if ((playing.item?.versions.length ?? 0) > 1) button('version', 'Version', _versions),
      touch ? button('sound', 'Audio', (_) => _side(_soundPage), named: true) : _Loud(engine: e, onOpen: (v) => held = v, child: button(e.volume == 0 ? 'off' : 'sound', 'Audio', (_) => _side(_soundPage), named: false)),
      button('subs', 'Subtitles', (_) => _side(_subtitlePage)),
      if (live || playing.item != null) button('episodes', live ? 'Channels' : playing.episode != null ? 'Episodes' : 'More like this', (_) => _open()),
      // None on an iPhone, and none for who may not.
      if (playing.channel case final c? when live) if (taping(context, c) case final on?) button('record', on.stop == null ? 'Is being recorded' : 'Stop recording', (_) { on.stop?.call(); wake(); }, named: false, ink: Hue.bad)
        else if (mayTape(c)) button('record', 'Record', (_) { tape(context, c, guide.where((p) => p.on(lib.now)).firstOrNull); wake(); }, named: false),
      if (_canSend) button('cast', 'Play on another screen', (_) => _playOn(), named: true),
      if (AppleEngine.can && !narrow) button('airplay', e.elsewhere.isEmpty ? 'AirPlay' : 'AirPlay, ${e.elsewhere}', (_) => _air(), named: true),
      button('more', 'More', (_) => _side(_morePage), named: true),
      if (e.canFloat && !narrow) button('popup', 'Small window', (_) => _small(), named: true),
      if (!touch) button('full', full ? 'Leave full screen' : 'Full screen', (_) => _screen(), named: false),
    ];
    final toLive = Press(label: 'Back to live', onTap: _live, radius: 20, child: SizedBox(height: 40, child: Center(widthFactor: 1, child: Container(
      height: 32, padding: const EdgeInsets.symmetric(horizontal: 13), decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(16)),
      child: Row(mainAxisSize: MainAxisSize.min, children: [const Ic('following', size: 16), const SizedBox(width: 7), Text('Live', style: type(15, 600))])))));
    final all = Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      SizedBox(height: 24, child: live
        ? _room > Duration.zero ? _liveLine(now) : Center(child: Far(now?.part(lib.now) ?? 1, height: 4))
        : Line(
            label: 'Position', part: total == 0 ? 0 : (landing ?? at).inMilliseconds / total, ahead: total == 0 ? 0 : (at + e.ahead).inMilliseconds / total, now: [span(landing ?? at), if (e.chapters.isNotEmpty && _chapterAt(landing ?? at) >= 0) _named(_chapterAt(landing ?? at))].join(', '), says: total == 0 ? null : (v) => span(length * v), dragged: landing != null || _jumping && playing.more?.timeline != null,
            cuts: _cuts, card: total == 0 || playing.more?.timeline == null && e.chapters.isEmpty ? null : _place, cardWidth: (size.width * .21).clamp(small ? 132 : 180, 300), onAim: (v) => setState(() => _aims = v),
            onMove: total == 0 ? null : (v) => setState(() => landing = length * v),
            onLand: total == 0 ? null : (v) { landing = null; _seek(length * v); wake(); })),
      if (narrow) times else const SizedBox(height: 6),
      Transform.translate(offset: Offset(narrow ? 0 : 12, 0), child: Row(mainAxisAlignment: narrow ? MainAxisAlignment.spaceBetween : MainAxisAlignment.start, children: [
        if (!narrow) ...[Transform.translate(offset: const Offset(-12, 0), child: times), if (late) toLive, const Spacer()],
        for (final (i, b) in buttons.indexed) ...[if (i > 0 && !narrow) const SizedBox(width: 8), b],
      ])),
    ]);
    return narrow && late ? Stack(children: [all, Positioned(right: 0, top: 17, child: toLive)]) : all;
  }

  /// From the start of the programme to its end, or as far back as it goes: lilac up to the picture, lighter up to now.
  Widget _liveLine(Programme? now) {
    final sent = lib.now, room = _room, a = now?.start ?? sent.subtract(room > const Duration(minutes: 1) ? room : const Duration(minutes: 1)), len = (now?.end ?? sent).difference(a).inMilliseconds;
    double part(DateTime t) => (t.difference(a).inMilliseconds / len).clamp(0, 1);
    Duration lag(double v) => _within(sent.difference(a.add(Duration(milliseconds: (len * v).round()))));
    return Line(
      label: 'Position', part: part(sent.subtract(_lag)), ahead: part(sent), now: _ago(_lag), says: (v) => _ago(lag(v)), dragged: _aimed,
      onMove: (v) { _wind?.cancel(); setState(() { _aimed = true; _aim = lag(v); }); },
      onLand: (v) { _aim = lag(v); _land(); wake(); });
  }

  Widget _failure(String words) {
    final all = playing.item?.versions ?? const <Version>[];
    return Column(mainAxisSize: MainAxisSize.min, children: [
      const Ic('unplug', size: 34, color: Hue.soft), const SizedBox(height: 14),
      Semantics(liveRegion: true, child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 460), child: Text(words, textAlign: TextAlign.center, style: type(20, 600)))),
      const SizedBox(height: 20),
      Wrap(alignment: WrapAlignment.center, crossAxisAlignment: WrapCrossAlignment.center, spacing: 10, runSpacing: 10, children: [
        MainButton('Try again', () => _start(_from(playing, at)), icon: 'reload', height: 48, size: 16),
        if (all.length > 1) SizedBox(height: 48, child: Center(widthFactor: 1, child: Pill('Try another version', () => _use(all[(all.indexWhere((v) => v.id == (playing.version ?? version)?.id) + 1) % all.length])))),
      ]),
    ]);
  }
}

/// A soft round light behind an icon under the pointer.
class _Pointed extends StatefulWidget {
  const _Pointed({required this.child});
  final Widget child;
  @override
  State<_Pointed> createState() => _PointedState();
}

class _PointedState extends State<_Pointed> {
  bool over = false;
  @override
  Widget build(BuildContext context) => MouseRegion(
    opaque: false, onEnter: (_) => setState(() => over = true), onExit: (_) => setState(() => over = false),
    child: AnimatedContainer(duration: const Duration(milliseconds: 120), decoration: BoxDecoration(color: over ? _point : const Color(0x00FFFFFF), shape: BoxShape.circle), child: widget.child));
}
