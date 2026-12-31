import 'demo_casts.dart';
import 'demo_home.dart';

/// Photos and books that LectusPlay Home would have, for the sample app and the tests (lib/shelf.dart). The books are old enough to belong to everybody.
void demoShelf(DemoHome home, DateTime now, {bool long = false, bool empty = false}) {
  String at(DateTime d) => d.toIso8601String().substring(0, 19);
  final loved = <String, bool>{'p2': true}, reads = <String, Map<String, Object?>>{'b1': {'Part': 0, 'At': 0, 'Share': 120, 'Done': false}, 'b4': {'Part': 0, 'At': 0, 'Share': 640, 'Done': false}};
  final coast = long ? 'Sommerferien an der Ostseeküste, Fischereihafen Warnemünde' : 'Summer at the coast';
  const files = [('still-film.jpg', 1600, 900), ('film-9.jpg', 800, 1200), ('still-live.jpg', 1600, 900), ('still-show.jpg', 1600, 900), ('film-7.jpg', 800, 1200), ('show-502.jpg', 1200, 1200), ('show-500.jpg', 1600, 1000)];
  final photos = [for (var i = 0; i < 60; i++) () {
    final (f, w, h) = files[(i * 5 + i ~/ 7) % files.length];
    final d = now.subtract(Duration(days: i ~/ 7 + (i > 40 ? 400 : 0), minutes: i * 37));
    return <String, Object?>{'Id': 'p$i', 'Name': 'IMG_${1200 + i}.jpg', 'Type': i % 9 == 4 ? 'Video' : 'Photo', 'Width': w, 'Height': h, 'LectusTaken': at(d), 'ProductionYear': d.year, 'ImageTags': {'Primary': 't'}, 'Picture': 'assets/demo/$f', 'Album': i ~/ 7 % 2 == 0 ? coast : 'The old river', 'AlbumId': i ~/ 7 % 2 == 0 ? 'a1' : 'a2',
      'CameraMake': 'Linden', 'CameraModel': 'Linden 7', 'ExposureTime': .004, 'Aperture': 2.8, 'IsoSpeedRating': 100, 'FocalLength': 35, if (i % 9 == 4) 'RunTimeTicks': 420000000};
  }()];
  final albums = [for (final (i, (n, c, f)) in [(coast, 214, 'still-film.jpg'), ('The old river', 86, 'still-live.jpg'), ('Grandpa', 41, 'film-5.jpg'), ('Storms', 27, 'still-show.jpg'), ('Mornings', 65, 'show-502.jpg'), ('Garden', 1, 'show-501.jpg')].indexed)
    {'Id': 'a${i + 1}', 'Name': n, 'Type': 'PhotoAlbum', 'RecursiveItemCount': c, 'ImageTags': {'Primary': 't'}, 'Picture': 'assets/demo/$f'}];
  final books = [for (final (i, (n, by, year, heard, story)) in [
    ('Moby-Dick', 'Herman Melville', 1851, false, 'A sailor joins a whaling ship whose captain hunts one white whale, whatever it costs.'), ('Treasure Island', 'Robert Louis Stevenson', 1883, true, 'A boy finds a map, and pirates want it.'),
    (long ? 'Donaudampfschifffahrtsgesellschaftskapitänsgeschichten' : 'Dracula', long ? 'Maximilian von Hohenlohe-Waldenburg-Schillingsfürst' : 'Bram Stoker', 1897, false, ''), ('The Time Machine', 'H. G. Wells', 1895, false, 'He goes to the end of the world and comes back for dinner.'),
    ('Alice in Wonderland', 'Lewis Carroll', 1865, false, ''), ('Frankenstein', 'Mary Shelley', 1818, false, ''), ('Bartleby', 'Herman Melville', 1853, false, ''), ('Moby-Dick', 'Herman Melville', 1851, true, ''), ('Harbour plans', '', null, false, ''),
  ].indexed) <String, Object?>{'Id': 'b${i + 1}', 'Name': n, 'Type': heard ? 'AudioBook' : 'Book', 'ProductionYear': year, 'Overview': story, 'Genres': ['Novel'], 'Container': heard ? 'm4b' : i == 8 ? 'pdf' : i == 4 ? 'cbz' : 'epub', 'ImageTags': <String, Object>{}, 'People': [if (by.isNotEmpty) {'Name': by, 'Type': 'Author', 'Role': 'Author'}, if (heard) {'Name': 'Ines Calder', 'Type': 'Actor', 'Role': 'Reader'}],
    if (heard) 'RunTimeTicks': 270000000000, if (heard) 'Chapters': [for (var c = 0; c < 9; c++) {'Name': const ['The Old Sea-Dog', 'Black Dog', 'The Black Spot', 'The Sea Chest', 'The Blind Man', 'The Captain’s Papers', 'I Go to Bristol', 'The Spy-glass', 'Powder and Arms'][c], 'StartPositionTicks': c * 30000000000}]}];
  Map<String, Object?> told(Map<String, Object?> m) {
    final id = m['Id']! as String, r = reads[id];
    return {...m, 'UserData': {'IsFavorite': loved[id] ?? false, 'Played': r?['Done'] ?? false, if (id == 'b2') ...{'PlaybackPositionTicks': 95400000000, 'PlayedPercentage': 35.3} else if (r != null) 'PlayedPercentage': (r['Share']! as int) / 10}};
  }
  Map<String, Object?> page(List<Map<String, Object?>> l, Map<String, String> q) { final from = int.tryParse(q['startIndex'] ?? '') ?? 0, most = int.tryParse(q['limit'] ?? '') ?? 1000; return {'Items': [for (final m in l.skip(from).take(most)) told(m)], 'TotalRecordCount': l.length}; }

  Map<String, Object?> run(String t, [int s = 0, List<Object>? to]) => {'t': t, if (s > 0) 's': s, 'to': ?to};
  Map<String, Object?> p(String t) => {'kind': 'p', 'text': [run(t)]};
  final loomings = long
    ? [{'kind': 'h1', 'text': [run('Erstes Kapitel: Die Rindfleischetikettierungsüberwachungsaufgabenübertragung')], 'ids': ['k1']}, p('Als Gregor Samsa eines Morgens aus unruhigen Träumen erwachte, fand er sich in seinem Bett zu einem ungeheueren Ungeziefer verwandelt.'),
        for (var i = 0; i < 30; i++) p('Er lag auf seinem panzerartig harten Rücken und sah, wenn er den Kopf ein wenig hob, seinen gewölbten, braunen, von bogenförmigen Versteifungen geteilten Bauch, auf dessen Höhe sich die Bettdecke, zum gänzlichen Niedergleiten bereit, kaum noch erhalten konnte.')]
    : [{'kind': 'h1', 'text': [run('1. Loomings')], 'ids': ['k1']},
        {'kind': 'p', 'text': [run('Call me Ishmael. Some years ago, '), run('never mind how long precisely', 2), run(', having little or no money in my purse,'), run('1', 4, [1, 'note']), run(' and nothing particular to interest me on shore, I thought I would sail about a little and see the watery part of the world.')]},
        p('It is a way I have of driving off the spleen and regulating the circulation. Whenever I find myself growing grim about the mouth; whenever it is a damp, drizzly November in my soul, then, I account it high time to get to sea as soon as I can.'),
        p('There is nothing surprising in this. If they but knew it, almost all men in their degree, some time or other, cherish very nearly the same feelings towards the ocean with me.'), {'kind': 'hr'},
        {'kind': 'img', 'src': 'whale.jpg', 'wide': 1600, 'high': 900}, {'kind': 'li', 'mark': '•', 'deep': 1, 'text': [run('a purse without money')]}, {'kind': 'li', 'mark': '•', 'deep': 1, 'text': [run('a '), run('damp', 1), run(' November')]},
        for (var i = 0; i < 24; i++) p(const ['There now is your insular city of the Manhattoes, belted round by wharves as Indian isles by coral reefs. Commerce surrounds it with her surf. Right and left, the streets take you waterward.', 'Circumambulate the city of a dreamy Sabbath afternoon. Go from Corlears Hook to Coenties Slip, and from thence, by Whitehall, northward. What do you see? Posted like silent sentinels all around the town, stand thousands upon thousands of mortal men fixed in ocean reveries.'][i % 2])];
  final bag = [{'kind': 'h1', 'text': [run('2. The Carpet-Bag')], 'ids': ['k2']}, p('I stuffed a shirt or two into my old carpet-bag, tucked it under my arm, and started for Cape Horn and the Pacific.'), {'kind': 'p', 'ids': ['note'], 'text': [run('1. A purse is where the money was.')]}];
  int letters(List<Map<String, Object?>> l) => l.fold(0, (n, m) => n + ((m['text'] as List?) ?? const []).fold(0, (n, r) => n + ((r as Map)['t'] as String).runes.length));
  final parts = [loomings, bag];

  final casts = demoCasts(home, now, long: long);
  home.media = (method, uri, body) {
    if (!empty) { if (casts(method, uri, body) case final a?) return a; }
    final p = uri.pathSegments.skip(1).toList(), q = uri.queryParameters, kinds = (q['includeItemTypes'] ?? '').split(',');
    switch (p) {
      case ['UserViews']: return {'Items': [for (final k in const ['films', 'music', 'photos', 'books', 'audiobooks', 'podcasts']) {'LectusKind': k, 'LectusCount': empty ? 0 : 9}]};
      case ['UserFavoriteItems', final id]: loved[id] = method == 'POST'; return const <String, Object>{};
      case ['Items', 'Filters']: return {'Years': [now.year - 1, now.year - 2, now.year]};
      case ['Items', final id, 'Save']: return {'Url': '/media/Items/$id/Save/x/IMG.jpg', 'Name': 'IMG.jpg', 'Size': 9};
      case ['Items', final id, 'Read'] when method == 'POST': reads[id] = {...body! as Map<String, Object?>, 'Done': ((body as Map)['Share'] as int) >= 995}; return null;
      case ['Items', final id, 'Read'] when method == 'DELETE': reads.remove(id); return null;
      case ['Items', final id, 'Read']: return {'Pass': 'x', 'Place': ?reads[id], 'Picture': 'assets/demo/${id == 'b5' ? 'film-10.jpg' : 'still-film.jpg'}', 'Back': id == 'b5',
        ...id == 'b5' || id == 'b9' ? {'Kind': id == 'b5' ? 'cbz' : 'pdf', 'Pages': 24} : {'Kind': 'epub', 'Parts': parts.map(letters).toList(), 'Chapters': [{'Name': long ? 'Erstes Kapitel: Die Rindfleischetikettierungsüberwachungsaufgabenübertragung' : '1. Loomings', 'Part': 0, 'At': 'k1', 'Deep': 0}, {'Name': '2. The Carpet-Bag', 'Part': 1, 'At': '', 'Deep': 0}]}};
      case ['Items', _, 'Read', final n]: return parts[int.parse(n)];
      case ['Items', final id]: return told([...photos, ...albums, ...books].firstWhere((m) => m['Id'] == id));
      case ['Items'] when kinds.contains('PhotoAlbum'): return page([for (final a in albums) if (q['parentId'] == null) a], q);
      case ['Items'] when kinds.contains('Photo'): return page([for (final m in photos) if ((q['parentId'] ?? m['AlbumId']) == m['AlbumId'] && (q['years'] ?? '${m['ProductionYear']}') == '${m['ProductionYear']}' && (q['isFavorite'] == null || (loved[m['Id']] ?? false))) m], q);
      case ['Items'] when kinds.contains('Book'): return page([for (final m in books) if ((q['filters'] == null || (reads[m['Id']]?['Done'] == false || m['Id'] == 'b2')) && (q['person'] == null || '${m['People']}'.contains(q['person']!)) && '${m['Name']} ${m['People']}'.toLowerCase().contains((q['searchTerm'] ?? '').toLowerCase())) m], q);
      default: return {'Items': const <Object>[], 'TotalRecordCount': 0};
    }
  };
}
