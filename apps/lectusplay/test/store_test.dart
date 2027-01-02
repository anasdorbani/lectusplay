import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:flutter/widgets.dart';
import 'package:lectusplay/browse.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/live_data.dart';
import 'package:lectusplay/releases.dart';
import 'package:lectusplay/screens/title.dart';
import 'package:lectusplay/shell.dart';
import 'package:lectusplay/sport_art.dart';

import 'look.dart';

/// The sample library, as full as one that is used every day: no row ends before the edge of the screen.
class Crowd extends Demo {
  Crowd({super.at});
  static const stations = [('Court Three', 'Sports', 0xFF8A3F6B), ('Track Live', 'Sports', 0xFF9A4A18), ('Pitch Two', 'Sports', 0xFF2B6A8F), ('Ring Side', 'Sports', 0xFF7A1428), ('Kino Modern', 'Movies', 0xFF45307A), ('Late Reel', 'Movies', 0xFF6B2340), ('Matinee', 'Movies', 0xFF8A6611), ('Family Reel', 'Movies', 0xFF2D7D6B),
    ('World Desk', 'News', 0xFF1F4E79), ('City Report', 'News', 0xFF4A5568), ('Wild Atlas', 'Documentaries', 0xFF3F6B2F), ('Deep Blue', 'Documentaries', 0xFF155E75), ('Makers', 'Documentaries', 0xFF8A4B2A), ('Cloud Nine', 'Kids', 0xFFB45309), ('Quiet Jazz', 'Music', 0xFF5B2AA0), ('Kitchen Six', 'General', 0xFF9F1239)];
  static List<Item> get _f => Demo.films;
  static List<Item> get _s => Demo.showsAll;
  /// All of [l], begun at [from]: no two rows look the same.
  static List<Item> _from(List<Item> l, int from, [int step = 1]) => [for (var i = 0; i < l.length; i++) l[(from + i * step) % l.length]];
  static const _on = ['Harbour City v Northgate', 'Evening news', 'Open final, set three', 'The Long Summer', 'The river at night', 'Grand Prix, first practice', 'Lakeside v Eastferry', 'Title fight: Hale v Brook', 'Night Harbour', 'Last Train to Vale', 'Two Umbrellas', 'Balloon Season', 'The day in an hour', 'City report live', 'Rivers of ice', 'What the reef hides', 'The boat builder', 'Cloud stories', 'Late session', 'Bread and salt'];
  @override
  List<Programme> programmes0(Channel c) {
    if (!c.id.startsWith('d')) return super.programmes0(c);
    final i = int.parse(c.id.substring(1)), a = now.subtract(Duration(minutes: 18 + i * 23 % 60));
    return [for (var k = 0; k < 6; k++) Programme(_on[(i + 5 + k * 7) % _on.length], a.add(Duration(minutes: k * 95)), a.add(Duration(minutes: k * 95 + 95)))];
  }
  @override
  List<Channel> get onNow => [for (final i in const [13, 2, 16, 10, 21, 4, 11, 18, 22, 14, 6, 9, 19, 1, 12, 20, 8]) Demo.all[i]];
  @override
  Future<List<Channel>> recent() async => [for (final i in const [4, 2, 9, 0, 14, 19, 10, 3, 17, 13, 23, 6, 12, 5]) Demo.all[i]];
  late final _go = [for (final (i, (show, at, part)) in const [(true, 0, .62), (false, 9, .35), (true, 6, .4), (false, 10, .8), (true, 4, .22), (false, 14, .55), (true, 12, .7), (false, 7, .84), (true, 9, .3), (false, 25, .15), (false, 4, .5), (true, 3, .9), (false, 20, .45), (true, 14, .5), (true, 7, .35), (false, 17, .66), (true, 10, .12), (true, 13, .75), (false, 12, .28), (true, 5, .48), (false, 22, .6), (true, 11, .2), (false, 2, .33)].indexed)
    Resume(show ? _s[at] : _f[at], part, show ? 'S${1 + i % 3} E${1 + i * 5 % 9}' : '${((1 - part) * _f[at].minutes!).round()} min left')];
  @override
  List<Resume> get resume => _go;
  late final _watched = [for (final (i, r) in _go.indexed) Been(r.item, now.subtract(Duration(hours: 3 + i * 9)), part: r.part, left: r.left),
    for (final (i, x) in [..._from(_f, 13, 5).take(12), ..._from(_s, 1, 3).take(10)].indexed) if (!_go.any((r) => r.item.id == x.id)) Been(x, now.subtract(Duration(days: 5 + i)), part: 1, done: true)];
  @override
  List<Been> get history => [..._watched.where((w) => w.done), ..._watched.where((w) => !w.done)];
  @override
  List<Latest> get latest => [for (final (i, x) in [_f[2], _s[4], _f[14], _f[9], _s[6], _f[25], _s[9], _f[0]].indexed) Latest(x, i == 1 || i == 4 ? 'New season' : 'Out now')];
  @override
  List<Item> get featured => [_f[2], _s[4], _f[14], _f[9]];
  @override
  List<Item> get top => [for (final i in const [14, 1, 0, 18, 4, 16, 7, 12, 8, 24]) _f[i]];
  @override
  List<Item> get awards => _from(_f, 17, 7);
  @override
  List<Item> get short => _from(_f, 5, 9).where((i) => i.minutes! < 110).toList();
  @override
  List<Item> get list => [for (var i = 0; i < _s.length; i++) ...[_f[(i * 3 + 1) % _f.length], _s[i]]];
  @override
  Future<List<Item>> items(Kind kind, {String? group, int from = 0, int count = 60}) async => _from(kind == Kind.movie ? _f : _s, kind == Kind.movie ? 15 : 8, 3).skip(from).take(count).toList();
  @override
  Future<Pageful> page(Kind kind, Ask ask, {int from = 0, int count = 60}) async { final l = _from(kind == Kind.movie ? _f : _s, kind == Kind.movie ? 20 : 5, 3); return Pageful(l.skip(from).take(count).toList(), l.length); }
  @override
  Future<List<Shelf>> shelves(Kind kind) async {
    final film = kind == Kind.movie, l = film ? _f : _s;
    return [Shelf('For you', note: 'Because you watched ${film ? 'The Long Summer' : 'The Keeper’s Log'}', items: _from(l, 11, film ? 5 : 3)), Shelf('Popular', items: _from(l, 6, film ? 7 : 5), ask: const Ask(all: true)), Shelf('Added lately', items: _from(l, 3, film ? 11 : 9), ask: const Ask(all: true, sort: 1)),
      for (final (i, k) in (film ? const ['Adventure', 'Mystery', 'Science fiction', 'Comedy', 'Family'] : const ['Drama', 'Mystery', 'Comedy', 'Documentary']).indexed) Shelf(k, items: [...l.where((x) => x.genre == k.toLowerCase()), ..._from(l, i * 4, film ? 9 : 7).where((x) => x.genre != k.toLowerCase())], ask: Ask(all: true, kind: Group(k, k)))];
  }
  @override
  Future<List<Item>> similar(Item item) async => _from(item.kind == Kind.movie ? _f : _s, 5, 7).where((i) => i.id != item.id).toList();
  @override
  Future<List<Together>> sets(Item item) async => [Together('By the water', [for (final i in const [0, 3, 6, 9, 19, 20, 17, 11, 5, 12]) _f[i]], id: 'set-1', seconds: 60000)];
  @override
  Stream<TitleFacts> facts(Item item) async* {
    Extra x(String name, String id, String kind, int seconds, String art) => Extra(name, id: id, kind: kind, seconds: seconds, picture: _f.firstWhere((f) => f.poster.endsWith('/$art.jpg')).wide);
    yield TitleFacts(age: '12', roles: const [Role('Ada Marsh', part: 'Ines'), Role('Ines Vale', part: 'Ada'), Role('Tomas Reef', part: 'The pilot'), Role('Greta Holm', part: 'The harbour master'), Role('Osei Bram', part: 'Boatman'), Role('Lena Vik', part: 'Young Ines'), Role('Jon Hale', part: 'The collector'), Role('Mia Frost', part: 'The mother'), Role('Omar Said', part: 'The diver'), Role('Ruth Calder', part: 'The teacher'), Role('Siv Nord', job: 'composer'), Role('Jon Aker', job: 'director')],
      extras: [x('Trailer', 'x1', 'trailer', 95, 'tide'), x('Rowing for forty days', 'x2', 'behind', 840, 'boats'), x('A scene that was cut', 'x3', 'deleted', 240, 'storm'), x('The drowned coast', 'x4', 'behind', 1260, 'ice'), x('Two sisters, one boat', 'x5', 'interview', 1460, 'summer'), x('The sound of water', 'x6', 'behind', 620, 'salt'), x('How the fog was made', 'x7', 'behind', 480, 'bridge')]);
  }
  @override
  List<Coming> get soon => [for (final (i, (name, art, genre)) in const [('The Long Tide', 'tide', 'drama'), ('Downriver', 'hollow', 'adventure'), ('Lamp and Storm', 'storm', 'mystery'), ('The Last Express', 'train', 'comedy'), ('Under the Pier', 'boats', 'family'), ('Second Comet', 'comet', 'science fiction'), ('The Salt Crane', 'salt', 'drama'), ('Lights of Mara', 'lanterns', 'adventure')].indexed)
    Coming(id: i + 1, name: name, wide: _f.firstWhere((f) => f.poster.endsWith('/$art.jpg')).wide, genre: genre, date: DateTime(2027, 1, 9 + i * 7), bell: i == 1, about: 'Two sisters row the length of a drowned coast.')];
  @override
  List<Tonight> get tonight { final d = DateTime(now.year, now.month, now.day, 21); return [for (final (i, c) in const [4, 13, 14, 15, 16, 7, 8, 1, 6, 0].indexed) if (_f[(i * 5 + 3) % _f.length] case final f) Tonight(Demo.all[c], Programme(f.name, d.add(Duration(minutes: 5 + i * 20)), d.add(Duration(minutes: 5 + i * 20 + f.minutes!))), f)]; }

