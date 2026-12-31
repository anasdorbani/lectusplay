import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/demo_library.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/home_sync.dart';
import 'package:lectusplay/library_admin.dart';
import 'package:lectusplay/limits.dart';
import 'package:lectusplay/parts.dart';
import 'package:lectusplay/screens/lib_add.dart';
import 'package:lectusplay/screens/lib_edit.dart';
import 'package:lectusplay/screens/lib_need.dart';
import 'package:lectusplay/screens/lib_picture.dart';
import 'package:lectusplay/screens/moving.dart';
import 'package:lectusplay/screens/moving_who.dart';
import 'package:lectusplay/screens/settings.dart';
import 'package:material_ui/material_ui.dart';

import 'care_test.dart' show House, field, shut, show, tap, wait;
import 'look.dart';

// Settings, Library: its folders, titles nobody is sure about, changing a title, and moving over from another server.

House house({bool calm = false, bool pin = false, List<String> names = const ['Sam', 'Noor', 'Alex', 'Kids']}) { final h = House(names: names); demoLibrary(h.home, at, h.people, calm: calm); if (pin) h.setPin('1234'); return h; }
final at = DateTime(2026, 12, 28, 20, 59);
const settings = SettingsScreen(page: 'library'), sizes = [('phone', phone), ('tablet', tablet), ('computer', computer)];
Item get general => Demo.films[1];

/// Everything it was told to do, without the questions.
List<String> did(House h) => [for (final s in h.home.said) if (s.contains('/v1/library') || s.contains('/v1/moving')) s];

