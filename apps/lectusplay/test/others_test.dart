import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/demo_home.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/home_sync.dart';
import 'package:lectusplay/main.dart';
import 'package:lectusplay/parts.dart';
import 'package:lectusplay/screens/options.dart';
import 'package:lectusplay/screens/play_on.dart';
import 'package:lectusplay/screens/player.dart';
import 'package:lectusplay/screens/remote_now.dart';
import 'package:lectusplay/shell.dart';
import 'package:lectusplay/thing.dart';
import 'package:lectusplay/together.dart';
import 'package:material_ui/material_ui.dart';

import 'look.dart';

const film = Item(id: '77:1:00aa11bb22cc33dd', kind: Kind.movie, name: 'Metropolis', poster: 'assets/demo/metropolis.jpg', wide: '', year: 1927, minutes: 149, genre: 'sci-fi', versions: [Version('77:1:00aa11bb22cc33dd', 'HD')]);
const evening = Item(id: '77:2:thelighthouse', kind: Kind.show, name: 'The Lighthouse', poster: 'assets/demo/keeper.jpg', year: 2019, seasons: 1);
final parts = [for (var n = 1; n < 4; n++) Episode(id: 'aaaabbbbccccddd$n', season: 1, number: n, name: 'Night $n', picture: '', minutes: 40)];

/// The time of the test, which goes only with its pumps.
int clocked() => TestWidgetsFlutterBinding.instance.clock.now().millisecondsSinceEpoch;

/// A Home with other screens and one room, as this device sees it. It says at once what is new.
class Others extends DemoHome {
  Others() { answers = {'GET /v1/together/now': (_) => {'now': clocked()}, 'GET /v1/guests': (_) => {'guests': <Object>[]}}; }
  final screens = <Map<String, Object?>>[
    {'id': 'tv', 'way': 'dlna', 'name': 'Living room', 'maker': 'Umber', 'model': 'Umber Q7', 'sound_only': false, 'apple': false, 'now': null},
    {'id': 'bed', 'way': 'dlna', 'name': 'Bedroom', 'maker': 'Umber', 'model': '', 'sound_only': false, 'apple': false, 'now': {'state': 'playing', 'who': '3', 'item': 0, 'ms': 1000, 'items': [{'id': 'x', 'title': 'The General', 'line': '1926', 'ms': 9000000, 'sort': 'film'}]}},
    {'id': 'kitchen', 'way': 'chromecast', 'name': 'Kitchen', 'maker': '', 'model': 'Chromecast', 'sound_only': false, 'apple': false, 'now': null},
    {'id': 'study', 'way': 'airplay', 'name': 'Study', 'maker': '', 'model': '', 'sound_only': false, 'apple': true, 'now': null},
    {'id': 'bath', 'way': 'dlna', 'name': 'Speaker in the bath', 'maker': '', 'model': '', 'sound_only': true, 'apple': false, 'now': null},
  ];
  Map<String, Object?>? plays, room;
  String noor = '', alex = '';
  List<Map<String, Object?>> asks = [];
  int mark = 0, n = 0;
  var _news = Completer<void>();
  final told = <(String, Object?)>[];
  void push() { mark++; n++; final c = _news; _news = Completer(); c.complete(); }
  Object _view() => jsonDecode(jsonEncode({'mark': mark, 'now': 0, 'room': room, 'asks': asks})) as Object;
  Object _there() => jsonDecode(jsonEncode({...?plays, 'n': n})) as Object;

