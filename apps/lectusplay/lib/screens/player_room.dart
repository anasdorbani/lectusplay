part of 'player.dart';

/// Other screens and other people: "Play on", and the room this player is in (docs/home.md, "Watching together").
extension _Others on _PlayerScreenState {
  Rooms get _rooms => roomsOf(lib);
  Thing? get _thing => Thing.playing(lib, playing, length);

  /// This player shows what the room watches.
  bool get _together => _inRoom != null && _rooms.room?.id == _inRoom;

  void _beginOthers() {
    if (canOthers(lib) || homeOf(lib).joined) { _rooms.addListener(_onRoom); _ears = _rooms; }
    if (_rooms.room case final r? when r.title.same(_thing)) { _inRoom = r.id; _seenSaid = r.saidN; }
  }

  void _endList() { _list?..removeListener(news.stir)..rest(); _list = null; }

  void _endOthers() {
    _endList();
    _ears?.removeListener(_onRoom); _ears = null;
    _saidOff?.cancel();
    if (!_together) return;
    _along.over(); _inRoom = null;
    unawaited(_rooms.leave());
  }

  void _onRoom() {
    if (!mounted || left) return;
    final r = _rooms.room;
    if (_inRoom == null) {
      // It was begun from here.
      if (r != null && r.title.same(_thing)) { _inRoom = r.id; _seenSaid = r.saidN; _along.anew(); }
    } else if (r == null || r.id != _inRoom) {
      _inRoom = null; _along.over();
      if (!_outside) say(context, 'You watch on alone');
      _outside = false;
      if (!e.playing && !finished) e.play();
    } else {
      if (r.saidN != _seenSaid) { _seenSaid = r.saidN; if (r.saidWho != lib.me.id) _tellSaid(r); }
      if (!r.title.same(_thing) && !_fetching) unawaited(_roomTitle(r));
    }
    _draw();
    if (side) news.stir();
  }

  /// "Noor paused" stands beside the faces for a moment.
  void _tellSaid(TheRoom r) {
    final name = nameIn(lib, r, r.saidWho), what = switch (r.saidWhat) { 'in' => 'is here', 'no' => 'cannot now', 'out' => 'is out', 'pause' => 'paused', 'go' => 'goes on', 'to' => 'moved', 'title' => 'chose this', _ => '' };
    if (what.isEmpty) return;
    _saidNow = '$name $what';
    _saidOff?.cancel(); _saidOff = Timer(const Duration(seconds: 4), () { if (mounted) { _saidNow = ''; _draw(); } });
  }

  /// Somebody chose another title, or the next episode.
  Future<void> _roomTitle(TheRoom r) async {
    _fetching = true;
    try {
      final p = await r.title.open(lib);
      if (!mounted || left || !_together) return;
      _tellWatched(); _along.anew(); _start(playingFrom(p, Duration(milliseconds: _rooms.room!.place.now(_rooms.now))));
    } catch (x) {
      if (!mounted || left) return;
      say(context, whyNot(x)); _out();
    } finally { _fetching = false; }
  }

  void _out() { _outside = true; unawaited(_rooms.leave()); }
  void _roomSay(String what, [Map<String, Object?> body = const {}]) => unawaited(_rooms.say(what, body).catchError((Object x) { if (mounted && !left) say(context, whyNot(x)); }));

  void _roomToggle() {
    final r = _rooms.room!;
    if (r.want && r.place.runs) { e.pause(); _roomSay('pause', {'at': e.position.inMilliseconds}); } else { _roomSay(r.want ? 'pause' : 'go', {'at': e.position.inMilliseconds}); }
    wake();
  }

  /// Many presses are one jump, and all go there.
  void _roomSeek(Duration to) {
    if (playing.live) return;
    at = to < Duration.zero ? Duration.zero : length > Duration.zero && to > length ? length : to;
    _draw();
    _gather?.cancel();
    _gather = Timer(const Duration(milliseconds: 350), () { _gather = null; if (mounted && !left) _roomSay('to', {'at': at.inMilliseconds}); });
  }

  /// The next episode is one for all; the first who asks counts.
  void _roomChange({Item? item, Episode? episode, Channel? channel}) {
    final r = _rooms.room, t = Thing.of(lib, item: item, episode: episode, channel: channel);
    if (r == null || t == null) return;
    if (!t.shared) return say(context, 'The others cannot open this.');
    strip = false;
    _draw();
    _roomSay('title', {'title': t.json, 'at': 0, 'step': r.place.step});
  }

  /// "Still loading, we wait".
  String get _waitsFor { final r = _rooms.room; return r == null || !_together || !r.want || r.place.runs || r.waits.isEmpty ? '' : 'Waiting for ${named([for (final w in r.waits.toSet()) nameIn(lib, r, w)])}'; }

  // ---- other screens
  bool get _canSend => canOthers(lib) && !lib.me.id.startsWith('g') && _thing?.onScreen(lib) != null;
  Future<void> _playOn() async {
    final s = screensOf(lib), t = _thing!, was = at;
    _list = s..addListener(news.stir)..look();
    var gone = false;
    await _side(screensPage(lib, t, from: () => playing.live ? Duration.zero : at > was ? at : was, onPlays: (c) { gone = true; Navigator.of(c).pop(); }));
    _endList();
    if (!gone || !mounted || left) return;
    e.pause();
    // The remote takes the place of the player. Home writes down where it is from now on.
    _quiet = true;
    if (_together) _out();
    unawaited(openRemote(context, instead: true));
  }

  // ---- together
  bool get _canAsk => canOthers(lib) && (_thing?.shared ?? false);
  Future<void> _askAlong() async { final t = _thing; if (t == null) return; held = true; await startTogether(context, t, at: at, plays: true); held = false; if (mounted) { keys.requestFocus(); wake(); } }
}
