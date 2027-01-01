import 'dart:async';

import 'browse.dart';
import 'data.dart';
import 'demo_channels.dart';
import 'demo_depth.dart';
import 'demo_setup.dart';
import 'demo_sources.dart';
import 'people.dart';
import 'demo_live.dart';
import 'demo_loads.dart';
import 'limits.dart';

String _p(String n) => 'assets/demo/$n.jpg';
const _versions = [Version('a', 'English, 4K'), Version('b', 'English, Full HD'), Version('c', 'French, subtitles')];
Item _film(String id, String name, int year, String genre, double rating, int minutes, String plot, List<String> cast, [List<Version> v = const [Version('a', 'English, Full HD')]]) =>
  Item(id: id, kind: Kind.movie, name: name, poster: _p(id), wide: id == 'film-1' ? _p('still-film') : '', year: year, genre: genre, rating: rating, minutes: minutes, plot: plot, cast: cast, versions: v, quality: v.first.name.split(', ').last, languages: v.length > 2 ? 'EN  FR' : 'EN');

/// Sample titles that are free of copyright, for the design pictures and the tests. No service behind it.
class Demo extends Library with DemoLive, DemoChannels, People, Limits, DemoSetup, DemoSources, DemoDepth implements Browse {
  Demo({this.at, this.empty = false, Downs? downs}) : downs = downs ?? DemoDowns();
  @override
  final Downs downs;
  final DateTime? at;
  final bool empty;
  @override
  DateTime get now => at ?? DateTime.now();

  @override
  final Map<String, dynamic> kept = {};

