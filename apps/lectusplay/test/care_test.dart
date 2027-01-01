import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/care.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/demo_care.dart';
import 'package:lectusplay/demo_home.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/home_sync.dart';
import 'package:lectusplay/main.dart';
import 'package:lectusplay/parts.dart';
import 'package:lectusplay/real.dart' show Telling;
import 'package:lectusplay/screens/admin.dart';
import 'package:lectusplay/screens/care_guests.dart';
import 'package:lectusplay/screens/options.dart';
import 'package:lectusplay/screens/settings.dart';
import 'package:lectusplay/screens/sign_in.dart' show Entry;
import 'package:lectusplay/screens/who.dart';
import 'package:material_ui/material_ui.dart';

import 'look.dart';

final at = DateTime(2026, 12, 28, 20, 59);
const long = Size(360, 640);

/// Sample titles, a few people, and a Home that looks after itself.
class House extends Demo implements HomeHost {
  House({bool calm = false, bool joined = true, List<String> names = const ['Ada', 'Lin', 'Mia', 'Noor', 'Alex', 'Eva', 'Jonas'], bool old = false}) : home = DemoHome(joined: joined), super(at: at) {
    savePerson(me.but(name: names.first));
    for (final n in names.skip(1)) { savePerson(Person(name: n, kids: n == 'Mia')); }
    if (!old) demoCare(home, at, people, calm: calm);
  }
  @override
  final DemoHome home;
  @override
  List<Service> get services => [...super.services, const Service(id: 77, name: 'LectusPlay Home', kind: 'home', movies: 40)];
  @override
  dynamic noSuchMethod(Invocation i) => super.noSuchMethod(i);
}

Finder press(String label) => find.byWidgetPredicate((w) => w is Press && w.label == label || w is Round && w.label == label || w is Semantics && w.properties.label == label).hitTestable();
Finder field(String name) => find.descendant(of: find.byWidgetPredicate((w) => w is Entry && w.name == name), matching: find.byType(EditableText));
Future<void> wait(WidgetTester t) async { for (var i = 0; i < 8; i++) { await t.runAsync(() => Future<void>.delayed(Duration.zero)); await t.pump(const Duration(milliseconds: 120)); } }
Future<void> tap(WidgetTester t, Object what) async {
  final Finder f = what is String ? find.byWidgetPredicate((w) => w is Press && (w.label ?? '').startsWith(what) || w is Round && w.label == what || w is Text && w.data == what) : what as Finder;
  // A field that was just typed into would move the page back to itself.
  FocusManager.instance.primaryFocus?.unfocus(); await t.pump(const Duration(milliseconds: 200));
  await t.ensureVisible(f.last); await t.pump(); await t.pump(const Duration(milliseconds: 400)); await t.pump();
  await t.tap(f.last); await wait(t);
}

Future<void> show(WidgetTester t, Widget home, House lib, {Size size = phone, double text = 1}) async {
  t.view.physicalSize = size; t.view.devicePixelRatio = 1; t.platformDispatcher.textScaleFactorTestValue = text;
  addTearDown(t.view.reset); addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
  await t.runAsync(fonts);
  await t.pumpWidget(LectusPlay(library: lib, home: home));
  await wait(t);
}

/// Every timer of a page ends with it.
Future<void> shut(WidgetTester t) async { await t.pumpWidget(const SizedBox()); await t.pump(const Duration(seconds: 6)); }

const rows = [('copies', 'Backup'), ('disks', 'Disks'), ('guests', 'Links for guests'), ('keys', 'Keys for programs'), ('news', 'News to other programs'), ('plugins', 'Plug-ins'), ('log', 'What happened'), ('watched', 'The last 7 days')];

