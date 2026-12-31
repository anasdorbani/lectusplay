part of 'real.dart';

/// The limits of who watches, as the core takes them. It leaves out what is hidden when it puts the lists together.
mixin _Limits on Library, Limits {
  Real get _x => this as Real;

  @override
  String sidOf(int service) {
    if (_x._hasHome) { if (_x._home.sids[service] case final s?) return s; }
    // A folder or file of this device: its name never leaves it.
    final s = _x._services.where((s) => s['id'] == service).firstOrNull;
    return s == null ? '$service' : (s['here'] ??= 'here-${Random.secure().nextInt(1 << 32).toRadixString(16)}') as String;
  }

  @override
  String get countsAs => _x._hasHome ? _x._home.device : 'here';

  LimitsIn? _limits([String? who]) {
    final l = who == null ? limit : limitOf(who), on = {for (final s in _x._services) s['id'] as int: sidOf(s['id'] as int)};
    if (!l.hides) return null;
    return LimitsIn(services: l.services == null ? null : Uint16List.fromList([for (final e in on.entries) if (l.uses(e.value)) e.key]), age: l.age, knownOnly: !l.unrated, groups: [
      for (final e in on.entries) for (var k = 0; k < 3; k++) if (l.rule(e.value, k) case final r?) GroupLimitIn(service: e.key, kind: k, only: r.only, ids: r.ids.toList()),
    ]);
  }

  /// What the person kept of titles that are hidden from them, or gone. Until it is known for who watches now, none of it is shown.
  (String, Set<String>) _hid = ('', const {});
  Set<String> _sure = const {}, _planned = const {};
  int _looks = 0;
  Future<void> _lookHidden() async {
    if (!limit.hides) return;
    final n = ++_looks, who = me.id, keys = {for (final n in const ['saved', 'history']) ...(own(n) as Map).keys.cast<String>(), ..._planned, for (final b in (own('bells') as Map).values) if ((b as Map)['key'] case final String k) k};
    final hidden = {...await _x._core.hiddenAmong(keys: keys.toList())};
    if (n == _looks) { _hid = (who, hidden); _sure = keys; }
  }

  @override
  bool shows(String id) => !limit.hides || _hid.$1 == me.id && !_hid.$2.contains(id);
  @override
  bool mayName(String id) => shows(id) && (!limit.hides || _sure.contains(id));
  @override
  void planned(Set<String> channels) {
    _planned = channels;
    if (limit.hides && !_planned.every(_sure.contains)) _x._ready.then((_) => _lookHidden()).then((_) => notifyListeners()).catchError((_) {});
  }

  /// Only when somebody has an age: [ask] the places outside, too.
  Future<void> _knowAges(bool ask) async {
    final o = _x._outside;
    if (o == null || !people.any((p) => limitOf(p.id).age != null)) return;
    if (await o.ages(core: _x._core, ask: ask)) await _x._again();
  }

  /// How many films and shows nobody knows an age of, and how many there are.
  @override
  Future<(int, int)> unknownAges() async {
    if (_x._outside case final o?) await o.ages(core: await _x._ready, ask: _x._asks);
    final n = await (await _x._ready).unknownAges();
    return (n.unknown, n.all);
  }
}
