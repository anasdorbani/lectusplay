import 'data.dart';
import 'demo_home.dart';

/// What a LectusPlay Home that looks after itself would answer, for the sample app and the tests (lib/care.dart). All names are invented or free.
void demoCare(DemoHome home, DateTime now, List<Person> people, {bool calm = false}) {
  int t(Duration ago) => now.subtract(ago).millisecondsSinceEpoch;
  String day(int ago) { final d = DateTime(now.year, now.month, now.day - ago); return '${d.year}-${'${d.month}'.padLeft(2, '0')}-${'${d.day}'.padLeft(2, '0')}'; }
  Person who(int i) => people[i % people.length];
  final off = <String>{}, admins = {people.first.id};
  final copies = <Map<String, Object?>>[
    {'id': 'c1', 'made': t(const Duration(hours: 17, minutes: 59)), 'why': 'week', 'version': '0.4.0', 'bytes': 8400000},
    {'id': 'c2', 'made': t(const Duration(days: 4, hours: 2)), 'why': 'update', 'version': '0.3.0', 'bytes': 8100000},
    {'id': 'c3', 'made': t(const Duration(days: 7, hours: 18)), 'why': 'week', 'version': '0.3.0', 'bytes': 7900000},
    {'id': 'c4', 'made': t(const Duration(days: 15)), 'why': 'hand', 'version': '0.3.0', 'bytes': 7700000, 'broken': true},
  ];
  final keys = <Map<String, Object?>>[{'id': 'k1', 'name': 'Garden screen', 'rights': ['now'], 'made': t(const Duration(days: 30)), 'used': t(const Duration(days: 3))}];
  final hooks = <Map<String, Object?>>[{'id': 'h1', 'name': 'Hallway light', 'form': 'plain', 'to': '192.168.1.40', 'events': ['plays', 'stops'], 'on': true, 'last': {'at': t(const Duration(minutes: 45)), 'ok': calm, 'words': calm ? '' : 'Nobody answers at 192.168.1.40.'}}];
  Map<String, Object?> plug(String id, String name, String about, String to, List<String> can, List<String> may, {bool on = true, String words = ''}) =>
    {'id': id, 'name': name, 'version': '1.0', 'about': about, 'to': to, 'can': can, 'may': may, 'on': on, 'paused': words.isNotEmpty, 'last': {'at': t(const Duration(minutes: 12)), 'ok': words.isEmpty, 'words': words}};
  final plugins = <Map<String, Object?>>[
    plug('p1', 'Evening films', 'One row of short films for tonight.', '192.168.1.40', ['events', 'people', 'rows', 'about'], ['events', 'rows']),
    plug('p2', 'Lamps', 'Dims the light when a film starts.', '192.168.1.41', ['events'], ['events'], words: calm ? '' : 'Nobody answers.'),
  ];
  final guests = <Map<String, Object?>>[
    {'id': 'g1', 'item': 'a1', 'name': 'Metropolis', 'by': people.first.id, 'until': t(const Duration(days: -4)), 'most': 3, 'opened': t(const Duration(hours: 5)), 'seen': 1, 'now': 0},
    {'id': 'g2', 'item': 'a2', 'name': 'The Cabinet of Dr. Caligari', 'by': people.first.id, 'until': t(const Duration(days: -1)), 'most': 1, 'seen': 0, 'now': 0},
  ];
  var weekly = true, folder = '', number = 9;
  var own = <String, Object?>{'address': '', 'on': false, 'proxies': <String>[], 'refused': null};
  Object? copied([Object? _]) => {'copies': copies, 'weekly': weekly, 'folder': folder, 'at': folder.isEmpty ? '/data/copies' : folder, 'there': true, 'words': '', 'problem': ''};
  Map<String, Object?> log(Duration ago, String kind, String what, String words, [String todo = '', bool bad = false]) => {'t': t(ago), 'kind': kind, 'what': what, 'words': words, 'todo': todo, 'bad': bad};
  final entries = [
    log(const Duration(hours: 1), 'library', 'new', 'Two movies are new: Nosferatu and The Kid.'),
    log(const Duration(hours: 3), 'people', 'joined', '${who(1).name} signed in on a new tablet.'),
    if (!calm) log(const Duration(hours: 9), 'library', 'folder_gone', 'The folder “Films” cannot be found.', 'Is its disk switched on?', true),
    log(const Duration(hours: 18), 'backup', 'copied', 'A copy was made by itself.'),
    log(const Duration(days: 1, hours: 2), 'home', 'started', 'LectusPlay Home 0.4.0 started.'),
    log(const Duration(days: 3), 'recordings', 'recorded', 'Recorded: Evening concert.'),
  ];
  Object? away() => {'state': own['on'] == true ? 'own' : 'home', 'next': own['on'] == true ? '' : 'get_here', 'tailscale': {'stands': 'on', 'name': 'home'}, 'own': own,
    'addresses': [{'at': '192.168.1.20', 'kind': 'home'}, {'at': '100.101.2.3:18333', 'kind': 'tailscale'}, if (own['address'] != '') {'at': own['address'], 'kind': 'own'}],
    'devices': [{'id': 'd1', 'name': 'Phone of ${who(1).name}', 'kind': 'phone', 'way': 'used', 'used': t(const Duration(days: 1))}, {'id': 'd2', 'name': 'Laptop', 'kind': 'computer', 'way': 'ready'}, {'id': 'd3', 'name': 'Living room', 'kind': 'tv', 'way': 'home'}]};
  home.answers = {
    'GET /v1/care': (_) => {'name': home.name, 'version': '0.4.0', 'since': t(const Duration(days: 1))},
    'GET /v1/care/watched': (_) => {
      'now': calm ? [] : [
        {'who': who(1).id, 'person': who(1).name, 'device': 'Living room', 'name': 'Metropolis', 'sub': '', 'live': false, 'way': 'direct', 'at': 3400, 'length': 9180, 'paused': false},
        {'who': who(2).id, 'person': who(2).name, 'device': 'Phone, away', 'name': 'The Lighthouse', 'sub': 'S1 E3 First light', 'live': false, 'way': 'converted', 'at': 600, 'length': 2700, 'paused': false},
      ],
      'days': [for (final (i, m) in const [150, 0, 310, 95, 240, 420, 645, 200, 180, 90, 240, 300, 380, 290].indexed) if (m > 0) {'day': day(i), 'people': [
        for (final (n, share) in const [(0, .5), (1, .3), (2, .2)]) if (!off.contains(who(n).id)) {'who': who(n).id, 'person': who(n).name, 'minutes': (m * share).round(), 'titles': [{'name': const ['Metropolis', 'The Lighthouse', 'News at eight'][(i + n) % 3], 'sub': const ['', 'S1 E3 First light', 'Channel One'][(i + n) % 3], 'minutes': (m * share).round()}]}]}],
      'off': [...off]},
    'PUT /v1/care/watched': (b) { off..clear()..addAll([...(b! as Map)['off'] as List].cast()); return {'off': [...off]}; },
    'DELETE /v1/care/watched': (_) => <String, Object>{},
    'GET /v1/care/log': (_) => {'entries': entries, 'more': false},
    'GET /v1/care/log?kind=bad&count=60': (_) => {'entries': [for (final e in entries) if (e['bad'] == true) e], 'more': false},
    'GET /v1/care/help': (_) => {'name': 'LectusPlay help.txt', 'text': 'LectusPlay Home 0.4.0, Linux\nUp for 1 day\n1 folder cannot be found'},
    'GET /v1/care/disks': (_) => {'disks': [{'place': 'data', 'state': 'good', 'free': 412000000000, 'all': 1000000000000}, {'place': 'recordings', 'state': calm ? 'good' : 'low', 'free': 31000000000, 'all': 4000000000000}]},
    'GET /v1/care/copies': copied,
    'POST /v1/care/copies': (_) { copies.insert(0, {'id': 'n${number++}', 'made': now.millisecondsSinceEpoch, 'why': 'hand', 'version': '0.4.0', 'bytes': 8400000}); return copied(); },
    'PUT /v1/care/copies': (b) { final m = b! as Map; weekly = m['weekly'] as bool? ?? weekly; folder = m['folder'] as String? ?? folder; return copied(); },
    for (final c in [...copies]) ...{
      'DELETE /v1/care/copies/${c['id']}': (_) { copies.remove(c); return copied(); },
      'POST /v1/care/copies/${c['id']}/file': (_) => {'at': '/v1/care/file/x', 'name': 'LectusPlay.lectusplay', 'bytes': 8400000},
      'POST /v1/care/copies/${c['id']}/back': (_) => <String, Object>{},
    },
    'POST /v1/care/bring': (_) => {'at': '/v1/care/bring/x'},
    'POST /v1/care/bring/x': (_) { copies.insert(0, {'id': 'b1', 'made': t(const Duration(days: 40)), 'why': 'brought', 'version': '0.4.0', 'bytes': 8000000}); return copies.first; },
    'GET /v1/care/keys': (_) => {'keys': keys, 'rights': [{'id': 'now', 'words': 'See what plays now'}, {'id': 'read', 'words': 'See the library'}, {'id': 'play', 'words': 'Play, stop and change'}, {'id': 'all', 'words': 'Everything, as an admin'}]},
    'POST /v1/care/keys': (b) { keys.add({'id': 'k2', ...(b! as Map).cast<String, Object?>(), 'made': now.millisecondsSinceEpoch}); return {'id': 'k2', 'key': 'lp_7Gk2mXq9Vt4sR8nW3bYz6cHd'}; },
    'DELETE /v1/care/keys/k1': (_) { keys.removeWhere((k) => k['id'] == 'k1'); return <String, Object>{}; },
    'GET /v1/plugins': (_) => {'plugins': plugins, 'rights': [for (final (id, words) in const [('events', 'Hear what happens'), ('people', 'Know who it was'), ('rows', 'Put rows on Home'), ('about', 'Fill in what is missing')]) {'id': id, 'words': words}]},
    'POST /v1/plugins': (_) { plugins.add(plug('p3', 'Film notes', 'Writes a few words about old films.', '192.168.1.42', ['people', 'rows', 'about'], [], on: false)); return {...plugins.last, 'secret': 'b7Qm2xVd9'}; },
    for (final id in const ['p1', 'p2', 'p3']) ...{
      'PUT /v1/plugins/$id': (b) { final p = plugins.firstWhere((p) => p['id'] == id)..addAll((b! as Map).cast()); if ((b as Map)['on'] != null) p['paused'] = false; return p; },
      'DELETE /v1/plugins/$id': (_) { plugins.removeWhere((p) => p['id'] == id); return <String, Object>{}; },
      'POST /v1/plugins/$id/again': (_) => plugins.firstWhere((p) => p['id'] == id)..addAll({'paused': false, 'last': {'at': t(Duration.zero), 'ok': true, 'words': ''}}),
      'POST /v1/plugins/$id/secret': (_) => {'secret': 'n4Tz8cKw1'},
    },
    'GET /v1/care/hooks': (_) => {'hooks': hooks, 'events': [for (final (id, words) in const [('plays', 'Somebody starts a movie'), ('stops', 'Somebody stops'), ('new', 'Something new is in the library'), ('recorded', 'A recording is ready'), ('record_failed', 'A recording did not work'), ('asks', 'A device wants to join'), ('disk', 'A disk is nearly full'), ('problem', 'Something went wrong')]) {'id': id, 'words': words}]},
    'POST /v1/care/hooks': (b) { hooks.add({'id': 'h2', ...(b! as Map).cast<String, Object?>()..remove('key')..remove('url'), 'to': '192.168.1.50', 'on': true}); return {'id': 'h2', 'secret': 'q8Zr5tLw'}; },
    'PUT /v1/care/hooks/h1': (b) { hooks.first.addAll((b! as Map).cast()); return <String, Object>{}; },
    'DELETE /v1/care/hooks/h1': (_) { hooks.removeWhere((h) => h['id'] == 'h1'); return <String, Object>{}; },
    'POST /v1/care/hooks/h1/test': (_) => {'ok': true, 'words': ''},
    'GET /v1/guests': (_) => {'guests': guests},
    'POST /v1/guests': (b) { final m = b! as Map; guests.insert(0, {'id': 'g3', 'item': m['item'], 'name': 'New', 'by': people.first.id, 'until': now.add(Duration(days: m['days'] as int)).millisecondsSinceEpoch, 'most': m['most'], 'seen': 0, 'now': 0}); return {'id': 'g3', 'link': 'http://192.168.1.20:18333/g/8mVx2Qn7', 'outside': own['on'], 'until': 0, 'most': m['most']}; },
    for (final g in const ['g1', 'g2', 'g3']) 'DELETE /v1/guests/$g': (_) { guests.removeWhere((x) => x['id'] == g); return <String, Object>{}; },
    for (final p in people) 'PUT /v1/admins/${p.id}': (b) { (b! as Map)['admin'] == true ? admins.add(p.id) : admins.remove(p.id); return {'admins': [...admins]}; },
    'GET /v1/away': (_) => away(),
    'PUT /v1/away': (b) { own = {...own, ...((b! as Map)['own'] as Map).cast<String, Object?>()}; return away(); },
    'POST /v1/playing': (_) => <String, Object>{},
  };
}