void main() {
  setUp(() { deck = Deck(); Engine.others.clear(); });

  group('pictures', () {
    for (final (n, s) in const [('phone', phone), ('tablet', tablet), ('computer', computer)]) {
      testWidgets('Home itself on $n', (t) async { await look(t, 'care-home-$n', s, library: House(), home: const SettingsScreen(page: 'home')); await shut(t); });
      testWidgets('all is well on $n', (t) async { await look(t, 'care-calm-$n', s, library: House(calm: true), home: const SettingsScreen(page: 'home')); expect(find.text('Everything is fine.'), findsOneWidget); await shut(t); });
      testWidgets('away on $n', (t) async { await look(t, 'care-away-$n', s, library: House(), home: const SettingsScreen(page: 'away')); await shut(t); });
      testWidgets('own address on $n', (t) async { await look(t, 'care-own-$n', s, library: House(), home: const SettingsScreen(page: 'away'), then: () => tap(t, 'An address of your own')); await shut(t); });
      testWidgets('people on $n', (t) async { await look(t, 'care-people-$n', s, library: House(), home: const SettingsScreen(page: 'people')); await shut(t); });
      testWidgets('one person on $n', (t) async { await look(t, 'care-person-$n', s, library: House(), home: const SettingsScreen(page: 'people'), then: () => tap(t, 'Noor')); await shut(t); });
      testWidgets('a program on $n', (t) async { await look(t, 'care-hook-$n', s, library: House(), home: const SettingsScreen(page: 'home'), then: () async { await tap(t, 'News to other programs'); await tap(t, 'Hallway light'); }); await shut(t); });
      testWidgets('a new link on $n', (t) async { await look(t, 'care-share-$n', s, library: House(), home: Scaffold(body: Builder(builder: (c) => Center(child: Pill('Share', () => shareTitle(c, Demo.films.first, 'a1'))))), then: () => tap(t, 'Share')); await shut(t); });
      testWidgets('ready away on $n', (t) async { final h = House(); final was = h.home.answers['GET /v1/away']!; h.home.answers['GET /v1/away'] = (b) => {...was(b)! as Map, 'state': 'ready', 'next': ''}; await look(t, 'care-ready-$n', s, library: h, home: const SettingsScreen(page: 'away')); await shut(t); });
      testWidgets('subjects on $n', (t) async { await look(t, 'care-settings-$n', s, library: House(), home: const SettingsScreen()); await shut(t); });
      for (final (id, row) in rows) { testWidgets('$id on $n', (t) async { await look(t, 'care-$id-$n', s, library: House(), home: const SettingsScreen(page: 'home'), then: () => tap(t, row)); await shut(t); }); }
      testWidgets('a link on $n', (t) async {
        final film = Demo.films.first;
        await look(t, 'care-link-$n', s, library: House(), home: Scaffold(body: Builder(builder: (c) => Center(child: Pill('Share', () => shareTitle(c, film, 'a1'))))), then: () async { await tap(t, 'Share'); await tap(t, 'Make the link'); });
        await shut(t);
      });
    }
  });

  testWidgets('every page fits a small phone with large and long words', (t) async {
    final names = ['Hannelore-Friederike', 'Maximiliane Oberhuber', 'Bartholomäus', 'Wilhelmine'];
    House house() {
      final h = House(names: names);
      for (final MapEntry(key: k, value: a) in {...h.home.answers}.entries) {
        if (k.startsWith('GET')) h.home.answers[k] = (b) => _german(jsonDecode(jsonEncode(a(b))));
      }
      return h;
    }
    for (final size in const [long, Size(1024, 768)]) {
      for (final p in const ['home', 'away', 'people']) { await show(t, SettingsScreen(page: p), house(), size: size, text: 1.3); expect(t.takeException(), isNull, reason: '$p $size'); await shut(t); }
      for (final (id, row) in rows) { await show(t, const SettingsScreen(page: 'home'), house(), size: size, text: 1.3); await tap(t, row); expect(t.takeException(), isNull, reason: '$id $size'); await shut(t); }
    }
  });

  for (final (n, size) in const [('phone', phone), ('flat', flat), ('tablet', tablet), ('computer', computer)]) {
    testWidgets('fourteen people at the start on $n', (t) async {
      final h = House(names: [for (var i = 0; i < 14; i++) const ['Ada', 'Lin', 'Mia', 'Noor', 'Alex', 'Eva', 'Jonas'][i % 7]]);
      await look(t, 'care-who-$n', size, library: h, home: WhoPage(people: h.people, me: h.me, onPick: (_, _) {}, onAdd: () {}, onEdit: () {}));
      await shut(t);
    });
  }

  testWidgets('only admins see it, and only with a Home', (t) async {
    Finder has(String s) => find.text(s);
    Future<void> open(House h, [String page = '']) async { await shut(t); await show(t, SettingsScreen(page: page), h); }
    await open(House()); expect([has('Home itself'), has('Away from home'), has('Your home')], everyElement(findsOneWidget)); expect(has('Backup'), findsNothing);
    await open(House(joined: false)); expect([has('Home itself'), has('Away from home')], everyElement(findsNothing)); expect(has('Backup'), findsOneWidget);
    final h = House(); h.become(h.people[1].id);
    await open(h); expect([has('Home itself'), has('Your home')], everyElement(findsNothing));
    await open(House()..home.admin = false); expect(has('Home itself'), findsNothing);
    await open(House(old: true), 'home');
    expect(find.textContaining('cannot do this'), findsOneWidget); expect(has('Try again'), findsNothing);
    await shut(t);
  });

  testWidgets('it does not answer, and then it does', (t) async {
    final h = House()..home.wrong = const NoHome(code: 'away', words: 'LectusPlay Home does not answer.');
    await show(t, const SettingsScreen(page: 'home'), h);
    expect(find.text('LectusPlay Home does not answer.'), findsOneWidget);
    await tap(t, 'Try again');
    expect(find.text('Nobody watches at the moment.'), findsNothing); expect(find.text('Metropolis'), findsOneWidget);
    await shut(t);
  });

  testWidgets('what needs attention leads to its page, and goes when seen', (t) async {
    final h = House();
    await show(t, const SettingsScreen(page: 'home'), h, size: computer);
    expect(find.text('Recordings: nearly full'), findsOneWidget); expect(find.text('News to Hallway light does not arrive'), findsOneWidget); expect(find.text('The folder “Films” cannot be found.'), findsOneWidget);
    await tap(t, 'Seen'); expect(find.text('The folder “Films” cannot be found.'), findsNothing);
    await tap(t, 'Recordings: nearly full'); expect([find.text('Disks'), find.text('Settings')], everyElement(findsOneWidget));
    await tap(t, press('Back').last); expect(find.text('Now'), findsOneWidget);
    await shut(t);
  });

  testWidgets('copies: made, put back, taken along, brought in, thrown away', (t) async {
    final h = House(), files = <String>[], was = (CareFiles.save, CareFiles.open, CareFiles.put);
    addTearDown(() { CareFiles.save = was.$1; CareFiles.open = was.$2; CareFiles.put = was.$3; });
    CareFiles.save = (url, name) async { files.add('$url $name'); return true; };
    CareFiles.open = () async => CareFile('x.lectusplay', 3, (a, b) async => Uint8List(b - a));
    CareFiles.put = (url, piece) async { files.add(url); return (200, {'got': 3}); };
    await show(t, const SettingsScreen(page: 'home'), h, size: computer);
    await tap(t, 'Backup');
    expect(find.text('The last copy is from today, 03:00.'), findsOneWidget);
    await tap(t, 'Make a copy now'); expect(h.home.said, contains('POST /v1/care/copies {}')); expect(find.text('The last copy is from today, 20:59.'), findsOneWidget);
    await tap(t, 'By itself, every Sunday'); expect(h.home.said.last, 'PUT /v1/care/copies {"weekly":false}');
    await tap(t, find.text('Before the update from 0.3.0')); await tap(t, 'Take it along');
    await t.enterText(field('A password for the file, 8 characters or more'), 'short'); await tap(t, 'Save the file'); expect(find.text('At least 8 characters.'), findsOneWidget);
    await t.enterText(field('A password for the file, 8 characters or more'), 'long enough'); await t.enterText(field('The same once more'), 'long enough'); await tap(t, 'Save the file');
    expect(files, ['http://192.168.1.20:18333/v1/care/file/x LectusPlay.lectusplay']);
    await tap(t, 'Bring one from a file'); expect(files.last, 'http://192.168.1.20:18333/v1/care/bring/x?from=0');
    await t.enterText(field('Its password'), 'long enough'); await tap(t, 'Open it'); expect(find.text('From a file'), findsOneWidget);
    await tap(t, find.text('Before the update from 0.3.0')); await tap(t, 'Throw it away'); await tap(t, 'Throw it away'); expect(find.text('Before the update from 0.3.0'), findsNothing);
    h.home.said.clear();
    await tap(t, 'Put back'); expect(find.textContaining('A copy of today is made first'), findsOneWidget);
    await tap(t, 'Leave it'); expect(h.home.said, isEmpty);
    await shut(t);
  });

  testWidgets('keys, news and guests', (t) async {
    final h = House();
    await show(t, const SettingsScreen(page: 'home'), h, size: computer);
    await tap(t, 'Keys for programs'); await tap(t, 'Make a key');
    await t.enterText(field('What is it for?'), 'Doorbell'); await tap(t, 'See the library'); await tap(t, 'Make the key');
    expect(find.text('lp_7Gk2mXq9Vt4sR8nW3bYz6cHd'), findsOneWidget); expect(h.home.said.last, 'POST /v1/care/keys {"name":"Doorbell","rights":["now","read"]}');
    await tap(t, 'Done'); expect(find.text('Doorbell'), findsOneWidget);
    await tap(t, 'Take back the key for Garden screen'); await tap(t, 'Take it back'); expect(find.text('Garden screen'), findsNothing);
    await tap(t, press('Back').last);
    await tap(t, 'News to other programs'); await tap(t, 'Hallway light'); await tap(t, 'Send a test'); expect(find.text('It arrived.'), findsOneWidget);
    await tap(t, 'Something new is in the library'); expect(h.home.said.last, 'PUT /v1/care/hooks/h1 {"events":["plays","stops","new"]}');
    await tap(t, 'Done');
    await tap(t, 'Add a program'); await tap(t, 'Another program'); await t.enterText(field('Address'), 'http://192.168.1.50/x'); await tap(t, find.text('Add')); expect(find.text('q8Zr5tLw'), findsOneWidget);
    await tap(t, 'Done'); await tap(t, press('Back').last);
    await tap(t, 'Links for guests'); await tap(t, 'Take back the link to Metropolis'); await tap(t, 'Take it back'); expect(h.home.said.last, 'DELETE /v1/guests/g1 {}');
    await shut(t);
  });

  testWidgets('a guest gets one title for some days', (t) async {
    final h = House(), film = Item(id: '77:1:abc', kind: Kind.movie, name: 'Nosferatu', poster: '', versions: const [Version('77:1:abc', '')]), copied = <String>[];
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(SystemChannels.platform, (c) async { if (c.method == 'Clipboard.setData') copied.add('${(c.arguments as Map)['text']}'); return null; });
    expect([sharedOf(h, film), sharedOf(h, Demo.films.first), sharedOf(House(joined: false), film)], ['abc', null, null]);
    await show(t, Scaffold(body: Builder(builder: (c) => Center(child: Pill('More', () => options(c, film))))), h);
    await tap(t, 'More'); await tap(t, 'A link for a guest'); await tap(t, '1 week'); await tap(t, '5'); await tap(t, 'Make the link');
    expect(h.home.said.last, 'POST /v1/guests {"item":"abc","days":7,"most":5}'); expect(find.text('http://192.168.1.20:18333/g/8mVx2Qn7'), findsOneWidget); expect(find.textContaining('It works only at home.'), findsOneWidget);
    await tap(t, 'Copy link'); expect(copied, ['http://192.168.1.20:18333/g/8mVx2Qn7']);
    await shut(t);
  });

  testWidgets('one more admin', (t) async {
    final h = House(), lin = h.people[1];
    await show(t, PeopleScreen(who: lin.id), h);
    expect(find.text('Make admin'), findsNothing);
    await tap(t, 'Admin'); expect(find.textContaining('Without a PIN anybody here can come in as Lin.'), findsOneWidget);
    await tap(t, 'Make admin'); expect(h.home.said, containsAllInOrder(['PUT /v1/admins/${lin.id} {"admin":true}', 'sync']));
    await shut(t);
  });

  testWidgets('an address of your own', (t) async {
    final h = House();
    await show(t, const SettingsScreen(page: 'away'), h, size: computer);
    expect(find.text('One thing is missing.'), findsOneWidget);
    await tap(t, 'An address of your own'); await t.enterText(field('Address, such as https://films.example.org'), 'https://films.example.org'); await tap(t, 'Answer at this address');
    expect(h.home.said.last, 'PUT /v1/away {"own":{"address":"https://films.example.org","on":true,"proxies":[]}}');
    await tap(t, 'Try it now'); expect(h.home.said.last, 'prove https://films.example.org'); expect(find.textContaining('has proven that it is yours'), findsOneWidget);
    await shut(t);
  });

  testWidgets('Home hears what plays', (t) async {
    final said = <Map<String, Object?>>[], h = House(), film = Demo.films.first, tell = Telling(h, (m) async { said.add(m); return true; });
    Future<void> run(int seconds) async { for (var i = 0; i < seconds; i++) { await t.pump(const Duration(seconds: 1)); await t.runAsync(() => Future<void>.delayed(Duration.zero)); } }
    final p = Playing('x', title: film.name, item: film);
    deck.play(p); await run(4);
    expect(said, hasLength(1)); expect([said.first['name'], said.first['who'], said.first['paused'], said.first['way']], [film.name, h.me.id, false, 'direct']);
    deck.play(Playing('small', title: film.name, item: film)); await run(3); expect(said, hasLength(1), reason: 'another size is no new start');
    deck.engine!.pause(); await run(2); expect(said.last['paused'], true); expect(said, hasLength(2));
    deck.close(); await run(2); expect(said.last, isEmpty); expect(said, hasLength(3));
    deck.play(const Playing('x', title: 'Making of')); await run(3); expect(said, hasLength(3), reason: 'what comes with a film is not told');
    deck.close(); await run(2); tell.stop();
  });
}

/// The same answer with words as long as German ones.
Object? _german(Object? v) => switch (v) {
  final List<dynamic> l => [for (final x in l) _german(x)],
  final Map<dynamic, dynamic> m => <String, Object?>{for (final e in m.entries) '${e.key}': const {'name', 'words', 'todo', 'device', 'person', 'sub'}.contains(e.key) && e.value != '' ? '${e.value} Benachrichtigungseinstellungen Donaudampfschifffahrtsgesellschaft' : _german(e.value)},
  _ => v,
};
