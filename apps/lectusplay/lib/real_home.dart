part of 'real.dart';

/// What LectusPlay Home (lib/home_sync.dart) needs of the library.
mixin _Home on Library implements HomeHost, RuleHost, ByKey {
  Real get _r => this as Real;
  late final HomeSync _home;

  /// Null until Home is open: the file is read once before that.
  String Function(String url)? _here;
  bool _hasHome = false;
  Future<void> _openHome(String file) async {
    try { _home = await HomeSync.open(this, file); } catch (_) {
      // It cannot be read: this device joins anew. The person's own file has everything of this device.
      try { await File(file).rename('$file.damaged'); } on FileSystemException { /* then the next line says why */ }
      _home = await HomeSync.open(this, file);
    }
    _hasHome = true;
    _here = _home.pictureHere;
  }

  @override
  HomeSync get home => _home;
  @override
  Map<String, dynamic> get homeFile => _r._mine;
  @override
  Future<Core> get homeCore => _r._ready;

  @override
  Future<List<Item>> byKeys(List<String> keys) async {
    final core = await _r._ready;
    return [for (final t in await Future.wait([for (final k in keys) core.title(key: k)])) if (t != null) _r._item(t)];
  }

  /// The person's file changed, or the lists of a service.
  void _homeChanged() { if (_hasHome) _home.changed(); }
  void _homeLists() { if (_hasHome) _home.listsCame(); }

  @override
  void homeCame({required bool services, required bool people}) {
    final told = services ? _r._tell() : null;
    _r._keep();
    // Lists and suggestions are made for a person and their limits.
    if (people) _r.changed();
    notifyListeners();
    unawaited(_r._bells().catchError((_) {}));
    // The lists of a service that is new here; those of the others are left alone.
    if (told != null) {
      unawaited(told.then((_) async {
        for (final x in [..._r._services]) { if (x['on'] == true && x['updated'] == null && !_r._running.contains(x['id'])) await _r.update(x['id'] as int).drain<void>().catchError((_) {}); }
      }).catchError((_) {}));
    }
  }

  @override
  void homeRules() { _r._rulesCame(); unawaited(_r._ruleAgain().catchError((_) {})); }

  @override
  void homeFilms(int number) => _r._films(number);

  @override
  Future<void> homeNext(String who, String show) async {
    final own = who == '0' ? homeFile : (homeFile['own'] as Map?)?[who] as Map?;
    Map? now() { final h = (own?['history'] as Map?)?[show] as Map?; return h?['done'] == true ? h : null; }
    final was = now()?['episode'] as Map?;
    if (was == null) return;
    final s = was['season'] as int, n = was['number'] as int, l = await _r._all(show), h = now();
    if (h == null || !identical(h['episode'], was)) return;
    final next = l.where((x) => x.season > s || x.season == s && x.number > n).firstOrNull;
    if (next == null) return;
    h..['at'] = 0..['length'] = next.seconds..['done'] = false..['episode'] = {'id': next.id, 'season': next.season, 'number': next.number, 'name': next.name.isEmpty ? 'Episode ${next.number}' : next.name, 'picture': next.picture};
    _r._keep();
    notifyListeners();
  }
}