  @override
  Future<dynamic> request(String method, String path, [Object? body]) async {
    final u = Uri.parse(path), p = u.pathSegments;
    if (path.startsWith('/v1/together/now') || !path.startsWith('/v1/together') && !path.startsWith('/v1/screens')) return super.request(method, path, body);
    if (method == 'POST') { told.add((u.path, jsonDecode(jsonEncode(body)))); final w = wrong; wrong = null; if (w != null) throw w; }
    if (p[1] == 'screens') {
      if (p.length == 2) return jsonDecode(jsonEncode({'screens': screens, 'looking': false}));
      if (p.last == 'play') {
        final l = (body! as Map)['items'] as List;
        plays = {'screen': p[2], 'name': screens.firstWhere((s) => s['id'] == p[2])['name'], 'state': 'playing', 'volume': .45, 'who': '0', 'item': 0, 'ms': (body as Map)['from'], 'length': 149 * 60000, 'words': null,
          'items': [for (final i in l) {'id': (i as Map)['item'] ?? i['id'], 'title': 'Metropolis', 'line': '1927', 'ms': 149 * 60000, 'sort': 'film', 'words': [{'name': 'English', 'language': 'eng'}]}]};
        n++; return _there();
      }
      if (p.last == 'tell') { if ((body! as Map)['do'] == 'pause') plays!['state'] = 'paused'; if ((body as Map)['do'] == 'to') plays!['ms'] = body['to']; if (body['do'] == 'stop') plays!['state'] = 'ended'; n++; return _there(); }
      if (u.queryParameters['since'] == '$n') await _news.future;
      return _there();
    }
    if (method == 'GET') { if (u.queryParameters['mark'] == '$mark') await _news.future; return _view(); }
    final b = body! as Map;
    if (p.length == 2) { room = one(b['title'] as Map, at: b['at'] as int, asked: [...b['ask'] as List]); mark++; return _view(); }
    switch (p.last) {
      case 'pause': room = {...room!, 'want': false, 'runs': false, 'at': b['at']};
      case 'go': room = {...room!, 'want': true, 'runs': true, 'when': clocked()};
      case 'to': room = {...room!, 'at': b['at'], 'when': clocked(), 'step': (room!['step'] as int) + 1};
      case 'title': room = {...room!, 'title': b['title'], 'at': 0, 'when': clocked(), 'step': (room!['step'] as int) + 1};
      case 'out': room = null;
      case 'in': room = one(asks.first['title']! as Map); asks = [];
      case 'no': asks = [];
      case 'ask': room = {...room!, 'asked': b['ask']};
      case 'am': return _view();
    }
    mark++;
    return _view();
  }

  /// Who is in it, as Home would tell.
  Map<String, Object?> one(Map<dynamic, dynamic> title, {int at = 0, List<Object?> asked = const [], bool runs = true, List<String> waits = const []}) => {
    'id': 'r1', 'title': title, 'want': true, 'at': at, 'when': clocked(), 'runs': runs, 'step': 1, 'waits': waits, 'asked': asked, 'said': {'n': 1, 'who': '0', 'what': 'in'},
    'people': [{'who': '0', 'device': 'a', 'name': 'Living room', 'is': 'in'}, {'who': noor, 'device': 'b', 'name': 'Phone', 'is': 'in'}, {'who': alex, 'device': 'c', 'name': 'Tablet', 'is': waits.isEmpty ? 'in' : 'loading'}],
  };
}

class House extends Demo implements HomeHost {
  House() : home = Others(), super(at: DateTime(2026, 12, 28, 20, 59)) {
    savePerson(me.but(name: 'Sam', face: 'popcorn', color: 'Purple'));
    for (final (n, f, c) in const [('Noor', 'tomcat', 'Pink'), ('Alex', 'bones', 'Teal'), ('Kids', 'grob', 'Yellow')]) { savePerson(Person(name: n, face: f, color: c)); }
    (home.screens[1]['now']! as Map)['who'] = people.last.id;
    home..noor = people[1].id..alex = people[2].id;
  }
  @override
  final Others home;
  final seen = <(String, int)>[];
  @override
  String sidOf(int service) => service == 77 ? 'abcdefabcdefabcd' : super.sidOf(service);
  @override
  List<Service> get services => [...super.services, const Service(id: 77, name: 'LectusPlay Home', kind: 'home', movies: 40)];
  @override
  Future<Item> item(String id) async => id == film.id ? film : id == evening.id ? evening : throw StateError('This title is no longer there.');
  @override
  Future<List<Episode>> episodes(Item show, int season) async => show.id == evening.id ? season == 1 ? parts : const [] : super.episodes(show, season);
  @override
  Future<Playing> open({Item? item, Episode? episode, Channel? channel, Version? version, bool fromStart = false}) async =>
    Playing('x:/${item!.id}/${episode?.number}', title: episode?.name ?? item.name, item: item, episode: episode, from: fromStart ? Duration.zero : const Duration(minutes: 38, seconds: 12), version: item.versions.firstOrNull);
  @override
  void watched(Playing s, Duration at, Duration length) => seen.add((s.item!.id, at.inSeconds));
  @override
  dynamic noSuchMethod(Invocation i) => super.noSuchMethod(i);
}

