part of 'real.dart';

/// Names, guides, hidden channels, groups and order over the core. The records are kept in the person's file under "channels", by their keys of docs/home.md: they say themselves whose they are.
mixin _Channels on Library implements OwnChannels, Shares {
  Real get _real => this as Real;
  Map<String, dynamic> get _rules => (_real._mine['channels'] ??= <String, dynamic>{}) as Map<String, dynamic>;

  int _changes = 0;
  String _sent = '';
  List<OwnGroup> _groupsOwn = const [];
  int _hiddenThere = 0;

  @override
  int get channelTurn => _changes;
  @override
  List<OwnGroup> get ownGroups => _groupsOwn;
  @override
  int get hiddenCount => _hiddenThere;

  @override
  bool shares(String sid) => (_rules['share|$sid'] as Map?)?['on'] == true;
  @override
  void share(String sid, bool on) { on ? _rules['share|$sid'] = <String, dynamic>{'on': true} : _rules.remove('share|$sid'); _real._keep(); notifyListeners(); }

  /// Records came from Home, or were written here.
  void _rulesCame() => _changes++;

  /// The core hears of them when they, the person, the order or the services are others.
  Future<void> _ruleNow() {
    final sids = {for (final s in _real._services) s['id'] as int: ?HomeSync.sidOf(s)}, who = me.id, now = '$_changes $who $byName $sids';
    if (now == _sent) return _ruling;
    _sent = now;
    return _ruling = _ruling.catchError((_) {}).then((_) async {
      final other = await tv.liveRules(core: _real._core, who: who, byName: byName, sids: [for (final e in sids.entries) tv.SidIn(service: e.key, sid: e.value)],
        records: [for (final e in _rules.entries) tv.RuleIn(key: e.key, value: jsonEncode(e.value))]);
      if (other) await _ruled();
    });
  }
  Future<void> _ruling = Future.value();

  /// What stands among the groups: after the rules or the lists changed.
  Future<void> _ruled() async {
    final core = _real._core, h = await tv.liveHidden(core: core);
    _groupsOwn = [for (final g in await tv.liveOwn(core: core)) OwnGroup(g.id, g.name, g.count)];
    _hiddenThere = h.channels.length + h.groups.length;
  }

  /// One after the other: each looks at what the one before it left.
  Future<void> _writes = Future.value();
  Future<void> _write(FutureOr<List<tv.RuleOut>> Function(Core) f) { final w = _writes.then((_) => _written(f)); _writes = w.catchError((_) {}); return w; }
  Future<void> _written(FutureOr<List<tv.RuleOut>> Function(Core) f) async {
    final l = await f(await _real._ready);
    if (l.isEmpty) return;
    for (final r in l) { if (r.value case final v?) { _rules[r.key] = jsonDecode(v); } else { _rules.remove(r.key); } }
    _rulesCame();
    _real._keep();
    await _real._ruleAgain();
  }

  @override
  Future<List<Channel>> ownChannels(String id) async => [for (final t in await tv.liveOwnChannels(core: await _real._ready, id: id)) _real._channel(t)];
  @override
  Future<HiddenOnes> hidden() async {
    final h = await tv.liveHidden(core: await _real._ready);
    return HiddenOnes([for (final t in h.channels) _real._channel(t)], [for (final g in h.groups) (code: g.code, name: g.name, count: g.count)]);
  }
  @override
  Future<void> hide(List<String> ids, bool on) => _write((c) => tv.liveHide(core: c, keys: ids, yes: on));
  @override
  Future<void> hideGroup(String code, bool on) => _write((c) => tv.liveHideCategory(core: c, code: _real._codes[code] ?? code, yes: on));

  static final _dice = Random.secure();
  @override
  Future<String> putGroup(String? id, String name, List<String> channels) async {
    final n = id ?? [for (var i = 0; i < 16; i++) _dice.nextInt(16).toRadixString(16)].join();
    await _write((c) => tv.livePutGroup(core: c, id: n, name: name, keys: channels));
    return n;
  }
  @override
  Future<void> removeGroup(String id) => _write((c) => tv.liveRemoveGroup(core: c, id: id));
  @override
  Future<void> orderGroups(List<String> ids) => _write((c) => tv.liveOrderGroups(core: c, ids: ids));
  @override
  Future<void> place(String id, String beside, {required bool after}) => _write((c) => tv.livePlace(core: c, key: id, beside: beside, after: after));

  ChannelSaid _saidOf(tv.SaidOut s) => ChannelSaid(_real._channel(s.title), called: s.called, name: s.name, guide: s.guide, shift: s.shift, gain: s.gain ?? 0, past: s.past ?? 0);
  @override
  Future<ChannelSaid?> said(String id) async => switch (await tv.liveSaid(core: await _real._ready, key: id)) { final s? => _saidOf(s), null => null };
  @override
  Future<List<ChannelSaid>> allSaid() async => [for (final s in await tv.liveAllSaid(core: await _real._ready)) _saidOf(s)];
  @override
  Future<void> say(String id, {String? name, String? guide, int? shift, int gain = 0, int past = 0}) async {
    await _write((c) => tv.liveSay(core: c, key: id, name: name, guide: guide, shift: shift, gain: gain, past: past));
    // A guide that no other channel has was not kept yet.
    if (guide != null && guide.isNotEmpty) await readGuides(id, [guide]).catchError((_) {});
  }

  @override
  Future<List<({String id, String name})>> guidesFor(String id, String words, {bool far = false}) async =>
    [for (final g in await tv.liveGuides(core: await _real._ready, key: id, text: words, far: far)) (id: g.id, name: g.name)];
  @override
  Future<void> readGuides(String id, List<String> guides) async => tv.liveGuidesMore(core: await _real._ready, key: id, ids: guides);
  @override
  Future<List<Programme>> guideSays(String id, String guide) async =>
    [for (final p in await tv.liveGuideSays(core: await _real._ready, key: id, id: guide)) Programme(p.name, Real._at(p.start.toInt()), Real._at(p.stop.toInt()), p.plot)];

  @override
  bool newestFirst(Item show) {
    // The same show of another service has another key, but its name and year.
    final at = show.id.indexOf(':'), of = _real._services.where((s) => '${s['id']}' == show.id.substring(0, max(0, at))).firstOrNull, sid = of == null ? null : HomeSync.sidOf(of), mine = 'episodes|${me.id}|', name = show.name.toLowerCase();
    return _rules.entries.any((e) => e.key.startsWith(mine) && (sid != null && e.key == '$mine$sid${show.id.substring(at)}' || switch (e.value) { {'name': final String n, 'year': final int y} => n.toLowerCase() == name && y == (show.year ?? 0), _ => false }));
  }
  @override
  Future<void> showNewestFirst(Item show, bool on) => _write((c) => tv.sayNewestFirst(core: c, show_: show.id, name: show.name, year: show.year ?? 0, yes: on));
}