  /// One team or two, the league, the sport, the hour from now on, the minute, on how many channels.
  static const played = [('Harbour City', 'Northgate', 'Cup, quarter-final', 'Football', -1, 0, 3), ('Redmoor', 'Saint Alba', 'League', 'Football', 0, 0, 2), ('Lakeside', 'Eastferry', 'League', 'Basketball', 0, 0, 2), ('Harbour Grand Prix', '', 'First practice', 'Racing', 0, 15, 1), ('Hale', 'Brook', 'Title fight', 'Boxing', 0, 30, 2), ('Vale Rovers', 'Calder', 'Cup', 'Football', -1, 30, 2), ('Ferry Lights', 'Hollin Hill', 'League', 'Basketball', -1, 45, 1), ('Marsh', 'Lindqvist', 'Open final', 'Tennis', -1, 0, 2),
    ('Westmere', 'Arden', 'League', 'Football', 1, 0, 2), ('Northgate', 'Redmoor', 'League', 'Football', 1, 15, 2), ('Kell Harbour', 'Oakline', 'Cup', 'Football', 1, 30, 1), ('Saint Alba', 'Lakeside', 'League', 'Basketball', 1, 15, 2), ('Eastferry', 'Kell Comets', 'League', 'Basketball', 1, 45, 1), ('Night of the Coast Run', '', 'Second stage', 'Racing', 2, 0, 1), ('Reef', 'Calder', 'Quarter-final', 'Tennis', 1, 30, 1), ('Sund', 'Aker', 'Quarter-final', 'Tennis', 2, 0, 1),
    ('Hollin Hill', 'Redmoor', 'Cup', 'Football', 2, 0, 2), ('Calder', 'Harbour City', 'League', 'Football', 18, 30, 3), ('Hollin Hill', 'Lakeside', 'League', 'Basketball', 19, 0, 1), ('Arden', 'Vale Rovers', 'League', 'Football', 20, 45, 2), ('Oakline', 'Westmere', 'Cup', 'Football', 22, 0, 2), ('Harbour Grand Prix', '', 'Qualifying', 'Racing', 20, 0, 1), ('Kell Comets', 'Ferry Lights', 'League', 'Basketball', 23, 0, 1)];
  @override
  Future<List<Game>> matches() async {
    final l = [for (final c in samples) if (c.group == 'Sports') c], hour = DateTime(now.year, now.month, now.day, now.hour);
    return [for (final (i, (a, b, league, sport, h, m, n)) in played.indexed) if (hour.add(Duration(hours: h, minutes: m)) case final t) Game(a, b, league: league, sport: sport, start: t, stop: t.add(const Duration(hours: 2, minutes: 50)),
      on: [for (var j = 0; j < n; j++) Airing(l[(i + j) % l.length], Programme(b.isEmpty ? a : '$a v $b', t, t.add(const Duration(hours: 2, minutes: 50))))])];
  }
}

