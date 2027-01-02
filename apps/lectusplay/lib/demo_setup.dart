import 'data.dart';
import 'demo.dart';
import 'own_lists.dart';
import 'people.dart';
import 'setup.dart';

/// The samples for Settings, suggestions, marks and reviews.
mixin DemoSetup on Library, People implements Setup, OwnLists {
  @override
  void keep() {}
  @override
  void changed() {}

  // ---- suggestions, marks, reviews
  bool get _none => (this as Demo).empty || choice('discover', 'true') != 'true';
  @override
  List<Suggested> suggestions(String section) {
    final f = Demo.films, s = Demo.showsAll;
    return _none ? const [] : switch (section) {
      'home' => [Suggested('Popular movies', f), Suggested('New movies', [f[2], f[0], f[4], f[6]]), Suggested('New episodes', s, notes: {s[0].id: 'S2 E3  today', s[2].id: 'S1 E6  yesterday'})],
      'movies' => [Suggested('Popular now', f, note: 'This week'), Suggested('For you', f.reversed.toList(), note: 'Because you watched ${f.last.name}'), Suggested('Horror', [f[5], f[7]], group: 'Horror')],
      _ => [Suggested('New episodes', s, notes: {s[0].id: 'S2 E3  today'}), Suggested('For you', s.reversed.toList(), note: 'Because you watched The Keeper’s Log')],
    };
  }

  static const _marks = {
    'film-1': [Mark('Rotten Tomatoes', '97%'), Mark('IMDb', '8.3'), Mark('Metacritic', '98'), Mark('TMDB', '82%')],
    'film-15': [Mark('Rotten Tomatoes', '45%'), Mark('IMDb', '6.6')],
  };
  @override
  List<Mark> marks(Item item) => _none ? const [] : _marks[item.id] ?? [if (item.rating != null) Mark('IMDb', '${item.rating}'), if (item.kind == Kind.show) const Mark('TVmaze', '7.9')];
  @override
  Future<Told> reviews(Item item) async => _none ? const Told() : item.id != 'film-1' ? Told(marks: marks(item)) : Told(
    marks: marks(item), plot: item.plot, wide: item.wide, trailer: 'https://www.youtube.com/watch?v=sample', cast: item.cast, director: 'Fritz Lang', from: const ['Wikipedia (CC BY-SA)', 'Wikidata', 'TMDB'],
    critics: const ['The city is the true star: towers, lifts and lamps move like the wheels of one machine, and nothing built for a film before was as large.', 'Its story is simpler than its pictures, wrote several papers at the time, yet the scenes of the workers changing shift are still copied today.'],
    reviews: const [
      Review('ada', 'TMDB', 'I saw it with live music and forgot that nobody speaks. The robot waking up is worth the evening on its own.\n\nThe middle is slow. Give it time, because the flood at the end needs everything that came before it, and the last half hour goes by in a breath. Watch the longest version you can find.', day: '2025-11-03', mark: 9),
      Review('lin', 'Trakt', 'Longer than it has to be, and still the best looking film I know.', day: '2026-02-19', mark: 8),
      Review('omar', 'TMDB', 'A bit too much waving of arms for me.', day: '2024-06-30', mark: 5),
    ]);

  // ---- services
  @override
  Future<bool> lookForNew() async => fresh != null;
  final _out = <String>{'1:1:4'};
  @override
  Set<String> get leftOut => _out;
  @override
  Future<List<Sort>> sorts(int service) async => const [
    Sort('1:0:1', 0, 'EN | NEWS', language: 'English', groups: ['News'], count: 48), Sort('1:0:2', 0, 'EN | SPORTS', language: 'English', groups: ['Sports'], count: 120), Sort('1:0:3', 0, 'FR | CINEMA', language: 'French', groups: ['Movies'], count: 36),
    Sort('1:0:5', 0, 'FR | INFO', language: 'French', groups: ['News'], count: 22), Sort('1:0:6', 0, 'KIDS', groups: ['Kids'], count: 14),
    Sort('1:1:1', 1, 'EN | CLASSICS', language: 'English', count: 210), Sort('1:1:2', 1, 'EN | HORROR', language: 'English', groups: ['Horror'], count: 96), Sort('1:1:3', 1, 'FR | COMEDIE', language: 'French', groups: ['Comedy'], count: 61),
    Sort('1:1:4', 1, 'AR | FILMS', language: 'Arabic', count: 33), Sort('1:2:1', 2, 'EN | DRAMA', language: 'English', groups: ['Drama'], count: 75), Sort('1:2:2', 2, 'FR | SERIES', language: 'French', count: 40),
  ];
  @override
  void leaveOut(Map<String, bool> out) { out.forEach((k, v) => v ? _out.add(k) : _out.remove(k)); notifyListeners(); }
  final _guides = <int, String>{}, _names = <int, String>{};
  String named(int service, String name) => _names[service] ?? name;
  @override
  void rename(int service, String name) { if (name.trim().isNotEmpty) _names[service] = name.trim(); notifyListeners(); }
  @override
  String guideLink(int service) => _guides[service] ?? '';
  @override
  Future<String?> useGuide(int service, String link) async {
    if (link.isNotEmpty && !link.startsWith('http')) return 'No guide could be read from this link.';
    _guides[service] = link;
    notifyListeners();
    return null;
  }
  @override
  bool fastest(int service) => choice('fastest:$service', 'true') == 'true';
  @override
  void useFastest(int service, bool on) => choose('fastest:$service', '$on');
  final _now = <int, String>{};
  @override
  String addressNow(int service) => _now[service] ?? services.firstWhere((s) => s.id == service).addresses.firstOrNull?.url ?? '';
  @override
  void useAddress(int service, String url) { _now[service] = url; choose('fastest:$service', 'false'); }

  // ---- keys
  @override
  Future<String?> useKey(String name, String key) async {
    if (name == 'tmdb.key' && key == 'wrong') return 'TMDB does not know this key. Copy the API key again.';
    choose(name, key.trim());
    return null;
  }
  @override
  Future<TraktSign> traktSign() async => const TraktSign('D', 'AB12CD34', 'https://trakt.tv/activate', Duration(seconds: 5), Duration(minutes: 10));
  int _asked = 0;
  @override
  Future<bool> traktTry(TraktSign sign) async { if (++_asked < 2) return false; choose('trakt.token', 'T'); return true; }
  @override
  void traktLeave() => choose('trakt.token', '');

  // ---- lists of one's own
  @override
  bool signedIn(String from) => choice(const {'trakt': 'trakt.token', 'mdblist': 'mdblist.key', 'simkl': 'simkl.token'}[from] ?? '', '').isNotEmpty;
  var _home = const <OwnList>[];
  @override
  List<OwnList> get onHome => _home;
  @override
  void putOnHome(List<OwnList> all) { _home = all; notifyListeners(); }
  @override
  Map<String, List<Item>> get ownRows => {for (final (i, l) in _home.indexed) l.key: Demo.films.skip(i * 2).take(7).toList()};
  @override
  Future<List<OwnList>> listsAt(String from) async => [for (final (id, n, c) in switch (from) {
    'trakt' => const [('watchlist', 'Watchlist', 0), ('recommended', 'Recommended', 0), ('me/rainy-days', 'Rainy days', 24), ('dee/silent', 'The best silent films', 61)],
    'mdblist' => const [('watchlist', 'Watchlist', 0), ('31', 'Old and good', 120)],
    _ => const [('plantowatch', 'Plan to watch', 0), ('watching', 'Watching', 0)] }) OwnList(from, id, n, count: c)];
  @override
  Future<OwnList> listBehind(String link) async => link.contains('/lists/') ? const OwnList('mdblist', 'dee/top-films', 'Top films', count: 50) : throw 'This is not the address of a list at Trakt, MDBList or TMDB.';
  @override
  Future<int> bringSeen(String from, {void Function(int done, int all)? tell}) async { tell?.call(3, 40); await Future<void>.delayed(const Duration(milliseconds: 600)); return 38; }
  final _rated = <String, int>{};
  @override
  int rated(Item item) => _rated[item.id] ?? 0;
  @override
  void rate(Item item, int mark) { mark == 0 ? _rated.remove(item.id) : _rated[item.id] = mark; notifyListeners(); }
  @override
  Future<TraktSign> simklSign() async => const TraktSign('D', 'QRST', 'https://simkl.com/pin', Duration(seconds: 5), Duration(minutes: 10));
  @override
  Future<bool> simklTry(TraktSign sign) async { choose('simkl.token', 'T'); return true; }
  @override
  void simklLeave() => choose('simkl.token', '');

  @override
  String backup() => '{"app":"couch-browser","version":1}';
  @override
  Future<void> restore(String text) async { if (!text.contains('couch-browser')) throw const FormatException('This is not a backup of LectusPlay.'); }
}
