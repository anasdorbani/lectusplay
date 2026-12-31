import 'home_sync.dart';
import 'library_admin.dart';

/// Moving over from another server: what the pages in lib/screens/moving*.dart ask of LectusPlay Home (`/v1/moving`, apps/home/moving/src/lib.rs). Names and passwords go straight to it and are kept nowhere.

String _s(Object? v) => v is String ? v : '';
int _n(Object? v) => v is num ? v.toInt() : 0;

/// A server that answered.
class OldServer {
  OldServer(Answer m) : kind = _s(m['kind']), name = _s(m['name']), address = _s(m['address']), code = m['code'] == true;
  final String kind, name, address;

  /// It can be opened with a code instead of a password.
  final bool code;
  String get called => switch (kind) { 'emby' => 'Emby', 'plex' => 'Plex', _ => 'Jellyfin' };
}

/// Somebody there. [choice] is who that seems to be here, as the plan wants it.
class OldPerson {
  OldPerson(this.raw) : id = _s(raw['id']), name = _s(raw['name']), last = _s(raw['last']), films = _n(raw['films']), episodes = _n(raw['episodes']), picture = raw['picture'] == true, choice = raw['choice'];
  final Answer raw;
  final String id, name, last;
  final int films, episodes;
  final bool picture;
  final Object? choice;
}

/// A library there, and what Home can do with it: [have] is the folder it is already, [there] that Home sees all of its folders.
class OldFolder {
  OldFolder(Answer m) : id = _s(m['id']), name = _s(m['name']), have = _s(m['have']), kind = m['kind'] is String ? FolderKind.of(_s(m['kind'])) : null, there = m['there'] == true, paths = [for (final p in m['paths'] is List ? m['paths'] as List : const []) '$p'];
  final String id, name, have;
  final FolderKind? kind;
  final bool there;
  final List<String> paths;
}

class OldHouse {
  OldHouse(Answer m) : name = _s(m['name']), people = [for (final p in rowsOf(m['people'])) OldPerson(p)], folders = [for (final f in rowsOf(m['folders'])) OldFolder(f)], cannot = [for (final x in m['cannot'] is List ? m['cannot'] as List : const []) '$x'],
    unfinished = m['unfinished'] is Map ? rowOf(m['unfinished']) : null, last = _n(m['last']);
  final String name;
  final List<OldPerson> people;
  final List<OldFolder> folders;
  final List<String> cannot;

  /// The plan of a run that did not come to its end.
  final Answer? unfinished;

  /// When the last one ended, 0 for never.
  final int last;
}

class Came {
  Came(Answer m) : name = _s(m['name']), who = _s(m['who']), seen = _n(m['seen']), places = _n(m['places']), hearts = _n(m['hearts']), lists = _n(m['lists']), left = _n(m['left']), share = m['share'] is num ? (m['share'] as num).toDouble().clamp(0, 1) : 0;
  final String name, who;
  final int seen, places, hearts, lists, left;
  final double share;
}

class MoveState {
  MoveState(Answer m) : on = m['on'] == true, done = m['done'] == true, words = _s(m['words']), why = _s(m['why']), people = [for (final p in rowsOf(m['people'])) Came(p)], collections = _n(m['collections']), problems = [for (final x in m['problems'] is List ? m['problems'] as List : const []) '$x'];
  final bool on, done;
  final String words, why;
  final List<Came> people;
  final int collections;
  final List<String> problems;
  int sum(int Function(Came) of) => people.fold(0, (a, p) => a + of(p));
}

/// A title that is not in the folders of this home (yet).
class NotHere {
  NotHere(Answer m) : name = _s(m['name']), year = _n(m['year']), words = _s(m['words']), whose = [for (final w in rowsOf(m['whose'])) _whose(w)];
  final String name, words;
  final int year;

  /// "Sam saw it on 3 May 2025", "Noor, 41 min left", one for each.
  final List<String> whose;

  static const _months = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
  static String _whose(Answer w) {
    final who = _s(w['name']), list = _s(w['list']), act = rowOf(w['act']);
    if (list.isNotEmpty) return 'In “$list”';
    if (act['loved'] is Map) return 'Favourite of $who';
    final s = rowOf(act['seen']), t = _n(s['when']), part = w['season'] is num && w['number'] is num ? 'S${_n(w['season'])} E${_n(w['number'])}' : 'it';
    if (s.isNotEmpty && s['done'] != true) { final left = ((_n(s['len']) - _n(s['pos'])) / 60).ceil(); return left > 0 ? '$who, $left min left' : '$who began $part'; }
    if (t <= 0) return who.isEmpty ? '' : '$who saw $part';
    final d = DateTime.fromMillisecondsSinceEpoch(t);
    return '$who saw $part on ${d.day} ${_months[d.month - 1]} ${d.year}';
  }
}

class Moving {
  const Moving(this.home);
  final Homes home;
  Future<Answer> _ask(String method, String path, [Object? body]) async => rowOf(await home.request(method, '/v1/moving$path', method == 'GET' ? null : body ?? const <String, Object>{}));

  Future<OldServer> look(String address) async => OldServer(await _ask('POST', '/look', {'address': address}));
  Future<void> login(String name, String password) => _ask('POST', '/login', {'name': name, 'password': password});

  /// What to type into an app that is signed in there; [coded] says when that was done.
  Future<String> code() async => _s((await _ask('POST', '/code'))['code']);
  Future<bool> coded() async => (await _ask('GET', '/code'))['done'] == true;
  Future<OldHouse> people() async => OldHouse(await _ask('GET', '/people'));

  /// How many favourites, playlists and collections. It may take a while.
  Future<(int, int, int)> amounts() async { final m = await _ask('GET', '/amounts'); return (_n(m['hearts']), _n(m['lists']), _n(m['collections'])); }
  Future<MoveState> start(Answer plan) async => MoveState(await _ask('POST', '/start', plan));
  Future<MoveState> state() async => MoveState(await _ask('GET', ''));
  Future<void> stop() => _ask('POST', '/stop');
  Future<List<NotHere>> left() async => [for (final x in rowsOf((await _ask('GET', '/left'))['left'])) NotHere(x)];

  /// Forgets who signed in there.
  Future<void> leave() => _ask('DELETE', '');
}