/// The pictures for Google Play and the App Store. Every title, team and picture in them is made up. Only docs/store/make.py runs this.
void main() {
  final from = Platform.environment['STUDIO'], store = Platform.environment['STORE'] != null && from != null;
  const films = [('tide', 'The Far Tide', 2026, 'drama', 'Two sisters row the length of a drowned coast.'), ('valley', 'Copper Valley', 2024, 'western', 'A surveyor finds a town that is on no map.'),
    ('north', 'Northlight', 2025, 'adventure', 'A night flight loses its way above the ice.'), ('city', 'Night Harbour', 2026, 'thriller', 'One ship too many is moored in the port.'), ('moons', 'Paper Moons', 2025, 'science fiction', 'A farm on a small world gets a visitor.'),
    ('dunes', 'The Glass Desert', 2023, 'adventure', 'A caravan follows an old map.'), ('ice', 'Under Ice', 2024, 'documentary', 'A winter at the edge of a glacier.'), ('train', 'Last Train to Vale', 2025, 'mystery', 'Somebody got on and nobody got off.'),
    ('orchard', 'Red Orchard', 2022, 'family', 'Three brothers and one apple tree.'), ('summer', 'The Long Summer', 2026, 'comedy', 'Nothing happens, and then it does.')];
  String at(String n) => 'file:$from/$n';

  Library made() {
    final more = jsonDecode(File('$from/titles.json').readAsStringSync()) as Map<String, dynamic>;
    List<(String, String, int, String, String, double)> told(String k) => [for (final x in (more[k] as List).cast<Map<String, dynamic>>()) (x['id'], x['name'], x['year'], x['genre'], x['plot'], (x['rating'] as num).toDouble())];
    final all = [for (final (i, f) in films.indexed) (f.$1, f.$2, f.$3, f.$4, f.$5, const [7.9, 7.4, 8.1, 7.6, 8.3][i % 5]), ...told('films')];
    final ids = [for (final f in Demo.films) f.id], shows = [for (final f in Demo.showsAll) f.id];
    final m = [for (final (i, (id, name, year, genre, plot, rating)) in all.indexed) Item(id: i < ids.length ? ids[i] : 'film-$id', kind: Kind.movie, name: name, poster: at('$id.jpg'), wide: at('$id-wide.jpg'), year: year, genre: genre, rating: rating, minutes: 82 + i * 17 % 61, plot: plot,
      versions: Demo.films[i % ids.length].versions, quality: i.isEven ? '4K' : 'Full HD', languages: 'EN')];
    final few = [for (final (i, (id, name, year, genre, plot, rating)) in [('keeper', 'The Keeper’s Log', 2024, 'drama', 'Alone on a rock with a lamp and a radio, a keeper writes down everything the sea brings.', 8.2), ('rain', 'A House of Rain', 2025, 'drama', 'A town learns what the river took.', 7.8), ('dawn', 'First Light', 2026, 'drama', 'A harbour town before dawn.', 7.5), ...told('shows')].indexed)
      Item(id: i < shows.length ? shows[i] : 'show-$id', kind: Kind.show, name: name, poster: at('$id.jpg'), wide: at('$id-wide.jpg'), year: year, genre: genre, seasons: 1 + (i * 2 + 1) % 4, rating: rating, plot: plot, versions: const [Version('a', 'English, Full HD')])];
    Demo.films..clear()..addAll(m);
    Demo.showsAll..clear()..addAll(few);
    if (!Demo.all.any((c) => c.id == 'd0')) {
      for (final (i, (name, group, color)) in Crowd.stations.indexed) { Demo.all.add(Channel(id: 'd$i', name: name, number: 11 + i, color: color, group: group, region: 'English')); }
    }
    sportArt.told.addAll({
      'Harbour City v Northgate': SportLook(one: 0xFF123A7A, two: 0xFF8A6611), 'Redmoor v Saint Alba': SportLook(one: 0xFF7A1428, two: 0xFF1F5A3E),
      'Lakeside v Eastferry': SportLook(one: 0xFF4A2A7A, two: 0xFF9A4A18),
      });
    return Crowd(at: DateTime(2026, 12, 28, 20, 59))..choose('livefirst', 'true');
  }

  test('a copy from a store keeps films of one\u2019s own servers, and nothing of a TV service or a playlist', () async {
    expect([for (final k in const ['home', 'folder', 'jellyfin', 'emby', 'plex', 'xtream', 'm3u', 'file', 'link', '']) Downs.ownServer(k)], [for (var i = 0; i < 10; i++) i < 5]);
    expect([await Releases(mine: '1', system: 'ios').shop(), await Releases(mine: '1', system: 'linux').shop(), await Releases(mine: '1', system: 'macos', receipt: false).shop(), await Releases(mine: '1', system: 'macos', receipt: true).shop()], [true, false, false, true]);
  });

  const sizes = [('play-phone', Size(360, 720), 3.0), ('play-tablet', Size(1280, 800), 2.0), ('iphone', Size(440, 956), 3.0), ('iphone-duo', Size(669, 951), 3.0), ('ipad', Size(1032, 1376), 2.0), ('mac', Size(1440, 900), 2.0)];
  for (final (n, s, sharp) in sizes) {
    testWidgets(n, (t) async {
      final lib = made();
      Future<void> load() async { for (var i = 0; i < 10; i++) { await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 120))); await t.pump(const Duration(milliseconds: 100)); } }
      final pages = <(String, Widget)>[('1-home', const Shell()), ('2-live', const Shell(start: 1)), ('3-movies', const Shell(start: 2)), ('4-shows', const Shell(start: 3)), ('5-film', TitleScreen(Demo.films[0]))];
      for (final (name, page) in pages) { await look(t, 'store/$n-$name', s, library: lib, home: page, then: load, sharp: sharp); await t.pumpWidget(const SizedBox()); await t.pump(const Duration(seconds: 1)); }
    }, skip: !store);
  }
}
