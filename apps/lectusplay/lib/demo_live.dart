import 'data.dart';
import 'live_data.dart';

/// Live TV of the sample service: smaller groups, categories, regions, and what was watched last.
mixin DemoLive on Library implements LiveLibrary {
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
