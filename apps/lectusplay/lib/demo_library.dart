import 'data.dart';
import 'demo.dart';
import 'demo_home.dart';

/// What the library of a LectusPlay Home would answer its admin, and another server that moves over, for the sample app and the tests (lib/library_admin.dart, lib/moving.dart).
void demoLibrary(DemoHome home, DateTime now, List<Person> people, {bool calm = false}) {
  Map<String, Object?> folder(String id, String name, String kind, int count, {String? path, bool there = true, bool fixed = false}) => {'id': id, 'name': name, 'path': path ?? '/media/${name.toLowerCase()}', 'kind': kind, 'there': there, 'count': count, 'fixed': fixed};
  final folders = [folder('films', 'Movies', 'films', 1240, fixed: true), folder('f2', 'Shows', 'shows', 186), folder('f3', 'Our videos', 'home', 312, path: '/media/videos'), folder('f4', 'Music', 'music', 4210), folder('f5', 'Photos', 'photos', 18300), folder('f6', 'Old disk', 'films', 88, path: '/mnt/old', there: false)];
  final settings = <String, Object?>{'language': 'en', 'country': 'DE', 'outside': true, 'nfo': false, 'tmdb': false, 'others': false, 'sets': true, 'themes': false, 'before': ''};
  final films = Demo.films, unsure = [
    if (!calm) for (final (i, (file, name, year)) in const [('gen_1926_final2.mkv', 'The General', 1926), ('Metro polis.avi', 'Metro polis', 0), ('dvd_rip_07.mkv', 'Dvd rip', 0)].indexed) {'id': 'u$i', 'kind': i == 2 ? 'show' : 'movie', 'name': name, 'year': year, 'picture': films.firstWhere((f) => f.wide.isNotEmpty).wide, 'file': 'in/$file', 'folder': 'films'},
  ];
  Map<String, Object?> found(Item i) => {'from': 'wikidata', 'key': i.id, 'name': i.name, 'year': i.year ?? 0, 'about': i.plot, 'picture': i.poster};
  final hand = <String, Object?>{'name': 'The General'};
  var files = [for (final (id, way, label, size) in const [('x1', 'in/gen_1926_final2.mkv', 'English, 4K', 24000000000), ('x2', 'General/general.fr.mkv', 'French, Full HD', 6100000000), ('x3', 'in/engineer_short.mkv', 'English, HD', 1050000000)]) {'id': id, 'way': way, 'label': label, 'size': size, 'edition': ''}];
  var chosen = 0;
  Object? item([Object? _]) => {
    'id': 'a1', 'kind': 'movie', 'name': 'The General', 'year': 1926, 'about': 'A railway engineer chases his stolen locomotive across enemy lines, and finds the girl who would not speak to him on board.', 'genres': ['Comedy', 'Adventure'], 'age': '6', ...hand,
    'picture': films[1].poster, 'files': files, 'from': {'name': hand.containsKey('name') ? 'hand' : 'outside', 'year': hand.containsKey('year') ? 'hand' : 'name', 'about': hand.containsKey('about') ? 'hand' : 'outside', 'genres': 'outside', 'age': 'outside'}, 'joined': false};
  final places = {'/': ['home', 'media', 'mnt'], '/media': ['movies', 'music', 'shows'], '/media/movies': ['4K', 'Classics', 'For children', 'Holidays', 'Silent films', 'Westerns']};
  // Moving over: a server with five people, and a run that goes on a little with every look.
  final there = [for (final (i, (name, movies, episodes)) in const [('sam', 214, 0), ('noor', 0, 1020), ('alexander', 88, 0), ('grandma', 31, 0), ('guest', 0, 0)].indexed) {
    'id': 'p$i', 'name': name, 'admin': i == 0, 'off': false, 'picture': false, 'films': movies, 'episodes': episodes, 'last': '', 'limits': <String, Object>{},
    'choice': i < people.length && i < 3 ? {'is': {'who': people[i].id}} : i == 3 ? {'new': {'name': 'Grandma', 'face': '', 'color': '', 'kids': false}} : 'leave'}];
  var on = false, over = false, share = 0.0;
  Map<String, Object?> state() => {'on': on, 'done': over, 'words': on ? (share < 1 ? there[0]['name'] : there[1]['name']) : '', 'why': '', 'collections': over ? 31 : 0, 'problems': <String>[],
    'people': [if (on || over) for (final (i, p) in there.take(4).indexed) {'id': p['id'], 'name': p['name'], 'who': i < people.length ? people[i].id : '', 'seen': over ? const [214, 1020, 88, 31][i] : 0, 'places': over ? i : 0, 'hearts': over ? 53 : 0, 'lists': over ? 3 : 0, 'left': 0, 'share': over ? 1 : (share - i).clamp(0, 1)}]};
  home.answers.addAll({
    'GET /v1/library': (_) => {'folders': folders, 'settings': settings, 'scan': calm ? {'on': false, 'last': now.subtract(const Duration(hours: 17)).millisecondsSinceEpoch ~/ 1000} : {'on': true, 'folder': 'films', 'done': 412, 'of': 1240, 'words': 'Reading what is in the files', 'last': now.subtract(const Duration(hours: 17)).millisecondsSinceEpoch ~/ 1000},
      'counts': {'movies': 1240, 'shows': 186, 'episodes': 9412, 'videos': 312, 'songs': 4210, 'photos': 18300, 'unsure': unsure.length}},
    for (final MapEntry(key: at, value: l) in {'': places['/']!, ...places}.entries) 'GET /v1/library/places?path=${Uri.encodeQueryComponent(at)}': (_) => {'path': at.isEmpty ? '/' : at, 'up': at.length < 2 ? '' : at.lastIndexOf('/') == 0 ? '/' : at.substring(0, at.lastIndexOf('/')), 'folders': [for (final n in l) {'name': n, 'path': '${at.length < 2 ? '' : at}/$n'}]},
    'GET /v1/library/places': (_) => {'path': '/media/movies/4K', 'up': '/media/movies', 'folders': <Object>[]},
    'POST /v1/library/folders': (b) { final m = b! as Map; folders.add(folder('n${folders.length}', '${m['name']}', '${m['kind']}', 0, path: '${m['path']}')); return folders.last; },
    for (var i = 0; i < 9; i++) ...{
      'PUT /v1/library/folders/f$i': (b) { folders.firstWhere((f) => f['id'] == 'f$i').addAll((b! as Map).cast()); return <String, Object>{}; },
      'DELETE /v1/library/folders/f$i': (_) { folders.removeWhere((f) => f['id'] == 'f$i'); return <String, Object>{}; },
    },
    'POST /v1/library/scan': (_) => <String, Object>{},
    'PUT /v1/library/settings': (b) { final m = (b! as Map).cast<String, Object?>(); settings.addAll({...m, if (m['tmdb'] case final String k) 'tmdb': k.isNotEmpty}); return <String, Object>{}; },
    'GET /v1/library/unsure': (_) => {'items': unsure},
    for (final u in ['a1', 'u0', 'u1', 'u2']) ...{
      'GET /v1/library/match/$u': (_) => {'found': [for (final i in films.skip(1).take(5)) found(i)]},
      'POST /v1/library/match/$u': (_) { unsure.removeWhere((x) => x['id'] == u); return <String, Object>{}; },
    },
    'GET /v1/library/item/a1': item,
    'PUT /v1/library/item/a1': (b) { for (final e in (b! as Map).cast<String, Object?>().entries) { e.value == null ? hand.remove(e.key) : hand[e.key] = e.value; } return <String, Object>{}; },
    'GET /v1/library/pictures/a1': (_) => {'pictures': [for (final (n, i) in films.skip(1).take(6).indexed) {'url': '$n', 'show': i.poster, 'chosen': n == chosen, 'credit': n == chosen ? 'Poster: public domain, from Wikimedia Commons' : ''}]},
    'GET /v1/library/pictures/a1?kind=backdrop': (_) => {'pictures': [for (final (n, i) in films.skip(1).take(4).indexed) {'url': '$n', 'show': n.isEven ? films.firstWhere((f) => f.wide.isNotEmpty).wide : i.poster, 'chosen': n == 0, 'credit': ''}]},
    'GET /v1/library/pictures/a1?kind=logo': (_) => {'pictures': <Object>[]},
    'PUT /v1/library/pictures/a1': (b) { chosen = int.tryParse('${(b! as Map)['url']}') ?? 0; return <String, Object>{}; },
    'POST /v1/library/join': (_) => <String, Object>{},
    'POST /v1/library/part': (b) { files = [for (final f in files) if (!((b! as Map)['files'] as List).contains(f['id'])) f]; return <String, Object>{}; },
    'GET /v1/converter': (_) => {'tools': {'version': '7.1', 'probe': true}, 'testing': false, 'getting': {'on': false, 'part': 0, 'words': ''}, 'report': {'version': '7.1', 'hardware': 'vaapi', 'words': <String>[]}, 'settings': {'most_at_once': 4, 'most_away': 20000000, 'later': 'night'}, 'going': <Object>[]},
    'PUT /v1/converter': (_) => <String, Object>{}, 'POST /v1/converter/test': (_) => <String, Object>{}, 'POST /v1/converter/get': (_) => <String, Object>{},
    'GET /v1/moving': (_) { if (on) { share += .35; if (share >= 4) { on = false; over = true; } } return state(); },
    'POST /v1/moving/look': (b) => {'kind': 'jellyfin', 'address': (b! as Map)['address'], 'id': 'o', 'name': 'Old shelf', 'version': '12.4.0', 'code': true},
    'POST /v1/moving/login': (_) => <String, Object>{}, 'POST /v1/moving/code': (_) => {'code': '482913', 'page': ''}, 'GET /v1/moving/code': (_) => {'done': false},
    'GET /v1/moving/people': (_) => {'kind': 'jellyfin', 'name': 'Old shelf', 'people': there, 'cannot': ['Passwords: everybody chooses a new one or a PIN.'], 'unfinished': null, 'last': 0,
      'folders': [for (final (id, name, have, seen) in const [('l1', 'Films', 'films', true), ('l2', 'Shows', 'f2', true), ('l3', 'Westerns', null, true), ('l4', 'Old disk', null, false)]) {'id': id, 'name': name, 'kind': 'films', 'paths': ['/media/${name.toLowerCase()}'], 'have': have, 'there': seen}]},
    'GET /v1/moving/amounts': (_) => {'hearts': 214, 'lists': 12, 'collections': 31},
    'POST /v1/moving/start': (_) { on = true; over = false; share = 0; return state(); },
    'POST /v1/moving/stop': (_) { on = false; return <String, Object>{}; },
    'DELETE /v1/moving': (_) { on = over = false; return <String, Object>{}; },
    'GET /v1/moving/left': (_) => {'left': [
      {'what': 'film', 'name': 'The 39 Steps', 'year': 1935, 'why': 'missing', 'words': 'It is not in your folders.', 'whose': [{'name': 'Sam', 'act': {'seen': {'pos': 0, 'len': 5160, 'done': true, 'when': DateTime(2025, 5, 3).millisecondsSinceEpoch}}, 'list': ''}]},
      {'what': 'film', 'name': 'Charade', 'year': 1963, 'why': 'missing', 'words': 'It is not in your folders.', 'whose': [{'name': 'Noor', 'act': {'seen': {'pos': 4320, 'len': 6780, 'done': false, 'when': 1}}, 'list': ''}]},
      {'what': 'film', 'name': 'Carnival of Souls', 'year': 1962, 'why': 'several', 'words': 'Several titles have this name.', 'whose': [{'name': '', 'act': null, 'list': 'For Halloween'}]},
      {'what': 'film', 'name': 'Gulliver’s Travels', 'year': 1939, 'why': 'missing', 'words': 'It is not in your folders.', 'whose': [{'name': 'Alex', 'act': {'loved': {'when': 1}}, 'list': ''}]},
    ]},
  });
}
