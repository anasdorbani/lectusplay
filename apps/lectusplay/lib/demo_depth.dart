import 'data.dart';
import 'demo.dart';
import 'timeline.dart';

String _p(String n) => 'assets/demo/$n.jpg';

/// The samples for the pages in depth: "The Keeper’s Log" and "Metropolis" have everything, the others almost nothing.
mixin DemoDepth on Library {
  static const _s1 = [7.9, 8.0, 8.1, 7.7, 8.4, 8.6], _s2 = [8.2, 7.4, 9.1];
  static const _second = ['Back to the rock', 'The inspector', 'A light in the fog'];
  bool get _nothing => (this as Demo).empty || choice('discover', 'true') != 'true';

  static const cast = [
    Role('Ida Marsh', id: 'p1', part: 'The keeper'), Role('Tomas Reef', id: 'p2', part: 'Radio voice'), Role('Greta Holm', id: 'p3', part: 'The inspector'), Role('Osei Bram', id: 'p4', part: 'Boatman'),
    Role('Lena Vik', id: 'p5', part: 'Young Ida'), Role('Marta Sund', part: 'The mother'), Role('Marta Sund', job: 'director'), Role('Jon Aker', job: 'writer'), Role('Jon Aker', job: 'creator'), Role('Siv Nord', job: 'composer'),
  ];

  /// Season 2 is still going on.
  List<Episode> secondSeason(bool Function(String id) seen) => [for (final (i, n) in _second.indexed) Episode(id: 's2e${i + 1}', season: 2, number: i + 1, name: n, picture: _p('show-500${const [4, 0, 1][i]}'), date: DateTime(2026, 12, 12 + i * 7), minutes: 48 + i, part: seen('s2e${i + 1}') ? 1 : 0, rating: _s2[i],
    plot: 'Ida returns to the lamp and finds the door open. Somebody has written in the log while she was away, and the last page is missing.')];

  EpisodeFacts _told(int season, int n, String name) {
    final marks = season == 1 ? _s1 : _s2, mark = n <= marks.length ? marks[n - 1] : 0.0;
    return EpisodeFacts(season: season, number: n, name: name, date: season == 1 ? DateTime(2026, 10, 3 + (n - 1) * 7) : DateTime(2026, 12, 12 + (n - 1) * 7), minutes: 48, still: n > marks.length ? '' : _p('show-500${const [0, 1, 3, 4][n % 4]}'), marks: [if (mark > 0) Mark('TVmaze', '$mark', mark)]);
  }
  static const _firstNames = ['The first night', 'Fog warning', 'A fair wind', 'Northeaster', 'Eight bells', 'The long watch'];
  List<SeasonFacts> get _both => [
    SeasonFacts(1, about: 'The first winter on the rock.', date: DateTime(2026, 10, 3), ended: DateTime(2026, 11, 7), marks: const [Mark('TVmaze', '8.1', 8.1)], episodes: [for (var n = 1; n <= 6; n++) _told(1, n, _firstNames[n - 1])], from: const ['TVmaze (CC BY-SA)']),
    SeasonFacts(2, about: 'A second winter. The lamp is new, the radio is silent, and Ida is no longer sure that she is alone.', picture: _p('show-502'), date: DateTime(2026, 12, 12), marks: const [Mark('Rotten Tomatoes', '94%', 9.4), Mark('TVmaze', '8.2', 8.2)],
      episodes: [for (var n = 1; n <= 10; n++) _told(2, n, n <= 3 ? _second[n - 1] : 'Episode $n')], from: const ['TVmaze (CC BY-SA)', 'TMDB']),
  ];
  bool _full(Item i) => !_nothing && i.id == 'show-500';

  @override
  Stream<TitleFacts> facts(Item item) async* {
    if (_full(item)) {
      yield TitleFacts(age: '12', roles: cast, state: 'Running', awards: const [Award('Golden Lantern', year: 2026, of: 'Best show'), Award('Silver Reel', year: 2026, of: 'Ida Marsh'), Award('Harbour Prize', year: 2025, won: false, of: 'Best music')], languages: const ['Norwegian', 'English'], countries: const ['Norway'],
        companies: const ['Harbour TV'], music: const ['Siv Nord'], original: 'Fyrvokterens logg', next: NextEpisode(2, 4, DateTime(2027, 1, 2)), from: const ['Wikidata', 'TVmaze (CC BY-SA)', 'TMDB'], links: const [('Wikipedia', 'https://example.org/')]);
    } else if (!_nothing && item.id == 'film-1') {
      yield const TitleFacts(age: '6', roles: [Role('Brigitte Helm', id: 'p10', part: 'Maria, and the machine'), Role('Gustav Fröhlich', part: 'Freder'), Role('Alfred Abel', part: 'Joh Fredersen'), Role('Rudolf Klein-Rogge', part: 'Rotwang'), Role('Fritz Lang', job: 'director'), Role('Thea von Harbou', job: 'writer'), Role('Gottfried Huppertz', job: 'composer')],
        extras: [Extra('Trailer', id: 'x1', kind: 'trailer', seconds: 95, picture: 'assets/demo/still-film.jpg'), Extra('How the city was built', id: 'x2', kind: 'behind', seconds: 840, picture: 'assets/demo/show-5001.jpg'), Extra('A scene that was cut', id: 'x3', kind: 'deleted', seconds: 240, picture: 'assets/demo/show-5003.jpg'), Extra('The machine, a long talk about her', id: 'x4', kind: 'interview', seconds: 2460, picture: 'assets/demo/show-5004.jpg')],
        awards: [Award('Memory of the World', year: 2001)], languages: ['German'], countries: ['Germany'], places: ['Babelsberg'], cost: '5.3 million RM', companies: ['Ufa'], after: ['a novel by Thea von Harbou'], from: ['Wikidata', 'Wikipedia (CC BY-SA)', 'TMDB']);
    }
  }
  static final silent = Together('Silent cities', [Demo.films[0], Demo.films[2], Demo.films[7]], id: 'set-1', seconds: (95 + 149 + 93) * 60);
  @override
  Future<List<Together>> sets(Item item) async => !_nothing && silent.items.any((i) => i.id == item.id) ? [silent] : const [];
  @override
  Future<Playing> playExtra(Item item, Extra extra) async => Playing('', title: extra.name, note: item.name);

  /// The film whose server can do everything: small pictures along the line, chapters, and other sizes.
  static Extras more([int high = 0]) => Extras(makes: true, converted: high > 0, bits: 40000000, high: 2160, who: 'Home', chapters: const [(0, 'The city above'), (780000, 'The workers'), (1890000, 'The machine'), (3420000, 'The machine in her image'), (4930000, 'The flood'), (6320000, ''), (7870000, 'The cathedral')],
    timeline: Timeline(sheets: [for (var i = 0; i < 15; i++) _p(const ['still-film', 'show-5001', 'show-5003', 'show-5004', 'show-5000'][i % 5])], width: 320, height: 180, every: 600000, count: 15));
  @override
  Stream<List<SeasonFacts>> seasons(Item show) async* { if (_full(show)) yield _both; }
  @override
  Stream<SeasonFacts> season(Item show, int number) async* { if (_full(show) && number > 0 && number < 3) yield _both[number - 1]; }
  @override
  Stream<EpisodeFacts> episodeFacts(Item show, Episode e) async* {
    if (!_full(show) || e.season < 1 || e.season > 2) return;
    final f = _both[e.season - 1].episodes.where((x) => x.number == e.number).firstOrNull;
    if (f == null) return;
    yield EpisodeFacts(season: f.season, number: f.number, name: f.name, date: f.date, minutes: f.minutes, still: f.still, stills: f.still.isEmpty ? const [] : [f.still, _p('show-5001'), _p('show-5003'), _p('still-show')], marks: f.marks,
      guests: const [Role('Osei Bram', id: 'p4', part: 'The drowned man'), Role('Rut Lind', part: 'A voice on the radio'), Role('Per Dahl', part: 'The doctor')], directors: const ['Marta Sund'], writers: const ['Jon Aker', 'Siv Nord'], finale: e.season == 1 && e.number == 6 ? 'season' : '',
      reviews: f.marks.isEmpty ? const [] : const [Review('ada', 'Trakt', 'The boat scene alone is worth the season. Nobody speaks for ten minutes and I did not breathe either.', mark: 9), Review('omar', 'TMDB', 'Good, but the ending comes too early.', mark: 7)], from: const ['TVmaze (CC BY-SA)', 'TMDB']);
  }
  @override
  Stream<Somebody> somebody(Role r, Item item) async* {
    final s = Demo.showsAll, f = Demo.films;
    if (_nothing || r.name != 'Ida Marsh') return;
    yield Somebody(r.name, picture: _p('show-5003'), credit: 'Photo: A. Sample, CC BY-SA 4.0', born: '1984-03-02', bornIn: 'Stavanger', jobs: const ['actor', 'film director'], from: const ['Wikipedia (CC BY-SA)', 'Wikidata', 'TMDB'],
      about: 'Ida Marsh began on a small stage by the harbour and came to films late. She is known for parts that say little, and has directed two films of her own since 2019. She lives on an island, answers letters by hand, and has never owned a television.',
      awards: const [Award('Golden Lantern', year: 2026, of: 'The Keeper’s Log'), Award('Silver Reel', year: 2024, of: 'Downriver'), Award('Harbour Prize', year: 2020, won: false)],
      here: [(s[0], 'The keeper'), (s[2], 'Anna'), (f[1], 'A guest')],
      works: [Work('The Keeper’s Log', item: s[0], show: true, year: 2026, part: 'The keeper', jobs: const ['Actor'], marks: const [Mark('TMDB', '82%', 8.2)]), const Work('Downriver', year: 2024, part: 'Marit', jobs: ['Actor', 'Director'], marks: [Mark('TMDB', '77%', 7.7)]), Work('First Light', item: s[2], show: true, year: 2025, part: 'Anna', jobs: const ['Actor'], marks: const [Mark('TMDB', '74%', 7.4)]),
        const Work('The Last Ferry', year: 2019, jobs: ['Director', 'Writer'], marks: [Mark('TMDB', '69%', 6.9)]), const Work('Lamp and Storm', year: 2027, part: 'Herself', jobs: ['Actor'])]);
  }
}