  static final films = [
    _film('film-2', 'The General', 1926, 'comedy', 8.1, 95, 'A railway engineer chases his stolen locomotive across enemy lines.', ['Buster Keaton', 'Marion Mack'], _versions),
    _film('film-10', 'Charade', 1963, 'thriller', 7.9, 113, 'A widow in Paris is chased by three men who want the money her husband hid.', ['Cary Grant', 'Audrey Hepburn']),
    _film('film-1', 'Metropolis', 1927, 'science fiction', 8.3, 149, 'In a city split in two, the son of its master falls for a teacher of the workers.', ['Brigitte Helm', 'Gustav Fröhlich'], _versions),
    _film('film-6', 'Sherlock Jr.', 1924, 'comedy', 8.2, 45, 'A projectionist dreams himself into the film he is showing.', ['Buster Keaton']),
    _film('film-9', 'His Girl Friday', 1940, 'comedy', 7.8, 92, 'An editor will do anything to keep his best reporter from leaving.', ['Cary Grant', 'Rosalind Russell']),
    _film('film-12', 'Carnival of Souls', 1962, 'horror', 7.0, 78, 'After an accident, an organist is drawn to an empty pavilion.', ['Candace Hilligoss']),
    _film('film-15', 'Gulliver’s Travels', 1939, 'family', 6.6, 76, 'A sailor washes up in a land of very small people.', ['Sam Parker']),
    _film('film-7', 'The Phantom of the Opera', 1925, 'horror', 7.5, 93, 'A masked figure haunts the Paris opera for the love of a singer.', ['Lon Chaney', 'Mary Philbin'], [_versions[0], _versions[1]]),
    _film('film-14', 'The 39 Steps', 1935, 'thriller', 7.6, 86, 'A man on the run must stop a spy ring to clear his name.', ['Robert Donat', 'Madeleine Carroll']),
    _film('film-5', 'Safety Last!', 1923, 'comedy', 8.1, 74, 'A shop clerk climbs a tower to win his girl.', ['Harold Lloyd']),
  ];
  static final showsAll = [
    Item(id: 'show-500', kind: Kind.show, name: 'The Keeper’s Log', poster: _p('show-500'), wide: _p('still-show'), year: 2026, genre: 'drama', seasons: 2, rating: 8.0, plot: 'Alone on a rock with a lamp and a radio, a keeper writes down everything the sea brings.', cast: const ['Ida Marsh'], versions: const [Version('a', 'English, 4K'), Version('b', 'French, Full HD')]),
    Item(id: 'show-501', kind: Kind.show, name: 'The Rower', poster: _p('show-501'), year: 2024, genre: 'documentary', seasons: 1, rating: 7.2, plot: 'A year on one river.', versions: const [Version('a', 'English, Full HD')]),
    Item(id: 'show-502', kind: Kind.show, name: 'First Light', poster: _p('show-502'), year: 2025, genre: 'drama', seasons: 1, rating: 7.4, plot: 'A harbour town before dawn.', versions: const [Version('a', 'English, Full HD')]),
  ];
  static final all = [
    const Channel(id: 'c1', name: 'Harbour News', number: 1, color: 0xFF3B4F8F, group: 'News', region: 'English'),
    const Channel(id: 'c2', name: 'Northline', number: 2, color: 0xFF2F5F73, group: 'News', region: 'English'),
    Channel(id: 'c3', name: 'Pitch One', number: 3, color: 0xFFA93B52, group: 'Sports', picture: _p('still-live'), replayDays: 2, region: 'English'),
    const Channel(id: 'c5', name: 'Court Two', number: 5, color: 0xFFA93B52, group: 'Sports', region: 'English'),
    const Channel(id: 'c6', name: 'Kino Classics', number: 6, color: 0xFF28324D, group: 'Movies', region: 'English'),
    const Channel(id: 'c7', name: 'Little Kite', number: 7, color: 0xFF3F7590, group: 'Kids', region: 'French'),
    const Channel(id: 'c8', name: 'Atlas Docs', number: 8, color: 0xFF3B4F8F, group: 'Documentaries', region: 'French'),
    const Channel(id: 'c9', name: 'Gala One', number: 9, color: 0xFF5B2AA0, group: 'General', region: 'Spanish'),
    const Channel(id: 'c10', name: 'Seaside', number: 10, color: 0xFF2F5F73, group: 'General', region: 'English'),
  ];
  @override
  List<Channel> get samples => all;
  static const _day = {
    'c1': ['Evening news', 'Sport', 'Business tonight'], 'c2': ['Morning on the river', 'Afternoon', 'Evening'], 'c3': ['Harbour City v Northgate', 'Full time', 'Rowing'], 'c5': ['Open final, set three', 'Rowing', 'Table tennis'],
    'c6': ['Safety Last!', 'Shorts', 'The General'], 'c7': ['Bedtime stories', 'Lullabies', 'Night light'], 'c8': ['Rivers of ice', 'The bridge', 'Salt'], 'c9': ['The quiet hour', 'Night music', 'Encore'], 'c10': ['Tide tables', 'Sailing', 'The pier'],
  };
  static const _names = ['The first night', 'Fog warning', 'A fair wind', 'Northeaster', 'Eight bells', 'The long watch'];

