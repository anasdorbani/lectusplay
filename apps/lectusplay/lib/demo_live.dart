import 'data.dart';
import 'live_data.dart';

/// Live TV of the sample service: smaller groups, categories, regions, and what was watched last.
mixin DemoLive on Library implements LiveLibrary, Matches {
  final _teams = <String>[];
  @override
  List<String> get teams => _teams;
  @override
  void follow(String team, bool on) { _teams.removeWhere((t) => teamKey(t) == teamKey(team)); if (on) _teams.add(team); notifyListeners(); }
  static const _played = [('Harbour City', 'Northgate', 'Cup, quarter-final', 'Football', -1, 0, 3), ('Redmoor', 'Saint Alba', 'League', 'Football', 0, 30, 2), ('Lakeside', 'Eastferry', '', 'Basketball', 1, 15, 1), ('Harbour Grand Prix', '', '', 'Racing', 2, 0, 1),
    ('Northgate', 'Redmoor', 'League', 'Football', 21, 30, 2), ('Calder', 'Harbour City', 'League', 'Football', 23, 45, 3), ('Saint Alba', 'Lakeside', '', 'Basketball', 42, 0, 1), ('Vale', 'Calder', 'Cup', 'Football', 45, 30, 2)];
  @override
  Future<List<Game>> matches() async {
    final l = [for (final c in samples) if (c.group == 'Sports') c], hour = DateTime(now.year, now.month, now.day, now.hour);
    if (l.isEmpty || services.isEmpty) return const [];
    return [for (final (i, (a, b, league, sport, h, m, n)) in _played.indexed) if (hour.add(Duration(hours: h, minutes: m)) case final t) Game(a, b, league: league, sport: sport, start: t, stop: t.add(const Duration(hours: 2)),
      on: [for (var j = 0; j < n && j < l.length; j++) Airing(l[(i + j) % l.length], Programme(b.isEmpty ? a : '$a v $b', t, t.add(const Duration(hours: 2))))])];
  }

  /// How many screens the service allows.
  int screensThere = 4;
  final last = <Channel>[];
  Future<List<Channel>> get _all => channels(group: 'All channels');

  static const _brands = {'Sports': ['Pitch', 'Court'], 'News': ['Harbour', 'Northline']};
  @override
  Future<List<LiveGroup>> smaller(String group) async => [for (final b in _brands[group] ?? const <String>[]) if ((await inside(LiveGroup(b, 0, of: group))).length case final n when n > 0) LiveGroup(b, n, of: group)];
  @override
  Future<List<LiveGroup>> categories() async {
    final n = <String, int>{};
    for (final c in await _all) { n[_category(c)] = (n[_category(c)] ?? 0) + 1; }
    return [for (final e in n.entries) LiveGroup(e.key, e.value)];
  }

  static String _category(Channel c) => [if (c.region.isNotEmpty) c.region, c.group].join(', ');
  @override
  Future<List<Channel>> inside(LiveGroup group) async => [for (final c in await _all) if (group.of.isEmpty ? _category(c) == group.name : c.group == group.of && c.name.startsWith(group.name)) c];
  @override
  Future<List<Channel>> recent() async => last;
  @override
  int screens(String id) => screensThere;

  List<Region> get _here {
    final n = <String, int>{};
    for (final c in samples) { if (c.region.isNotEmpty) n[c.region] = (n[c.region] ?? 0) + 1; }
    return ([for (final e in n.entries) Region(e.key, e.value)])..sort((a, b) => b.count.compareTo(a.count));
  }

  /// The channels there are.
  List<Channel> get samples;
  @override
  List<Region> get regions { final l = _here; return l.length < 2 ? const [] : l; }
  @override
  String get region => choice('region', '');
  @override
  set region(String name) => choose('region', name);
}
