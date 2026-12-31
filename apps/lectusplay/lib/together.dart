import 'dart:async';
import 'dart:math';

import 'package:flutter/foundation.dart';

import 'follow.dart';
import 'home_sync.dart' show Homes, NoHome;
import 'thing.dart';

/// Somebody in a room, with the device they watch on.
typedef Along = ({String who, String device, String name, String state});

/// Somebody asks this person to watch too.
typedef RoomAsk = ({String room, String from, Thing title, List<String> people});

/// A room as Home tells it.
class TheRoom {
  TheRoom._(this.id, this.title, this.want, this.place, this.waits, this.people, this.asked, this.saidN, this.saidWho, this.saidWhat);
  static TheRoom? read(Object? j) {
    if (j is! Map) return null;
    final title = Thing.read(j['title']), said = j['said'] is Map ? j['said'] as Map : const {};
    if (title == null || '${j['id'] ?? ''}'.isEmpty) return null;
    return TheRoom._('${j['id']}', title, j['want'] == true, Place(at: _n(j['at']), when: _n(j['when']), runs: j['runs'] == true, step: _n(j['step'])), _l(j['waits']),
      [for (final p in j['people'] as List? ?? const []) if (p is Map) (who: '${p['who']}', device: '${p['device']}', name: '${p['name'] ?? ''}', state: '${p['is']}')], _l(j['asked']), _n(said['n']), '${said['who'] ?? ''}', '${said['what'] ?? ''}');
  }
  static int _n(Object? v) => v is num && v.isFinite ? v.toInt().clamp(0, 1 << 50) : 0;
  static List<String> _l(Object? v) => [for (final x in v as List? ?? const []) '$x'];
  final String id;
  final Thing title;

  /// What the button shows. With it and a [place] that does not run, the room waits for those in [waits].
  final bool want;
  final Place place;
  final List<String> waits, asked;
  final List<Along> people;

  /// What somebody did last; another number is something new.
  final int saidN;
  final String saidWho, saidWhat;
}

/// Watching together (docs/home.md): the room this device is in, who asks, and the clock of Home. The player follows it (screens/player_room.dart).
class Rooms extends ChangeNotifier {
  Rooms(this.home, this.who);
  static final _all = Expando<Rooms>();
  static Rooms of(Object library, Homes home, String Function() who) => _all[library] ??= Rooms(home, who);

  /// In a browser Home says by itself what is new.
  static final pushed = StreamController<Map<dynamic, dynamic>>.broadcast(sync: true);

  final Homes home;
  final String Function() who;
  TheRoom? room;
  List<RoomAsk> asks = const [];
  final clock = HomeClock();
  final _run = Stopwatch()..start();
  int _mark = 0, _turn = 0;
  bool _front = false;

  /// Home can do this, and has screens as well. Null until it was asked.
  bool? can;

  /// Whether somebody else could ask at all.
  bool Function() others = () => true;
  StreamSubscription<Object>? _heard;
  Timer? _clocks;


  /// Another clock, for tests.
  @visibleForTesting
  static int Function()? time;

  /// By a clock that nobody sets meanwhile.
  int get here => time?.call() ?? _run.elapsedMilliseconds;
  int get now => here + clock.ahead;
  String _at(String path, [String more = '']) => '/v1/together$path?${more.isEmpty ? '' : '$more&'}who=${Uri.encodeQueryComponent(who())}';

  /// The app is in front, or no longer. Someone who is in a room goes on hearing of it.
  void front(bool yes) { if (_front == yes) return; _front = yes; again(); }

  /// Somebody else watches now, or the Home is another one.
  void again() { _turn++; _mark = 0; unawaited(_listen()); }

  Future<void> _listen() async {
    final mine = _turn;
    if (kIsWeb) _heard ??= pushed.stream.listen((v) => take(v));
    var failed = 0, first = true;
    while (mine == _turn && home.joined && (_front || room != null)) {
      try {
        final j = await home.request('GET', first ? _at('') : _at('', 'mark=$_mark'));
        if (mine != _turn) return;
        can = true; failed = 0; first = false;
        take(j);
        // A browser hears it by itself. Where nobody else lives, nobody asks.
        if (kIsWeb || room == null && !others()) return;
      } on NoHome catch (e) {
        if (mine != _turn) return;
        if (const {'path', 'own', 'right', 'gone'}.contains(e.code)) { can = e.code != 'path' && e.code != 'gone'; _set(null, const []); return; }
        // Home was started anew or is away: everybody watches on alone.
        first = true; _mark = 0;
        if (++failed == 4) _set(null, const []);
        await Future<void>.delayed(Duration(seconds: min(failed * 2, 20)));
      } catch (_) { return; }
    }
  }

  /// A whole view, from wherever it comes. One that was overtaken on its way does not count.
  void take(Object? j) {
    if (j is! Map) return;
    final mark = TheRoom._n(j['mark']), r = TheRoom.read(j['room']);
    if (mark < _mark) return;
    _mark = mark;
    _set(r, [for (final a in j['asks'] as List? ?? const []) if (a is Map) if (Thing.read(a['title']) case final t?) (room: '${a['room']}', from: '${a['from']}', title: t, people: TheRoom._l(a['people']))]);
  }

  void _set(TheRoom? r, List<RoomAsk> l) {
    final had = room;
    room = r; asks = l;
    if (r != null && had == null) { unawaited(_hear()); } else if (r == null) { _clocks?.cancel(); _clocks = null; }
    notifyListeners();
  }

  /// Compares the clocks: three times at the start, then once a minute.
  Future<void> _hear() async {
    _clocks?.cancel(); _clocks = Timer.periodic(const Duration(minutes: 1), (_) => _tick());
    for (var i = 0; i < 3 && room != null; i++) { await _tick(); }
  }
  Future<void> _tick() async {
    final sent = here;
    try { if (await home.request('GET', '/v1/together/now') case {'now': final num n}) { clock.heard(sent, n.toInt(), here); notifyListeners(); } } catch (_) { /* the next time */ }
  }

  Future<void> _do(String path, [Object? body]) async => take(await home.request('POST', _at(path), body ?? const <String, Object>{}));

  /// Begins a room and asks these people.
  Future<void> begin(Thing title, Duration at, Iterable<String> ask) async { await _do('', {'title': title.json, 'at': at.inMilliseconds, 'ask': [...ask]}); again(); }
  Future<void> join(String id) async { await _do('/$id/in'); again(); }
  Future<void> no(String id) => _do('/$id/no');

  /// Says something in the room this device is in. What was too late is told by the view that comes; a room that is over is left.
  Future<void> say(String what, [Map<String, Object?> body = const {}]) async {
    final r = room;
    if (r == null) return;
    try { await _do('/${r.id}/$what', body); } on NoHome catch (e) {
      if (e.code == 'room' && room?.id == r.id) { _set(null, asks); } else if (e.code == 'step') { again(); } else if (what != 'am') { rethrow; }
    }
  }
  Future<void> leave() async { final r = room; if (r == null) return; _set(null, asks); try { await _do('/${r.id}/out'); } on NoHome { /* it hears nothing of this device any more */ } }

  @override
  void dispose() { _turn++; _heard?.cancel(); _clocks?.cancel(); super.dispose(); }
}