  late final _services = empty ? <Service>[] : [
    Service(id: 1, name: 'My TV', channels: 1240, movies: 18300, shows: 4120, updated: now.subtract(const Duration(hours: 2)), addresses: const [Address('http://tv.example.com:8080', Health.good, 48), Address('http://two.example.com', Health.good, 95), Address('http://three.example.com', Health.wait), Address('http://four.example.com', Health.bad)]),
    const Service(id: 2, name: 'Second TV', on: false),
  ];
  @override
  List<Service> get services => _services;
  @override
  List<Item> get featured => empty ? const [] : [films[0], films[1], showsAll[0], films[2]];
  late final _resume = empty ? <Resume>[] : [Resume(showsAll[0], .62, 'S1 E3', _episode(3), 40), Resume(films[9], .35, '48 min left'), Resume(films[7], .8, '12 min left'), Resume(films[8], .2, '1 h 9 min left'), Resume(films[4], .55, '41 min left'), Resume(films[5], .12, '1 h 6 min left'), Resume(films[3], .7, '14 min left')];
  @override
  List<Resume> get resume => _resume;
  // ---- lib/browse.dart
  static const _kinds = {Kind.movie: ['Comedy', 'Thriller', 'Horror', 'Science fiction', 'Family'], Kind.show: ['Drama', 'Documentary']};
  static List<Item> _all(Kind k) => k == Kind.movie ? films : showsAll;
  @override
  Future<List<Shelf>> shelves(Kind kind) async {
    final l = _all(kind), noir = l.where((i) => i.genre != 'comedy').toList();
    return empty ? const [] : [
      Shelf('For you', note: 'Because you watched ${kind == Kind.movie ? 'Safety Last!' : 'The Keeper’s Log'}', items: [...noir.reversed, ...l.where((i) => i.genre == 'comedy')]),
      Shelf('Streaming services', apps: [for (final (i, (n, c)) in const [('Netflix', 4210), ('HBO Max', 1804), ('Disney+', 1377), ('Prime Video', 3920), ('Apple TV+', 212), ('Paramount+', 640), ('ARD', 88)].indexed) App('a$i', n, c, l.skip(i % 3).take(3).toList())]),
      Shelf('Popular', items: l, ask: const Ask(all: true)),
      Shelf('Added lately', items: l.reversed.toList(), ask: const Ask(all: true, sort: 1)),
      for (final k in _kinds[kind]!) if (l.where((i) => i.genre == k.toLowerCase()).toList() case final x when x.isNotEmpty) Shelf(k, items: x, ask: Ask(all: true, kind: Group(k, k))),
    ];
  }

  @override
  Future<Choices> choices(Kind kind) async => Choices(
    kinds: [for (final k in _kinds[kind]!) Group(k, k, _all(kind).where((i) => i.genre == k.toLowerCase()).length)],
    apps: const [Group('a0', 'Netflix', 4210), Group('a1', 'HBO Max', 1804), Group('a2', 'Disney+', 1377)], categories: const [Group('c1', 'EN | COMEDY', 120), Group('c2', 'FR | HORREUR', 48)], languages: const [Group('English', 'English', 13), Group('French', 'French', 4)]);
  @override
  Future<Pageful> page(Kind kind, Ask ask, {int from = 0, int count = 60}) async {
    final l = _all(kind).where((i) => (ask.kind == null || i.genre == ask.kind!.name.toLowerCase()) && (ask.quality == 0 || i.versions.any((v) => v.name.contains(ask.quality == 1 ? '4K' : 'HD') || v.name.contains('4K'))) && (ask.rating == 0 || (i.rating ?? 0) >= 5 + ask.rating)
      && (ask.language == null || i.versions.any((v) => v.name.startsWith(ask.language!.name))) && (ask.year == 0 || ask.year == 1 && i.year! >= 2020 || ask.year == 4 && i.year! < 2000)).toList();
    if (ask.sort == 2) l.sort((a, b) => a.name.compareTo(b.name));
    if (ask.sort == 3) l.sort((a, b) => b.rating!.compareTo(a.rating!));
    if (ask.sort == 4) l.sort((a, b) => b.year!.compareTo(a.year!));
    return Pageful(l.skip(from).take(count).toList(), l.length);
  }

