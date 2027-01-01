import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:flutter/widgets.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/scores.dart';
import 'package:lectusplay/screens/title.dart';
import 'package:lectusplay/shell.dart';
import 'package:lectusplay/sport_art.dart';

import 'look.dart';

/// The pictures for Google Play and the App Store. Every title, team and picture in them is made up. Only docs/store/make.py runs this.
void main() {
  final from = Platform.environment['STUDIO'], store = Platform.environment['STORE'] != null && from != null;
  const films = [('tide', 'The Far Tide', 2026, 'drama', 'Two sisters row the length of a drowned coast.'), ('valley', 'Copper Valley', 2024, 'western', 'A surveyor finds a town that is on no map.'),
    ('north', 'Northlight', 2025, 'adventure', 'A night flight loses its way above the ice.'), ('city', 'Night Harbour', 2026, 'thriller', 'One ship too many is moored in the port.'), ('moons', 'Paper Moons', 2025, 'science fiction', 'A farm on a small world gets a visitor.'),
    ('dunes', 'The Glass Desert', 2023, 'adventure', 'A caravan follows an old map.'), ('ice', 'Under Ice', 2024, 'documentary', 'A winter at the edge of a glacier.'), ('train', 'Last Train to Vale', 2025, 'mystery', 'Somebody got on and nobody got off.'),
    ('orchard', 'Red Orchard', 2022, 'family', 'Three brothers and one apple tree.'), ('summer', 'The Long Summer', 2026, 'comedy', 'Nothing happens, and then it does.')];
  String at(String n) => 'file:$from/$n';

  Library made() {
    Demo.films.setAll(0, [for (final (i, (id, name, year, genre, plot)) in films.indexed) Item(id: Demo.films[i].id, kind: Kind.movie, name: name, poster: at('$id.jpg'), wide: at('$id-wide.jpg'), year: year, genre: genre, rating: i == 0 ? null : const [7.9, 7.4, 8.1, 7.6, 8.3][i % 5], minutes: 96 + i * 7, plot: plot, versions: Demo.films[i].versions, quality: i.isEven ? '4K' : 'Full HD', languages: 'EN')]);
    Demo.showsAll.setAll(0, [for (final (i, (id, name, plot)) in const [('keeper', 'The Keeper’s Log', 'Alone on a rock with a lamp and a radio, a keeper writes down everything the sea brings.'), ('rain', 'A House of Rain', 'A town learns what the river took.'), ('dawn', 'First Light', 'A harbour town before dawn.')].indexed)
      Item(id: Demo.showsAll[i].id, kind: Kind.show, name: name, poster: at('$id.jpg'), wide: at('$id-wide.jpg'), year: 2024 + i, genre: 'drama', seasons: 2 - i % 2, rating: const [8.2, 7.8, 7.5][i], plot: plot, versions: const [Version('a', 'English, Full HD')])]);
    sportArt.told.addAll({
      'Harbour City v Northgate': SportLook(home: at('badge-harbour.png'), away: at('badge-northgate.png'), back: at('pitch-wide.jpg'), one: 0xFF123A7A, two: 0xFF8A6611), 'Redmoor v Saint Alba': SportLook(home: at('badge-redmoor.png'), away: at('badge-saintalba.png'), one: 0xFF7A1428, two: 0xFF1F5A3E),
      'Lakeside v Eastferry': SportLook(home: at('badge-lakeside.png'), away: at('badge-eastferry.png'), one: 0xFF4A2A7A, two: 0xFF9A4A18), 'Harbour Grand Prix': SportLook(back: at('race-wide.jpg')),
      'Northgate v Redmoor': SportLook(home: at('badge-northgate.png'), away: at('badge-redmoor.png')), 'Calder v Harbour City': SportLook(home: at('badge-calder.png'), away: at('badge-harbour.png')), 'Saint Alba v Lakeside': SportLook(home: at('badge-saintalba.png'), away: at('badge-lakeside.png')), 'Vale v Calder': SportLook(home: at('badge-vale.png'), away: at('badge-calder.png'))});
    scores.told.addAll({'Harbour City v Northgate': const Score(state: 'in', minute: "67'", league: 'Premier Division', home: '2', away: '1'), 'Redmoor v Saint Alba': const Score(state: 'in', minute: "21'", league: 'League', home: '0', away: '0')});
    return Demo(at: DateTime(2026, 12, 28, 20, 59))..choose('livefirst', 'true');
  }

  const sizes = [('play-phone', Size(360, 720), 3.0), ('play-tablet', Size(1280, 800), 2.0), ('iphone', Size(440, 956), 3.0), ('ipad', Size(1032, 1376), 2.0), ('mac', Size(1440, 900), 2.0)];
  for (final (n, s, sharp) in sizes) {
    testWidgets(n, (t) async {
      final lib = made();
      Future<void> load() async { for (var i = 0; i < 10; i++) { await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 120))); await t.pump(const Duration(milliseconds: 100)); } }
      final pages = <(String, Widget)>[('1-home', const Shell()), ('2-live', const Shell(start: 1)), ('3-movies', const Shell(start: 2)), ('4-shows', const Shell(start: 3)), ('5-film', TitleScreen(Demo.films[0]))];
      for (final (name, page) in pages) { await look(t, 'store/$n-$name', s, library: lib, home: page, then: load, sharp: sharp); await t.pumpWidget(const SizedBox()); await t.pump(const Duration(seconds: 1)); }
    }, skip: !store);
  }
}
