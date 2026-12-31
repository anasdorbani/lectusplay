part of 'real.dart';

/// Pages in depth: what the service knows at once, and after it what others know (apps/core/src/discover/).
mixin _Depth on _Setup {
  Real get _i => this as Real;
  static List<Role> _roles(List<deep.RoleOut> l) => [for (final r in l) Role(r.name, id: r.id, part: r.part_, job: r.kind, picture: r.picture)];
  static List<Award> _awards(List<deep.AwardOut> l) => [for (final a in l) Award(a.name, year: a.year, won: a.won, of: a.of)];
  static List<Review> _reviews(List<out.ReviewOut> l) => [for (final r in l) Review(r.who, r.from, r.text, day: r.day, mark: r.mark)];
  static int _year(Item i) => i.year ?? 0;

  /// The service's own word about a title or, with [episode], about one of its episodes; null when it has none. Asked once for each page.
  Future<DetailsOut?> _said(String key, [String episode = '']) => _deep['$key $episode'] ??= () async {
    if (_deep.length > 40) _deep.remove(_deep.keys.first);
    try {
      final c = await _i._ready;
      return await (episode.isEmpty ? c.details(key: key) : c.inside(key: key, episode: episode));
    } catch (_) {
      unawaited(Future(() => _deep.remove('$key $episode')));
      return _i._downs?.said(key, episode);
    }
  }();

  @override
  Stream<TitleFacts> facts(Item item) async* {
    final d = await _said(item.id);
    if (d != null) {
      // Marks of Home fill what others don't know.
      if (d.marks.isNotEmpty) { _homes[item.id] = _Setup._marked(d.marks); notifyListeners(); }
      yield _facts(d, null, null, item);
    }
    if (!_asks) return;
    final told = reviews(item);
    deep.DeepOut? m;
    try { m = await _few(() => _outside!.deep(kindOf: _Setup._kind(item), name: item.name, year: _year(item))); } catch (_) {}
    // Who is in a film nobody but its service has a list for: names alone, from the reviews.
    yield _facts(d, m, await told, item);
  }

  TitleFacts _facts(DetailsOut? d, deep.DeepOut? m, Told? t, Item item) {
    var roles = _roles(d?.roles ?? const []);
    if (roles.isEmpty) {
      final cast = item.cast.isNotEmpty ? item.cast : t?.cast ?? const <String>[], by = (d?.director ?? '').isNotEmpty ? d!.director : t?.director ?? '';
      roles = [for (final n in cast) Role(n), for (final n in by.split(',')) if (n.trim().isNotEmpty) Role(n.trim(), job: 'director')];
    }
    final awards = [..._awards(m?.awards ?? const [])];
    // The same prize is not said twice.
    for (final a in _awards(d?.awards ?? const [])) { if (!awards.any((x) => x.name.toLowerCase() == a.name.toLowerCase() && (x.year == a.year || a.year == 0))) awards.add(a); }
    awards.sort((a, b) => a.won == b.won ? b.year - a.year : a.won ? -1 : 1);
    List<String> either(List<String>? a, List<String>? b) => a != null && a.isNotEmpty ? a : b ?? const [];
    final n = m?.next, date = n == null ? null : DateTime.tryParse(n.date);
    deep.MoneyOut? most(List<deep.MoneyOut> l) => l.where((x) => x.place == 'worldwide').firstOrNull ?? (l.isEmpty ? null : l.reduce((a, b) => b.amount.toInt() > a.amount.toInt() ? b : a));
    String paid(List<deep.MoneyOut>? l) => switch (most(l ?? const [])) { final x? => money(x.amount.toInt(), x.currency), _ => '' };
    return TitleFacts(
      logo: d?.logo ?? '', age: d?.age ?? '', tagline: d?.tagline ?? '', original: d?.original ?? '', roles: roles, awards: awards, languages: m?.languages ?? const [], countries: either(m?.countries, d?.countries), places: m?.places ?? const [], after: m?.after ?? const [], music: m?.music ?? const [],
      companies: (m?.on_ ?? '').isNotEmpty ? [m!.on_] : either(d?.studios, m?.companies), cost: paid(m?.budget), earned: paid(m?.income), state: m?.state ?? '', next: date == null ? null : NextEpisode(n!.season, n.number, date, n.name),
      extras: [for (final x in d?.extras ?? const <deep.ExtraOut>[]) Extra(x.name, id: x.id, kind: x.kind, seconds: x.seconds, picture: x.picture, url: x.url)],
      from: once([...?t?.from, ...?m?.from]), links: [...?d?.from]);
  }

  @override
  Future<List<Together>> sets(Item item) async {
    final l = await (await _i._ready).sets(key: item.id);
    return [for (final s in l) Together(s.name, [for (final t in s.titles) _i._item(t)], id: s.id, about: s.about, picture: s.picture, wide: s.wide, seconds: s.seconds)];
  }

  @override
  Future<Playing> playExtra(Item item, Extra extra) async {
    final p = await (await _i._ready).playExtra(key: item.id, id: extra.id);
    return Playing(p.url, title: extra.name, note: item.name, headers: _i._headers(p), more: _i._extras(p, item.id, tell: false));
  }

  static EpisodeFacts _episodeOf(deep.EpisodeDeep e) => EpisodeFacts(season: e.season, number: e.number, name: e.name, about: e.about, date: DateTime.tryParse(e.date), minutes: e.minutes, still: e.still, stills: e.stills, marks: _Setup._marked(e.marks), finale: e.finale,
    guests: _roles(e.guests), directors: e.director, writers: e.writer, reviews: _reviews(e.reviews), from: e.from);
  static SeasonFacts _seasonOf(deep.SeasonDeep s) => SeasonFacts(s.number, name: s.name, about: s.about, picture: s.picture, date: DateTime.tryParse(s.date), ended: DateTime.tryParse(s.ended), marks: _Setup._marked(s.marks), episodes: [for (final e in s.episodes) _episodeOf(e)], from: s.from);

  /// Every episode as the service marks it. TV services give one number without saying whose it is: that is theirs.
  Future<List<SeasonFacts>> _ownSeasons(Item show) async {
    final by = <int, List<EpisodeFacts>>{}, from = services.where((s) => show.id.startsWith('${s.id}:')).firstOrNull?.name ?? '';
    for (final e in await _i._all(show.id)) {
      final r = (e.rating * 10).round() / 10, own = _Setup._marked(e.marks);
      by.putIfAbsent(e.season, () => []).add(EpisodeFacts(season: e.season, number: e.number, name: e.name, date: DateTime.tryParse(e.day), still: e.picture, marks: own.isNotEmpty ? own : [if (r > 0 && r <= 10) Mark(from, '$r', r)]));
    }
    return [for (final n in by.keys.toList()..sort()) if (n > 0) SeasonFacts(n, episodes: by[n]!..sort((a, b) => a.number - b.number))];
  }

  @override
  Stream<List<SeasonFacts>> seasons(Item show) async* {
    var own = const <SeasonFacts>[];
    try { own = await _ownSeasons(show); } catch (_) {}
    if (own.isNotEmpty) yield own;
    if (!_asks) return;
    final List<SeasonFacts> l;
    try { l = [for (final s in await _few(() => _outside!.seasons(name: show.name, year: _year(show)))) if (s.number > 0) _seasonOf(s)]; } catch (_) { return; }
    if (l.isEmpty) return;
    // What only the service has stays: a season others don't know, a picture of an episode.
    yield [for (final s in l) if (own.where((o) => o.number == s.number).firstOrNull case final o?) _filled(s, o) else s, for (final o in own) if (!l.any((s) => s.number == o.number)) o]..sort((a, b) => a.number - b.number);
  }
  static SeasonFacts _filled(SeasonFacts s, SeasonFacts own) => SeasonFacts(s.number, name: s.name, about: s.about, picture: s.picture, date: s.date, ended: s.ended, marks: s.marks, from: s.from, episodes: s.episodes.isEmpty ? own.episodes : [
    for (final e in s.episodes) switch (own.episodes.where((o) => o.number == e.number).firstOrNull) {
      final o? => EpisodeFacts(season: e.season, number: e.number, name: e.name, about: e.about, date: e.date ?? o.date, minutes: e.minutes, still: o.still.isNotEmpty ? o.still : e.still, stills: e.stills, marks: sorted([...e.marks, ...o.marks]), finale: e.finale, guests: e.guests, directors: e.directors, writers: e.writers, from: e.from),
      _ => e,
    }]);

  @override
  Stream<SeasonFacts> season(Item show, int number) async* {
    SeasonFacts? own;
    try { own = (await _ownSeasons(show)).where((s) => s.number == number).firstOrNull; } catch (_) {}
    if (own != null) yield own;
    if (!_asks) return;
    try {
      final s = _seasonOf(await _few(() => _outside!.season(name: show.name, year: _year(show), number: number)));
      yield own == null ? s : _filled(s, own);
    } catch (_) {}
  }

  @override
  Stream<EpisodeFacts> episodeFacts(Item show, Episode e) async* {
    // One that is not in the lists: the service has nothing to say about it, and what it says of the show is not about this episode.
    final d = e.id.isEmpty ? null : await _said(show.id, e.id), roles = _roles(d?.roles ?? const []);
    var about = d?.plot ?? '';
    // Some services put the story of the show where that of the episode should be.
    if (about.isNotEmpty && about.trim() == show.plot.trim()) about = '';
    List<String> by(String job) => [for (final r in roles) if (r.job == job) r.name];
    final own = EpisodeFacts(season: e.season, number: e.number, name: e.name, about: about, date: e.date, minutes: e.minutes ?? 0, still: e.picture, marks: sorted([..._Setup._marked(d?.marks ?? const []), ...e.marks]), guests: [for (final r in roles) if (r.plays) r], directors: by('director'), writers: by('writer'));
    yield own;
    if (!_asks) return;
    deep.EpisodeDeep? t;
    try { t = await _few(() => _outside!.episode(name: show.name, year: _year(show), season: e.season, number: e.number)); } catch (_) {}
    if (t == null) return;
    final x = _episodeOf(t);
    // Another one by this number: nothing of it is said here.
    if (SeasonFacts(e.season, episodes: [x]).of(e) == null) return;
    yield own.and(x);
  }

  @override
  Stream<Somebody> somebody(Role r, Item item) async* {
    final c = await _i._ready, here = <String, (Item, String)>{};
    deep.SomeoneOut? s;
    final names = c.withPerson(name: r.name, most: 40).then((l) => l, onError: (_) => const <TitleOut>[]);
    if (r.id.isNotEmpty) { try { s = await c.someone(key: item.id, id: r.id); } catch (_) {} }
    here[item.id] = (item, r.plays ? r.part : '');
    for (final t in [...?s?.titles, ...await names]) { here.putIfAbsent(t.key, () => (_i._item(t), '')); }
    final own = Somebody(r.name, about: s?.about ?? '', picture: s?.picture.isNotEmpty ?? false ? s!.picture : r.picture, born: s?.born ?? '', bornIn: s?.place ?? '', died: s?.died ?? '', jobs: [r.job], here: here.values.toList());
    yield own;
    if (!_asks) return;
    deep.PersonOut? p;
    try { p = await _few(() => _outside!.person(core: c, name: r.name, kindOf: _Setup._kind(item), work: item.name, year: _year(item))); } catch (_) {}
    if (p == null) return;
    final works = [for (final w in p.works) Work(w.name, item: w.title == null ? null : _i._item(w.title!), show: w.kind == 2, year: w.year, part: w.part_, jobs: w.jobs, marks: _Setup._marked(w.marks))];
    for (final w in works) { if (w.item case final i?) { final had = here[i.id]; if (had == null || had.$2.isEmpty) here[i.id] = (had?.$1 ?? i, w.part); } }
    String or(String a, String b) => a.isNotEmpty ? a : b;
    yield Somebody(r.name, about: or(p.about, own.about), picture: or(own.picture, p.picture), credit: own.picture.isEmpty ? p.credit : '', born: or(p.born, own.born), bornIn: or(p.bornIn, own.bornIn), died: or(p.died, own.died), jobs: p.jobs.isEmpty ? own.jobs : p.jobs,
      awards: _awards(p.awards), here: here.values.toList(), works: works, from: p.from);
  }
}