  final _marked = <String>{'film-2'};
  late final _been = [for (final (i, r) in _resume.indexed) Been(r.item, now.subtract(Duration(hours: 3 + i * 9)), part: r.part, left: r.left, episode: r.episode), Been(films[0], now.subtract(const Duration(days: 4)), part: 1, done: true)];
  @override
  List<Been> get history => empty ? const [] : _been;
  @override
  bool watchedAll(String id) => _marked.contains(id);
  final _seen = <String, bool>{};
  @override
  void mark(Item item, bool done, {List<Episode> episodes = const []}) { for (final e in episodes) { _seen[e.id] = done; } if (episodes.isEmpty) { done ? _marked.add(item.id) : _marked.remove(item.id); _resume.removeWhere((r) => r.item.id == item.id); } notifyListeners(); }
  @override
  void forgetTitle(String id) { _been.removeWhere((b) => b.item.id == id); _resume.removeWhere((r) => r.item.id == id); notifyListeners(); }
  @override
  void clearService(int service) => clearHistory();
  // ---- Home (pages)
  @override
  List<Latest> get latest => empty ? const [] : [Latest(films[2], 'Out now'), Latest(films[1], 'Out now'), Latest(showsAll[0], 'New season'), Latest(films[0], 'Out now'), Latest(showsAll[2], 'New episode'), Latest(films[4], 'Out now'), Latest(films[8], 'Out now'), Latest(films[6], 'Out now')];
  @override
  List<Item> get top => empty ? const [] : [for (final i in const [1, 0, 4, 7, 8, 3, 9, 2, 6, 5]) films[i]];
  final _bells = <int>{2};
  @override
  List<Coming> get soon => empty ? const [] : [
    for (final (i, (name, picture, genre, d)) in [('The Long Tide', 'still-show', 'drama', DateTime(2027, 1, 16)), ('Downriver', 'still-live', 'adventure', DateTime(2027, 1, 23)), ('Lamp and Storm', 'show-5001', 'mystery', DateTime(2027, 2, 6)), ('The Last Express', 'show-5003', 'comedy', DateTime(2027, 2, 20)), ('Under the Pier', 'show-5004', 'family', DateTime(2027, 3, 6))].indexed)
      Coming(id: i + 1, name: name, wide: _p(picture), genre: genre, date: d, bell: _bells.contains(i + 1), about: 'Two sisters row the length of a drowned coast.'),
  ];
  @override
  void tellMe(Coming film, bool on) { on ? _bells.add(film.id) : _bells.remove(film.id); notifyListeners(); }
  @override
  List<Tonight> get tonight {
    final d = DateTime(now.year, now.month, now.day);
    return empty ? const [] : [for (final (c, f, h, m) in const [(4, 8, 21, 15), (0, 9, 21, 45), (8, 2, 22, 10), (7, 5, 23, 0), (1, 3, 23, 30)]) Tonight(all[c], Programme(films[f].name, d.add(Duration(hours: h, minutes: m)), d.add(Duration(hours: h, minutes: m + films[f].minutes!))), films[f])];
  }
  @override
  List<Item> get awards => empty ? const [] : [for (final i in const [2, 3, 0, 1, 4, 8, 7, 9]) films[i]];
  @override
  List<Item> get short => empty ? const [] : films.where((i) => i.minutes! < 90).toList();
  // ----
  @override
  List<Channel> get onNow => empty ? const [] : [all[2], all[4], all[1], all[5], all[6]];
  @override
  List<String> groups(String section) => switch (section) { 'live' => const ['Favourites', 'All channels', 'News', 'Sports', 'Movies', 'Kids', 'Documentaries', 'General'], 'movies' => const ['All movies', 'Recently added', 'Comedy', 'Thriller', 'Horror', 'Science fiction', 'Family'], _ => const ['All shows', 'Recently added', 'Drama', 'Documentary'] };
  @override
  Future<List<Item>> items(Kind kind, {String? group, int from = 0, int count = 60}) async {
    final l = (kind == Kind.movie ? films : showsAll).where((i) => group == null || group.startsWith('All') || group.startsWith('Recent') || i.genre == group.toLowerCase());
    return l.skip(from).take(count).toList();
  }