const playing = Playing('x:/film', title: 'Metropolis', item: film, from: Duration(minutes: 38, seconds: 12));
const night = Playing('x:/one', title: 'Night 1', item: evening, episode: Episode(id: 'aaaabbbbccccddd1', season: 1, number: 1, name: 'Night 1', picture: '', minutes: 40));

Finder press(String label) => find.byWidgetPredicate((w) => w is Press && (w.label ?? '').startsWith(label) || w is Round && w.label == label || w is MainButton && w.text.startsWith(label)).hitTestable();
Future<void> wait(WidgetTester t, [int times = 8]) async { for (var i = 0; i < times; i++) { await t.runAsync(() => Future<void>.delayed(Duration.zero)); await t.pump(const Duration(milliseconds: 120)); } }
Future<void> tap(WidgetTester t, String label) async { expect(press(label), findsWidgets, reason: label); await t.tap(press(label).first); await wait(t); }
Future<void> shut(WidgetTester t) async { await t.pumpWidget(const SizedBox()); await t.pump(const Duration(minutes: 2)); }
Future<void> show(WidgetTester t, House lib, Widget home, [Size size = phone]) async {
  t.view.physicalSize = size; t.view.devicePixelRatio = 1; addTearDown(t.view.reset);
  await t.runAsync(fonts); await t.pumpWidget(LectusPlay(library: lib, home: home)); await wait(t);
}

/// A page with one button that does something with a context.
Widget button(void Function(BuildContext) f) => Builder(builder: (c) => Scaffold(body: Center(child: Press(label: 'go on', onTap: () => f(c), child: const SizedBox(width: 90, height: 90)))));

