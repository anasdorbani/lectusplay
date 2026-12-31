part of 'real.dart';

/// Live TV over the core: smaller groups, categories, and what was watched last.
mixin _Live on Library implements LiveLibrary {
  Real get _r => this as Real;

  /// By name with their codes; asked again each time, as an update changes them.
  Map<String, String> _codes = const {};

  @override
  Future<List<LiveGroup>> smaller(String group) async {
    final code = _r._groups['live']?[group];
    return code == null ? const [] : [for (final g in await cat.liveSmaller(core: await _r._ready, group: code)) LiveGroup(g.name, g.count, of: group)];
  }

  @override
  Future<List<LiveGroup>> categories() async {
    final l = await cat.liveCategories(core: await _r._ready);
    _codes = {for (final g in l) g.name: g.code};
    return [for (final g in l) LiveGroup(g.name, g.count)];
  }

  @override
  Future<List<Channel>> inside(LiveGroup group) async {
    final core = await _r._ready;
    if (group.of.isNotEmpty) return [for (final t in await cat.liveInside(core: core, group: _r._groups['live']?[group.of] ?? '', name: group.name, byName: byName)) _r._channel(t)];
    await categories();
    final code = _codes[group.name];
    return code == null ? const [] : [for (final t in await core.titles(of: 0, group: code, order: byName ? 2 : 0, from: 0, most: 100000)) _r._channel(t)];
  }

  /// A list of the person's own, kept with what else is theirs.
  List<dynamic> _own(String name) => _r.own(name) as List<dynamic>;

  List<Region> _regions = const [];
  Future<void> _findRegions() async => _regions = [for (final g in await cat.liveRegions(core: _r._core, own: [choice('language', 'Any'), for (final l in PlatformDispatcher.instance.locales) l.toLanguageTag()])) Region(g.name, g.count)];
  @override
  List<Region> get regions => _regions;
  @override
  String get region { final r = _own('region').firstOrNull; return _regions.any((x) => x.name == r) ? r as String : ''; }
  @override
  set region(String name) { _own('region')..clear()..add(name); _r._keep(); notifyListeners(); }

  List<dynamic> get _last => _own('recent');
  @override
  Future<List<Channel>> recent() async { final core = await _r._ready; return [for (final t in await tv.liveShown(core: core, keys: [for (final k in _last) k as String])) _r._channel(t)]; }
  void _seen(Channel c) {
    if (_last.firstOrNull == c.id) return;
    _last..remove(c.id)..insert(0, c.id);
    if (_last.length > 30) _last.removeLast();
    _r._keep();
  }

  @override
  int screens(String id) => _r._services.where((s) => id.startsWith('${s['id']}:')).firstOrNull?['screens'] as int? ?? 0;
}