  @override
  Future<Item> item(String id) async => [...films, ...showsAll].firstWhere((i) => i.id == id);
  @override
  Future<List<Item>> similar(Item item) async => (item.kind == Kind.movie ? films : showsAll).where((i) => i.id != item.id).toList();
  Episode _episode(int n) => Episode(id: 'e$n', season: 1, number: n, name: _names[(n - 1) % 6], picture: _p('show-500${const [0, 1, 3, 4][(n - 1) % 4]}'), date: DateTime(2026, 10, 3 + (n - 1) * 7), minutes: const [45, 47, 49, 51, 44, 52][(n - 1) % 6], part: switch (_seen['e$n']) { true => 1, false => 0, null => n < 3 ? 1 : n == 3 ? .62 : 0 }, rating: const [7.9, 8.0, 8.1, 7.7, 8.4, 8.6][(n - 1) % 6],
    plot: 'A light burns on the reef where no ship should be. The keeper rows out before dawn and finds a boat without a crew, and a logbook in his own handwriting.');
  @override
  Future<List<Episode>> episodes(Item show, int season) async => season == 2 ? secondSeason((id) => _seen[id] ?? false) : [for (var n = 1; n <= 6; n++) _episode(n)];
  @override
  Future<List<Channel>> channels({String? group}) async => [..._of(group)]..sort((a, b) => byName ? _name(a.name).compareTo(_name(b.name)) : a.number.compareTo(b.number));
  static String _name(String s) => s.toLowerCase().replaceAllMapped(RegExp(r'\d+'), (m) => m[0]!.padLeft(6, '0'));
  Iterable<Channel> _of(String? group) => _some(group).where(there).map(dressed);
  Iterable<Channel> _some(String? group) => group == null || group == 'All channels' ? all : group == 'Favourites' ? all.where((c) => saved(c.id)).toList() : all.where((c) => c.group == group).toList();
  @override
  Future<List<Programme>> guide(Channel c) async {
    final w = words[c.id], of = w?.guide, by = Duration(minutes: w?.shift ?? 0);
    if (of == '') return const [];
    return [for (final p in programmes0(all.firstWhere((x) => x.id == (of ?? c.id)))) Programme(p.name, p.start.add(by), p.end.add(by), p.plot)];
  }
  @override
  List<Programme> programmes0(Channel c) {
    final i = all.indexWhere((x) => x.id == c.id), n = _day[c.id]!, base = DateTime(now.year, now.month, now.day, now.hour).subtract(Duration(minutes: 45 + i * 7 % 20));
    final l = <Programme>[Programme('Earlier today', base.subtract(const Duration(minutes: 45)), base)];
    var t = base;
    for (final (j, m) in const [(0, 120), (1, 30), (2, 60), (0, 45), (1, 60)]) {
      l.add(Programme(n[j], t, t = t.add(Duration(minutes: m + (j == 0 ? i * 5 : 0)))));
    }
    return l;
  }

  @override
  Future<Found> find(String text) async {
    final q = text.toLowerCase().trim();
    if (q.isEmpty) return const Found([], [], []);
    List<Item> of(List<Item> l) => l.where((i) => i.name.toLowerCase().contains(q)).toList()..sort((a, b) => (b.name.toLowerCase().startsWith(q) ? 1 : 0) - (a.name.toLowerCase().startsWith(q) ? 1 : 0));
    return Found(of(films), of(showsAll), all.where((c) => c.name.toLowerCase().contains(q)).toList());
  }

  @override
  Future<List<Airing>> programmes(String text) async {
    final q = text.toLowerCase().trim(), l = <Airing>[];
    if (q.isEmpty) return l;
    for (final c in all) {
      for (final p in [...await guide(c), if (c.id == 'c5') Programme('Harbour circuit', DateTime(now.year, now.month, now.day + 1, 14), DateTime(now.year, now.month, now.day + 1, 15)), if (c.id == 'c8') Programme('The old harbour', DateTime(now.year, now.month, now.day + 2, 19, 30), DateTime(now.year, now.month, now.day + 2, 20, 30))]) {
        if (p.end.isAfter(now) && p.name.toLowerCase().contains(q) && !l.any((a) => a.channel == c && a.programme.name == p.name)) l.add(Airing(c, p));
      }
    }
    return l..sort((a, b) => a.programme.start.compareTo(b.programme.start));
  }