void main() {
  setUp(() { deck = Deck(); Engine.others.clear(); });

  group('pictures', () {
    Future<void> page(WidgetTester t, String name, Size s, Widget w, [Future<void> Function()? then]) async { await look(t, 'lib-$name', s, library: house(), home: w, then: () async { await wait(t); await then?.call(); }); await shut(t); }
    for (final (n, s) in sizes) {
      testWidgets('library on $n', (t) => page(t, 'folders-$n', s, settings));
      testWidgets('more on $n', (t) => page(t, 'more-$n', s, settings, () => tap(t, 'More')));
      testWidgets('one folder on $n', (t) => page(t, 'folder-$n', s, settings, () => tap(t, 'Shows, 186')));
      testWidgets('kinds on $n', (t) => page(t, 'kind-$n', s, const KindScreen()));
      testWidgets('places on $n', (t) => page(t, 'place-$n', s, const PlaceScreen(FolderKind.films, from: '/media/movies')));
      testWidgets('need on $n', (t) => page(t, 'need-$n', s, const NeedScreen()));
      testWidgets('change on $n', (t) => page(t, 'change-$n', s, ChangeScreen(general, 'a1')));
      testWidgets('take apart on $n', (t) => page(t, 'part-$n', s, ChangeScreen(general, 'a1'), () => tap(t, 'Take apart')));
      testWidgets('join on $n', (t) => page(t, 'join-$n', s, ChangeScreen(general, 'a1'), () => tap(t, 'Join with')));
      testWidgets('pictures on $n', (t) => page(t, 'picture-$n', s, const PictureScreen('a1')));
      testWidgets('smaller on $n', (t) => page(t, 'smaller-$n', s, const SettingsScreen(page: 'home'), () => tap(t, 'Smaller movies')));
      testWidgets('moving from on $n', (t) => page(t, 'from-$n', s, const MovingScreen(), () async { await t.enterText(field('Address'), 'old.example:8096'); await t.pump(const Duration(seconds: 1)); await wait(t); }));
      testWidgets('who on $n', (t) => page(t, 'who-$n', s, const WhoScreen()));
      testWidgets('what on $n', (t) => page(t, 'what-$n', s, const WhoScreen(), () => tap(t, 'Go on')));
      testWidgets('moving on $n', (t) async {
        final h = house();
        h.home.answers['POST /v1/moving/start']!(null);
        await look(t, 'lib-run-$n', s, library: h, home: const MovingScreen(), then: () => wait(t));
        await shut(t);
      });
      testWidgets('moved on $n', (t) async {
        final h = house();
        h.home.answers['POST /v1/moving/start']!(null);
        for (var i = 0; i < 14; i++) { h.home.answers['GET /v1/moving']!(null); }
        await look(t, 'lib-end-$n', s, library: h, home: const MovingScreen(), then: () => wait(t));
        await look(t, 'lib-left-$n', s, library: h, home: const MovingScreen(), then: () async { await wait(t); await tap(t, '4 titles'); });
        await shut(t);
      });
    }
  });

  testWidgets('every page fits a small phone and a tablet with large and long words', (t) async {
    House long() {
      final h = house(names: const ['Hannelore-Friederike', 'Maximiliane Oberhuber', 'Bartholomäus', 'Wilhelmine']);
      for (final MapEntry(key: k, value: a) in {...h.home.answers}.entries) { if (k.startsWith('GET /v1/library') || k.startsWith('GET /v1/moving')) h.home.answers[k] = (b) => _german(jsonDecode(jsonEncode(a(b)))); }
      return h;
    }
    for (final size in const [Size(360, 640), Size(1024, 768)]) {
      for (final (n, w, then) in <(String, Widget, String)>[
        ('folders', settings, ''), ('folder', settings, 'Shows Benach'), ('more', settings, 'More'), ('kind', const KindScreen(), ''), ('place', const PlaceScreen(FolderKind.films, from: '/media/movies'), ''), ('need', const NeedScreen(), ''), ('change', ChangeScreen(general, 'a1'), ''),
        ('part', ChangeScreen(general, 'a1'), 'Take apart'), ('join', ChangeScreen(general, 'a1'), 'Join with'), ('picture', const PictureScreen('a1'), ''), ('from', const MovingScreen(), ''), ('who', const WhoScreen(), ''), ('what', const WhoScreen(), 'Go on'), ('smaller', const SettingsScreen(page: 'home'), 'Smaller movies')]) {
        await show(t, w, long(), size: size, text: 1.3);
        if (then.isNotEmpty) await tap(t, then);
        final wrong = t.takeException(); expect(wrong, isNull, reason: '$n $size ${wrong is FlutterError ? wrong.toStringDeep() : ''}'); await shut(t);
      }
      for (final n in const [2, 14]) {
        final h = long(); h.home.answers['POST /v1/moving/start']!(null); for (var i = 0; i < n; i++) { h.home.answers['GET /v1/moving']!(null); }
        await show(t, const MovingScreen(), h, size: size, text: 1.3); expect(t.takeException(), isNull, reason: 'run $n $size'); await shut(t);
      }
    }
  });

  testWidgets('only admins see it, and only with a Home', (t) async {
    Future<void> open(House h) async { await shut(t); await show(t, const SettingsScreen(), h); }
    await open(house()); expect(find.text('Library'), findsOneWidget);
    await open(House(joined: false)); expect(find.text('Library'), findsNothing);
    final h = house(); h.become(h.people[1].id);
    await open(h); expect(find.text('Library'), findsNothing);
    expect(changedAt(h, general), isNull);
    await shut(t);
  });

  testWidgets('a folder: added, renamed, kept from a child, taken out', (t) async {
    final h = house(calm: true, pin: true);
    await show(t, settings, h, size: computer);
    expect(find.textContaining('Looking through'), findsNothing); expect(find.textContaining('need you'), findsNothing); expect(find.text('186 shows, 9,412 episodes'), findsOneWidget);
    await tap(t, 'Add a folder'); await tap(t, find.text('Movies and shows')); expect(find.text('Where are they?'), findsOneWidget);
    expect(find.textContaining('Use “'), findsNothing);
    await tap(t, find.text('media')); await tap(t, find.text('movies')); await tap(t, find.text('One up')); await tap(t, find.text('movies')); await tap(t, find.text('Use “movies”'));
    expect(did(h), ['POST /v1/library/folders {"name":"Movies","path":"/media/movies","kind":"mixed"}']);
    await t.pump(const Duration(seconds: 2)); await wait(t); expect(find.text('Nothing in it yet'), findsOneWidget);
    await tap(t, 'Shows, 186'); await tap(t, 'Name, Shows'); await t.enterText(field('Name'), 'Series'); await tap(t, find.text('Save'));
    expect(did(h).last, 'PUT /v1/library/folders/f2 {"name":"Series"}');
    await tap(t, 'Looked through'); expect(did(h).last, 'POST /v1/library/scan {"folder":"f2"}');
    final child = h.people.last.id, sid = h.librarySid!, shows = LibFolder(const {'id': 'f2', 'kind': 'shows'}), movies = LibFolder(const {'id': 'films', 'kind': 'films'});
    await tap(t, 'Kids, sees it');
    expect(h.limitOf(child).raw['groups'], {'$sid:1': {'mode': 'not', 'ids': ['f2']}, '$sid:2': {'mode': 'not', 'ids': ['f2']}});
    expect([h.seesFolder(child, shows), h.seesFolder(child, movies), h.seesFolder(h.people[1].id, shows)], [false, true, true]);
    await tap(t, 'Kids, does not see it'); expect(h.limitOf(child).raw['groups'], isNull);
    await tap(t, 'Sam, sees it'); expect(h.seesFolder(h.people.first.id, shows), isTrue);
    await tap(t, 'Take out of LectusPlay'); await tap(t, 'Leave it'); expect(did(h).last, startsWith('POST'));
    await tap(t, 'Take out of LectusPlay'); await tap(t, 'Take it out'); expect(did(h).last, 'DELETE /v1/library/folders/f2 {}');
    expect(find.text('Series'), findsNothing); expect(find.text('Library'), findsWidgets);
    // The one Home was started with stays.
    await tap(t, 'Movies, 1,240'); expect(find.text('Take out of LectusPlay'), findsNothing);
    await shut(t);
  });

  testWidgets('a folder that cannot be used says why', (t) async {
    final h = house(calm: true)..home.answers['POST /v1/library/folders'] = (_) => throw Homes.refusal(const {'why': 'This folder is in the library already.'});
    await show(t, const KindScreen(), h); await tap(t, find.text('Movies')); await tap(t, find.text('media')); await tap(t, find.text('Use “media”'));
    expect(find.text('This folder is in the library already.'), findsOneWidget); expect(find.text('Use “media”'), findsOneWidget);
    await shut(t);
  });

  testWidgets('who sees a folder when somebody sees only some', (t) async {
    final h = house(pin: true), noor = h.people[1].id, sid = h.librarySid!, videos = LibFolder(const {'id': 'f3', 'kind': 'home'}), films = LibFolder(const {'id': 'films', 'kind': 'films'});
    h.setLimit(noor, Limit.none.withRule(sid, 1, true, ['films']));
    expect([h.seesFolder(noor, films), h.seesFolder(noor, videos)], [true, false]);
    h.setLimit(noor, h.withFolder(noor, videos, true)); expect(h.limitOf(noor).raw['groups'], {'$sid:1': {'mode': 'only', 'ids': ['f3', 'films']}});
    h.setLimit(noor, h.withFolder(noor, films, false)); expect(h.seesFolder(noor, films), isFalse);
  });

  testWidgets('more: what is looked up, a key, and other settings', (t) async {
    final h = house();
    await show(t, settings, h); await tap(t, 'Language of names'); await tap(t, find.text('Français')); expect(did(h).last, 'PUT /v1/library/settings {"language":"fr"}');
    await tap(t, 'More');
    await tap(t, 'Keep names and pictures'); expect(did(h).last, 'PUT /v1/library/settings {"nfo":true}');
    await tap(t, 'Age limits as in'); await tap(t, find.text('Canada')); expect(did(h).last, 'PUT /v1/library/settings {"country":"CA"}');
    final set = h.home.answers['PUT /v1/library/settings']!;
    h.home.answers['PUT /v1/library/settings'] = (_) => throw Homes.refusal(const {'why': 'key'});
    await tap(t, 'Key of TMDB'); await t.enterText(field('Key'), 'wrong'); await tap(t, find.text('Save')); expect(find.text('TMDB does not know this key.'), findsOneWidget);
    h.home.answers['PUT /v1/library/settings'] = set;
    await t.enterText(field('Key'), 'good'); await tap(t, find.text('Save')); expect(find.text('Yours'), findsOneWidget);
    await tap(t, 'Look up movies'); expect(find.text('Key of TMDB'), findsNothing);
    await tap(t, 'Look through everything again'); expect(did(h).last, 'POST /v1/library/scan {"all":true}'); expect(find.text('More'), findsNothing);
    await shut(t);
  });

  testWidgets('titles nobody is sure about, one after the other', (t) async {
    final h = house(); final asked = <String>[];
    for (final u in const ['u0', 'u1', 'u2']) { final f = h.home.answers['GET /v1/library/match/$u']!; h.home.answers['GET /v1/library/match/$u?q=Sherlock+Jr&year=1924'] = (b) { asked.add(u); return f(b); }; }
    await show(t, settings, h, size: computer); await tap(t, '3 titles need you');
    expect(find.text('gen_1926_final2.mkv'), findsOneWidget); expect(find.text('1 of 3, in Movies'), findsOneWidget);
    await tap(t, 'Metropolis. 1927'); expect(did(h).last, startsWith('POST /v1/library/match/u0 {"from":"wikidata"'));
    expect(find.text('Metro polis.avi'), findsOneWidget); expect(find.text('1 of 2, in Movies'), findsOneWidget);
    await t.enterText(find.byType(EditableText), 'Sherlock Jr 1924'); await t.pump(const Duration(seconds: 1)); await wait(t); expect(asked, ['u1']);
    await tap(t, 'Later'); expect(find.text('dvd_rip_07.mkv'), findsOneWidget); expect(find.text('Which show is this?'), findsOneWidget);
    await tap(t, 'None of these'); expect(did(h).last, 'POST /v1/library/match/u2 {"from":"none","key":""}');
    expect(find.text('Library'), findsWidgets); expect(find.text('1 title needs you'), findsOneWidget);
    h.home.answers['GET /v1/library/match/u1'] = (_) => {'found': <Object>[]};
    await tap(t, '1 title needs you'); expect(find.textContaining('Nothing is called “Metro polis”'), findsOneWidget);
    await shut(t);
  });

  testWidgets('a title is changed, and has a way back', (t) async {
    final h = house(); final done = <bool>[];
    await show(t, Scaffold(body: Builder(builder: (c) => Center(child: Pill('Change it', () async => done.add(await changeTitle(c, general, 'a1')))))), h);
    await tap(t, 'Change it'); await t.enterText(field('Year'), '19'); await tap(t, 'Save'); expect(find.text('This is no year.'), findsOneWidget); expect(did(h), isEmpty);
    await t.enterText(field('Year'), '1927'); await t.enterText(field('Kind'), 'Comedy, Trains ,'); await t.enterText(field('From age'), ''); await tap(t, 'Save');
    expect(did(h), ['PUT /v1/library/item/a1 {"year":1927,"genres":["Comedy","Trains"],"age":null}']); expect(done, [true]);
    await tap(t, 'Change it'); await t.enterText(field('Story'), 'Not saved yet'); await tap(t, find.text('Changed by you').first); expect(did(h).last, 'PUT /v1/library/item/a1 {"name":null}');
    expect(find.text('Not saved yet'), findsOneWidget);
    await tap(t, 'Back'); expect(done, [true, true]);
    await tap(t, 'Change it'); await tap(t, 'Back'); expect(done, [true, true, false]);
    await tap(t, 'Change it'); await tap(t, 'Not the right movie?'); await tap(t, 'Metropolis. 1927'); expect(did(h).last, startsWith('POST /v1/library/match/a1')); expect(find.text('Save'), findsOneWidget);
    await tap(t, 'Take apart'); await tap(t, 'French, Full HD'); await tap(t, 'Give it its own title'); expect(did(h).last, 'POST /v1/library/part {"id":"a1","files":["x2"]}'); expect(done.last, isTrue);
    await shut(t);
  });

  testWidgets('another picture, and one of your own', (t) async {
    final h = house(), was = PictureScreen.open; addTearDown(() => PictureScreen.open = was);
    await show(t, const PictureScreen('a1'), h, size: computer);
    await tap(t, 'Picture 3'); expect(did(h).last, 'PUT /v1/library/pictures/a1 {"kind":"poster","url":"2"}'); expect(find.bySemanticsLabel('Picture 3, chosen'), findsOneWidget);
    await tap(t, 'Logo'); expect(find.text('Your own'), findsOneWidget);
    PictureScreen.open = () async => Uint8List.fromList([1, 2, 3]);
    await tap(t, 'Your own'); expect(did(h).last, 'PUT /v1/library/pictures/a1 {"kind":"logo","data":"AQID"}');
    PictureScreen.open = () async => null; final n = did(h).length; await tap(t, 'Your own'); expect(did(h), hasLength(n));
    await shut(t);
  });

  testWidgets('a household moves over', (t) async {
    final h = house();
    await show(t, const MovingScreen(), h);
    expect(find.text('Plex'), findsNothing);
    await tap(t, 'Go on'); expect(find.text('Where is it?'), findsOneWidget);
    await t.enterText(field('Address'), 'old.example:8096'); await t.pump(const Duration(seconds: 1)); await wait(t); expect(find.text('Found'), findsOneWidget);
    await tap(t, 'Go on'); expect(find.text('Who is its admin?'), findsOneWidget);
    await t.enterText(field('Name of its admin'), 'sam'); await t.enterText(field('Password'), 'secret'); await tap(t, 'Go on');
    expect(did(h).last, 'POST /v1/moving/login {"name":"sam","password":"secret"}'); expect(find.text('Who is who?'), findsOneWidget);
    await tap(t, 'alexander, 88'); await tap(t, find.text('Leave out').last);
    await tap(t, 'guest, Nothing'); await tap(t, find.text('guest, new here'));
    await tap(t, 'Go on'); expect(find.text('What comes along'), findsOneWidget); expect(find.text('245 movies and 1,020 episodes'), findsOneWidget);
    await tap(t, 'Playlists'); await tap(t, 'Bring it all');
    expect(did(h), contains('POST /v1/library/folders {"name":"Westerns","path":"/media/westerns","kind":"films"}'));
    final plan = jsonDecode(did(h).last.substring('POST /v1/moving/start '.length)) as Map, people = plan['people'] as Map;
    expect([plan['seen'], plan['lists'], plan['hand'], plan['folders']], [true, false, false, {'l1': 'films', 'l2': 'f2'}]);
    expect([people['p0'], people['p2'], (people['p4'] as Map)['new']['name']], [{'is': {'who': h.people[0].id}}, 'leave', 'guest']);
    expect(find.textContaining('watched'), findsOneWidget); expect(find.text('This goes on by itself. You can close this page.'), findsOneWidget);
    for (var i = 0; i < 14; i++) { await t.pump(const Duration(seconds: 1)); await wait(t); }
    expect(find.text('Everything is here'), findsOneWidget); expect(find.text('1,353 movies and episodes seen'), findsOneWidget);
    await tap(t, '4 titles are not'); expect(find.text('Sam saw it on 3 May 2025'), findsOneWidget); expect(find.text('Noor, 41 min left'), findsOneWidget); await tap(t, 'Back');
    await tap(t, 'From another server'); expect(did(h).last, 'DELETE /v1/moving {}'); expect(find.text('Bring everything from'), findsOneWidget);
    expect(h.home.said.where((s) => s.contains('secret')), hasLength(1));
    await shut(t);
  });

  testWidgets('moving over: with a code, and what goes wrong', (t) async {
    final h = house();
    h.home.answers['POST /v1/moving/login'] = (_) => throw Homes.refusal(const {'why': 'Wrong password', 'words': 'The name or the password is wrong.'});
    await show(t, const MovingScreen(), h, size: computer);
    await t.enterText(field('Address'), 'old.example:8096'); await t.enterText(field('Name of its admin'), 'sam'); await tap(t, 'Go on'); expect(find.text('The name or the password is wrong.'), findsOneWidget);
    await tap(t, 'With a code instead'); expect(find.text('482913'), findsOneWidget);
    h.home.answers['GET /v1/moving/code'] = (_) => {'done': true}; await t.pump(const Duration(seconds: 2)); await wait(t); expect(find.text('Who is who?'), findsOneWidget);
    await tap(t, 'Back');
    h.home.answers['POST /v1/moving/look'] = (_) => {'kind': 'plex', 'name': 'x', 'address': 'x'};
    await t.enterText(field('Address'), 'plex.example'); await t.pump(const Duration(seconds: 1)); await wait(t); expect(find.text('This is Plex. It cannot be brought over yet.'), findsOneWidget);
    // It stopped: the reason, and it goes on where it was.
    await shut(t);
    h.home.answers['GET /v1/moving'] = (_) => {'on': false, 'done': false, 'why': 'Jellyfin does not answer any more.', 'people': <Object>[]};
    await show(t, const MovingScreen(), h, size: computer); expect(find.text('It stopped'), findsOneWidget); expect(find.text('Jellyfin does not answer any more.'), findsOneWidget);
    await tap(t, 'Go on'); expect(find.text('Who is who?'), findsOneWidget);
    await shut(t);
  });

  testWidgets('with the keyboard and a screen reader', (t) async {
    final reader = t.ensureSemantics(), h = house(calm: true);
    await show(t, settings, h, size: computer);
    expect(find.bySemanticsLabel('Shows, 186 shows, 9,412 episodes'), findsOneWidget); expect(find.bySemanticsLabel('Add a folder'), findsOneWidget);
    await tap(t, 'Add a folder');
    for (var i = 0; i < 30 && find.text('Where are your movies?').evaluate().isEmpty; i++) {
      await t.sendKeyEvent(LogicalKeyboardKey.tab); await t.pump();
      if (FocusManager.instance.primaryFocus?.context?.findAncestorWidgetOfExactType<Press>()?.label == 'Movies') { await t.sendKeyEvent(LogicalKeyboardKey.enter); await wait(t); }
    }
    expect(find.text('Where are your movies?'), findsOneWidget);
    await t.sendKeyEvent(LogicalKeyboardKey.escape); await wait(t); expect(find.text('What is in the folder?'), findsOneWidget);
    await shut(t);
    reader.dispose();
  });

  test('a name with a year, and how the ways of folders look', () {
    expect([nameAndYear('Metropolis 1927'), nameAndYear('Metropolis (1927)'), nameAndYear('1917'), nameAndYear(' A Trip ')], [('Metropolis', 1927), ('Metropolis', 1927), ('1917', 0), ('A Trip', 0)]);
    expect(FolderKind.of('strange'), FolderKind.mixed);
  });
}

Object? _german(Object? v) => switch (v) {
  final List<dynamic> l => [for (final x in l) _german(x)],
  final Map<dynamic, dynamic> m => <String, Object?>{for (final e in m.entries) '${e.key}': const {'name', 'words', 'label', 'about'}.contains(e.key) && e.value != '' ? '${e.value} Benachrichtigungseinstellungen Donaudampfschifffahrtsgesellschaft' : _german(e.value)},
  _ => v,
};