void main() {
  setUp(() { deck = Deck(); Engine.others.clear(); Engine.make = StillEngine.new; Rooms.time = clocked; });
  tearDown(() => Rooms.time = null);

  group('pictures', () {
    for (final (n, s) in const [('phone', phone), ('tablet', tablet), ('computer', computer)]) {
      testWidgets('screens on $n', (t) async { final lib = House(); await look(t, 'others-screens-$n', s, library: lib, home: const PlayerScreen(playing), then: () async { await wait(t); await tap(t, 'Play on another screen'); }); await shut(t); });
      testWidgets('the remote on $n', (t) async {
        final lib = House(); await look(t, 'others-remote-$n', s, library: lib, home: button((c) => sendItem(c, film)), then: () async { await tap(t, 'go on'); await tap(t, 'Living room'); });
        expect(find.byType(RemoteNow), findsOneWidget); await shut(t);
      });
      testWidgets('the small bar on $n', (t) async {
        final lib = House(); await look(t, 'others-bar-$n', s, library: lib, home: const Shell(), then: () async { final all = screensOf(lib)..look(); await wait(t); all.rest(); await all.play(all.all.first, const [{'item': 'x'}], things: [Thing.of(lib, item: film)!]); await wait(t); });
        expect(press('Living room: Metropolis'), findsOneWidget); await shut(t);
      });
      testWidgets('whom to ask on $n', (t) async { final lib = House(); await look(t, 'others-start-$n', s, library: lib, home: button((c) => togetherItem(c, film)), then: () async { await tap(t, 'go on'); await tap(t, 'Noor'); await tap(t, 'Alex'); }); expect(find.text('Start with Noor and Alex'), findsOneWidget); await shut(t); });
      testWidgets('together in the player on $n', (t) async {
        final lib = House(); lib.home.room = lib.home.one(Thing.playing(lib, playing)!.json, at: 2292000);
        await look(t, 'others-player-$n', s, library: lib, home: button((c) => Navigator.of(c).push(MaterialPageRoute<void>(builder: (_) => const PlayerScreen(playing)))), then: () async {
          await tap(t, 'go on'); lib.home.room = {...lib.home.room!, 'want': false, 'runs': false, 'said': {'n': 2, 'who': lib.home.noor, 'what': 'pause'}}; lib.home.push(); await wait(t);
        }, still: true);
        expect(find.text('Noor paused'), findsOneWidget); await shut(t);
      });
      testWidgets('who is in it on $n', (t) async {
        final lib = House(); lib.home.room = lib.home.one(Thing.playing(lib, playing)!.json, at: 2292000, runs: false, waits: [lib.home.alex]);
        await look(t, 'others-who-$n', s, library: lib, home: button((c) => Navigator.of(c).push(MaterialPageRoute<void>(builder: (_) => const PlayerScreen(playing)))), then: () async { await tap(t, 'go on'); await tap(t, 'Who watches along'); });
        expect(find.text('Still loading, we wait'), findsOneWidget); await shut(t);
      });
      testWidgets('somebody asks on $n', (t) async {
        final lib = House(); lib.home.asks = [{'room': 'r1', 'from': lib.home.noor, 'title': Thing.of(lib, item: film)!.json, 'people': [lib.home.noor]}];
        await look(t, 'others-ask-$n', s, library: lib, home: const Shell()); expect(find.text('Noor wants to watch with you'), findsOneWidget); await shut(t);
      });
    }
  });

  group('another screen', () {
    testWidgets('a film goes there, and comes back', (t) async {
      final lib = House(), h = lib.home;
      await show(t, lib, button((c) => Navigator.of(c).push(MaterialPageRoute<void>(builder: (_) => const PlayerScreen(playing)))), computer);
      await tap(t, 'go on'); await tap(t, 'Play on another screen');
      expect(find.text('Kids watches The General'), findsOneWidget); expect(find.text('Only sound'), findsOneWidget); expect(find.text('Study'), findsNothing, reason: 'only with the button of Apple');
      final before = lib.seen.length;
      h.wrong = const NoHome(code: 'screen', words: ''); await tap(t, 'Kitchen'); expect(find.text('Kitchen does not answer.'), findsOneWidget);
      await tap(t, 'Living room');
      final (at, what) = h.told.last; expect(at, '/v1/screens/tv/play'); expect((what! as Map)['items'], [{'item': '00aa11bb22cc33dd'}]); expect((what as Map)['from'], greaterThanOrEqualTo(2292000));
      expect(find.byType(PlayerScreen), findsNothing); expect(find.byType(RemoteNow), findsOneWidget); expect(deck.engine, isNull);
      expect(lib.seen.length, before, reason: 'Home writes down the place from now on');
      await tap(t, 'Pause'); expect(h.told.last.$2, {'do': 'pause'}); expect(press('Play'), findsOneWidget);
      await t.tap(press('Forward 10 seconds').first); await t.tap(press('Forward 10 seconds').first); await t.pump(const Duration(milliseconds: 400)); await wait(t);
      expect(h.told.last.$2, {'do': 'to', 'to': (what['from'] as int) + 20000}, reason: 'two presses are one jump');
      await tap(t, 'Subtitles'); await tap(t, 'English'); expect(h.told.last.$2, {'do': 'words', 'to': 0});
      await tap(t, 'Watch on here'); expect(h.told.last.$2, {'do': 'stop'});
      expect(find.byType(PlayerScreen), findsOneWidget); expect(deck.playing!.from.inMilliseconds, (what['from'] as int) + 20000);
      await shut(t);
    });

    testWidgets('the next episodes go along, and other devices are heard', (t) async {
      final lib = House(), h = lib.home;
      await show(t, lib, const PlayerScreen(night), tablet);
      await tap(t, 'Play on another screen'); await tap(t, 'Living room');
      expect((h.told.last.$2! as Map)['items'], [for (final e in parts) {'item': e.id}]);
      expect(find.textContaining('S1 E1'), findsOneWidget);
      h.plays!['item'] = 1; h.push(); await wait(t); expect(find.textContaining('S1 E2'), findsOneWidget);
      h.plays!['state'] = 'ended'; h.push(); await wait(t); expect(find.textContaining('It is over'), findsOneWidget);
      await shut(t);
    });

    test('what a title is for others', () {
      final lib = House();
      expect(Thing.of(lib, item: film)!.key, 'abcdefabcdefabcd:1:00aa11bb22cc33dd');
      expect(Thing.of(lib, item: evening, episode: parts[1])!.json, {'key': 'abcdefabcdefabcd:2:thelighthouse|1x2', 'name': 'The Lighthouse', 'sub': 'Night 2', 'year': 2019, 'ms': 2400000, 'live': false, 'season': 1, 'number': 2});
      expect(Thing.of(lib, item: const Item(id: 'x', kind: Kind.movie, name: 'A file', poster: ''))!.onScreen(lib), isNull);
      for (final j in [null, 3, <String, Object>{}, {'ms': 'x', 'season': double.nan, 'name': 7}]) { Thing.read(j); }
    });
  });

  group('together', () {
    testWidgets('asked, begun, paused, moved, the next one, and out', (t) async {
      final lib = House(), h = lib.home;
      await show(t, lib, button((c) => togetherItem(c, film)), computer);
      await tap(t, 'go on'); await tap(t, 'Noor'); await tap(t, 'Start with');
      final (at, what) = h.told.firstWhere((x) => !x.$1.endsWith('am')); expect(at, '/v1/together'); expect((what! as Map)['ask'], [lib.people[1].id]); expect((what as Map)['at'], 2292000);
      expect(find.byType(PlayerScreen), findsOneWidget); expect(press('Who watches along'), findsOneWidget);
      await t.pump(const Duration(seconds: 1)); expect(h.told.where((x) => x.$1.endsWith('/am')), isNotEmpty);
      // Here.
      await tap(t, 'Pause'); expect(h.told.where((x) => x.$1.endsWith('/pause')), hasLength(1)); expect(deck.engine!.playing, isFalse);
      // Somebody else.
      h.room = {...h.room!, 'want': true, 'runs': true, 'when': clocked(), 'said': {'n': 5, 'who': lib.home.noor, 'what': 'go'}}; h.push(); await wait(t, 12);
      expect(deck.engine!.playing, isTrue); expect(find.text('Noor goes on'), findsOneWidget);
      h.room = {...h.room!, 'at': 600000, 'step': 9, 'runs': false}; h.push(); await wait(t, 12);
      expect(deck.engine!.position.inSeconds, 600); expect(deck.engine!.playing, isFalse);
      // Another title for all.
      h.room = {...h.room!, 'title': Thing.of(lib, item: evening, episode: parts[1])!.json, 'step': 10, 'at': 0}; h.push(); await wait(t, 12);
      expect(deck.playing!.episode!.number, 2);
      await tap(t, 'Who watches along'); await tap(t, 'Watch on alone'); expect(h.told.last.$1, '/v1/together/r1/out'); expect(press('Who watches along'), findsNothing); expect(find.text('You watch on alone'), findsNothing);
      await shut(t);
    });

    testWidgets('"Watch too" opens it where the others are; closing the player is out', (t) async {
      final lib = House(), h = lib.home; h.asks = [{'room': 'r1', 'from': lib.home.noor, 'title': Thing.of(lib, item: film)!.json, 'people': [lib.home.noor]}];
      await show(t, lib, const Shell()); await tap(t, 'Watch too');
      expect(find.byType(PlayerScreen), findsOneWidget); expect(find.text('Noor wants to watch with you'), findsNothing);
      Navigator.of(t.element(find.byType(PlayerScreen))).pop(); await wait(t); expect(h.told.last.$1, '/v1/together/r1/out');
      h.asks = [{'room': 'r2', 'from': lib.home.noor, 'title': Thing.of(lib, item: film)!.json, 'people': [lib.home.noor]}]; h.push(); await wait(t);
      await tap(t, 'Not now'); expect(h.told.last.$1, '/v1/together/r2/no'); expect(find.text('Noor wants to watch with you'), findsNothing);
      await shut(t);
    });

    testWidgets('a Home that cannot do it shows nothing of it', (t) async {
      final lib = House(); lib.home.joined = false;
      await show(t, lib, const PlayerScreen(playing), computer); expect(press('Play on another screen'), findsNothing);
      await shut(t);
    });
  });
}