  final _saved = <String>{'film-10', 'film-1', 'show-500', 'c3', 'c6'};
  @override
  bool saved(String id) => _saved.contains(id);
  @override
  void save(String id, bool on) { on ? _saved.add(id) : _saved.remove(id); notifyListeners(); }
  @override
  List<Item> get list => empty ? const [] : [...films, ...showsAll].where((i) => saved(i.id)).toList();
  @override
  void forget(Resume r) => forgetTitle(r.item.id);
  @override
  void clearHistory() { _been.clear(); _resume.clear(); notifyListeners(); }
  final _choices = <String, String>{};
  @override
  String choice(String key, String standard) => _choices[key] ?? standard;
  @override
  void choose(String key, String value) { _choices[key] = value; notifyListeners(); }
  @override
  SignIn? login(int service) => SignIn.xtream([for (final a in _services.firstWhere((s) => s.id == service).addresses) a.url], 'living-room', 'password');
  @override
  Future<List<Address>> addresses(int service) async => _services.firstWhere((s) => s.id == service).addresses;
  @override
  Future<Playing> open({Item? item, Episode? episode, Channel? channel, Version? version, bool fromStart = false}) async => channel != null
    ? Playing('', title: channel.name, live: true, channel: channel, gain: tuned[channel.id]?.$1 ?? 0)
    : Playing('', title: episode == null ? item!.name : '${episode.number}. ${episode.name}', note: [if (episode != null) item!.name, (version ?? item!.versions.first).name].join(', '), item: item, episode: episode, version: version ?? item!.versions.first, more: item!.id == 'film-1' ? DemoDepth.more() : null, from: fromStart ? Duration.zero : const Duration(minutes: 38, seconds: 12));
  @override
  Future<Playing> inSize(Playing s, int bits) async => Playing(s.url, title: s.title, note: s.note, from: s.from, item: s.item, episode: s.episode, version: s.version, more: DemoDepth.more(bits));
  @override
  void watched(Playing s, Duration at, Duration length) {}
  @override
  void use(int service, bool on) {
    for (var i = 0; i < _services.length; i++) {
      final s = _services[i];
      _services[i] = Service(id: s.id, name: s.name, on: s.id == service ? on : s.on, addresses: s.addresses, channels: s.channels, movies: s.movies, shows: s.shows, updated: s.updated);
    }
    notifyListeners();
  }

  @override
  void remove(int service) { _services.removeWhere((s) => s.id == service); notifyListeners(); }
  @override
  Stream<List<Step>> signIn(SignIn login, {int? service}) async* {
    yield const [Step('Signing in')];
    await Future<void>.delayed(const Duration(milliseconds: 600));
    yield const [Step('Signed in', done: true), Step('Channels', note: '620 so far')];
    await Future<void>.delayed(const Duration(milliseconds: 600));
    yield const [Step('Signed in', done: true), Step('Channels', done: true, note: '1,240'), Step('Movies', note: '9,400 so far')];
    await Future<void>.delayed(const Duration(milliseconds: 600));
    yield const [Step('Signed in', done: true), Step('Channels', done: true, note: '1,240'), Step('Movies', done: true, note: '18,300'), Step('Shows', done: true, note: '4,120')];
    if (_services.isEmpty) { _services.add(Service(id: 1, name: 'My TV', channels: 1240, movies: 18300, shows: 4120, updated: now, addresses: [for (final a in login.addresses) Address(a, Health.good)])); notifyListeners(); }
  }

  @override
  Stream<List<Step>> update(int service) => signIn(const SignIn.playlist(''));
  Fresh? _fresh;
  set fresh(Fresh? f) { _fresh = f; notifyListeners(); }
  @override
  Fresh? get fresh => _fresh;
  @override
  Future<void> install(void Function(double part) progress) async { for (var i = 1; i <= 10; i++) { await Future<void>.delayed(const Duration(milliseconds: 80)); progress(i / 10); } }
  @override
  void later() => fresh = null;
}
