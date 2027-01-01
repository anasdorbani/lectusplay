import 'dart:convert';

import 'package:flutter/foundation.dart' show debugDefaultTargetPlatformOverride;
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/demo_home.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/faces.dart';
import 'package:lectusplay/limits.dart';
import 'package:lectusplay/record.dart';
import 'package:lectusplay/links.dart';
import 'package:lectusplay/main.dart';
import 'package:lectusplay/parts.dart';
import 'package:lectusplay/screens/admin.dart';
import 'package:lectusplay/screens/login.dart';
import 'package:lectusplay/screens/people.dart';
import 'package:lectusplay/screens/sign_in.dart' show Entry;
import 'package:lectusplay/screens/services.dart' show ServicesPane;
import 'package:lectusplay/screens/settings.dart';
import 'package:lectusplay/screens/time_up.dart';
import 'package:lectusplay/setup.dart';
import 'package:lectusplay/start.dart';
import 'package:material_ui/material_ui.dart';

import 'look.dart';

/// The people of the drawings, with invented groups.
class House extends Demo {
  House({bool pin = true}) : clock = DateTime(2026, 12, 28, 17) {
    // Colours and characters by their place, as the set can change.
    final f = faces, c = colors;
    kept['people'] = [for (final (i, n) in const ['Sam', 'Noor', 'Alex', 'Kids'].indexed) <String, dynamic>{'id': '$i', 'name': n, 'face': f.isEmpty ? '' : f[i], 'color': c.isEmpty ? '' : c[i], 'kids': i == 3, 'admin': i == 0}];
    if (pin) setPinOf('0', '1234');
    setLimit('2', const Limit({}).withRule('1', 0, false, ['7']).but('services', ['1']));
    setLimit('3', Limit.kids.but('minutes', 120).but('until', '20:30').but('services', ['1']).withRule('1', 1, true, ['0', '1', '2', '3', '4']));
  }
  DateTime clock;
  @override
  DateTime get now => clock;
  @override
  List<Service> get services => const [Service(id: 1, name: 'My TV', channels: 1240, movies: 18300, shows: 4120), Service(id: 2, name: 'Second TV', on: false), Service(id: 3, name: 'Holiday films', kind: 'folder', movies: 38)];
  static const films = [('Cartoons', 84), ('Films for children', 612), ('Animals and nature', 38), ('Learning', 57), ('Family films', 940), ('Music', 46), ('Sports', 210), ('News', 132), ('Crime', 418), ('Horror', 377)];
  bool many = false, longer = false;
  Set<String> veiled = const {};
  @override
  bool shows(String id) => me.admin || !veiled.contains(id);
  @override
  Future<List<Sort>> sorts(int service) async => service != 1 ? const [] : [
    for (final (i, x) in films.indexed) Sort('1:1:$i', 1, x.$1, count: x.$2), const Sort('1:1:x', 1, 'Not for children', adult: true, count: 5),
    if (longer) for (var i = 10; i < 20; i++) Sort('1:1:$i', 1, 'Films ${i + 1}', count: 9),
    for (var i = 0; i < (many ? 400 : 8); i++) Sort('1:0:$i', 0, 'Channels of group ${i + 1}', count: 7 * i + 3), const Sort('1:2:1', 2, 'Drama', count: 75),
  ];
  @override
  Set<String> get leftOut => const {};
}

/// As it is read from the file.
dynamic said(Object o) => jsonDecode(jsonEncode(o));

Future<void> tap(WidgetTester t, Finder f) async { await t.ensureVisible(f.first); await t.pump(); await t.tap(f.first); for (var i = 0; i < 6; i++) { await t.pump(const Duration(milliseconds: 150)); } }
Future<void> digits(WidgetTester t, String s) async {
  for (final d in s.split('')) { await t.sendKeyEvent(LogicalKeyboardKey(LogicalKeyboardKey.digit0.keyId + int.parse(d))); await t.pump(const Duration(milliseconds: 20)); }
  for (var i = 0; i < 6; i++) { await t.pump(const Duration(milliseconds: 150)); }
}
Finder shut() => label('Close');
Finder label(String s) => find.byWidgetPredicate((w) => w is Press && w.label == s || w is Semantics && w.properties.label == s).hitTestable();

void main() {
  setUp(() { deck = Deck(); Engine.others.clear(); });

  group('what was set', () {
    test('only, not and what is new', () {
      const news = Sort('1:0:5', 0, 'News'), fresh = Sort('1:0:99', 0, 'New');
      final not = Limit.none.withRule('a', 0, false, ['5']), only = Limit.none.withRule('a', 0, true, ['5']);
      expect([not.allows('a', news), not.allows('a', fresh), only.allows('a', news), only.allows('a', fresh)], [false, true, true, false]);
      expect(not.raw, {'groups': {'a:0': {'mode': 'not', 'ids': ['5']}}});
      expect(not.withRule('a', 0, false, []).raw, isEmpty);
      expect(only.withRule('a', 0, true, []).allows('a', news), isFalse);
      expect(Limit.none.but('services', ['b']).allows('a', news), isFalse);
      expect(Limit.kids.allows('a', const Sort('1:1:3', 1, 'x', adult: true)), isFalse);
      expect(useService(Limit.none, ['a', 'b'], 'a', false).services, ['b']);
      expect(useService(const Limit({'services': ['b']}), ['a', 'b'], 'a', true).services, isNull, reason: 'all of them, also later ones');
    });

    test('a child from before has the limits of a child until the admin changes them, others none', () {
      final d = Demo()..kept['people'] = said([{'id': '0', 'name': 'Me'}, {'id': '5', 'name': 'Kid', 'kids': true}, {'id': '6', 'name': 'Two'}]);
      expect([d.people.first.admin, d.limitOf('0').raw, d.limitOf('6').raw, d.limitOf('5').raw], [true, isEmpty, isEmpty, {'age': 12, 'record': false, 'settings': false}]);
      d.setLimit('5', d.limitOf('5').but('age', null).but('record', null).but('settings', null));
      expect(d.limitOf('5').raw, isEmpty, reason: 'not again');
      d.setLimit('0', Limit.kids);
      expect(d.limitOf('0').raw, isEmpty);
      d.become('5');
      expect([d.maySet, d.mayRecord], [true, true]);
      d.become('0');
      d..setLimit('6', const Limit({'settings': false, 'record': false}))..become('6');
      expect([d.maySet, d.mayRecord], [false, false]);
      d.handOver('6');
      expect([d.limitOf('6').raw, d.maySet, d.kept['limits']], [isEmpty, true, isNot(contains('6'))]);
    });

    test('minutes of all devices count, 30 more, and a new day', () {
      final h = House()..become('3');
      h.kept['used'] = said({'3': {'2026-12-28': {'tv': 100}, '2026-12-20': {'tv': 9}}});
      expect(h.timeLeft('3'), const Duration(minutes: 20));
      for (var i = 0; i < 19 * 60 + 30; i++) { h.countPlayed(const Duration(seconds: 1)); }
      expect([h.timeLeft('3'), h.timeUp, h.kept['used']], [const Duration(seconds: 30), false, {'3': {'2026-12-28': {'tv': 100, 'here': 19}}}]);
      for (var i = 0; i < 90; i++) { h.countPlayed(const Duration(seconds: 1)); }
      expect(h.timeUp, isTrue);
      h.giveMore('3');
      expect([h.timeUp, h.timeLeft('3')], [false, const Duration(minutes: 30)]);
      h.clock = DateTime(2026, 12, 29, 9);
      expect(h.timeLeft('3'), const Duration(hours: 2));
      h.become('0');
      h.countPlayed(const Duration(minutes: 5));
      expect([h.timeLeft('0'), (h.kept['used'] as Map).keys], [null, ['3']]);
    });

    test('until 20:30, and again from 06:00', () {
      final h = House()..setLimit('2', const Limit({'until': '20:30'}))..setLimit('1', const Limit({'until': '00:30'}));
      Duration? at(int d, int hour, int m, [String who = '2']) { h.clock = DateTime(2026, 12, d, hour, m); return h.timeLeft(who); }
      expect([at(28, 20, 0), at(28, 23, 0)!.isNegative, at(29, 5, 59)!.isNegative, at(29, 6, 0)], [const Duration(minutes: 30), true, true, const Duration(hours: 14, minutes: 30)]);
      expect([at(28, 23, 30, '1'), at(29, 0, 29, '1'), at(29, 0, 31, '1')!.isNegative], [const Duration(hours: 1), const Duration(minutes: 1), true]);
      at(28, 22, 0);
      h.giveMore('2');
      expect(h.timeLeft('2'), const Duration(minutes: 30), reason: 'from now on, not from 20:30');
      h.become('2'); expect(h.hearLeft, const Duration(minutes: 30), reason: 'the evening ends music, too'); h.become('0'); expect(h.hearLeft, null);
      at(29, 1, 0);
      h.giveMore('2');
      expect(h.timeLeft('2'), const Duration(minutes: 30));
    });

    test('seen as somebody else nothing is kept', () {
      final h = House()..kept['own'] = said({'3': {'searches': ['trains']}});
      h.see('3');
      expect([h.me.name, h.me.admin, h.searches, h.maySet], ['Kids', false, ['trains'], false]);
      h.searched('boats');
      h.countPlayed(const Duration(minutes: 3));
      expect([h.searches, (h.kept['own'] as Map)['3'], h.kept['used'], h.timeUp], [['boats', 'trains'], {'searches': ['trains']}, null, false]);
      h.see(null);
      expect([h.me.name, h.searches], ['Sam', isEmpty]);
    });

    test('in words', () {
      final h = House();
      expect([for (final p in h.people) h.noteOf(p)], ['Admin', 'Everything', 'My TV, some groups', 'Up to 12, 2 h a day']);
    });
  });

  group('the pages', () {
    for (final (n, s) in sizes) {
      testWidgets('one person, $n', (t) => look(t, 'admin-person-$n', s, library: House(), home: const PeopleScreen(who: '3')));
      testWidgets('groups, $n', (t) => look(t, 'admin-groups-$n', s, library: House(), home: const SeesScreen('3'), then: () => tap(t, find.text('Movies'))));
      testWidgets('many groups, $n', (t) => look(t, 'admin-many-$n', s, library: House()..many = true, home: const SeesScreen('3')));
      testWidgets('time over, $n', (t) => look(t, 'admin-timeup-$n', s, library: House()..become('3'), home: const TimeUp()));
      testWidgets('services, $n', (t) => look(t, 'admin-services-$n', s, library: House(), home: const SettingsScreen(page: 'services')));
    }
    testWidgets('people on a phone', (t) => look(t, 'admin-people-phone', phone, library: House(), home: const SettingsScreen(page: 'people')));
    for (final (n, s) in const [('phone', phone), ('tablet', tablet), ('computer', computer)]) {
      for (final p in const ['Age', 'Time', 'TV services']) { testWidgets('$p, $n', (t) => look(t, 'admin-${p.split(' ').last.toLowerCase()}-panel-$n', s, library: House(), home: const PeopleScreen(who: '3'), then: () => tap(t, find.text(p)))); }
      testWidgets('one service, $n', (t) => look(t, 'admin-service-$n', s, library: House(), home: const SettingsScreen(page: 'services'), then: () => tap(t, find.text('My TV'))));
      testWidgets('the admin, $n', (t) => look(t, 'admin-self-$n', s, library: House(), home: const PeopleScreen(who: '0')));
    }
  });

  group('what they do', () {
    testWidgets('a tick, all and none, new groups', (t) async {
      final h = House()..many = true;
      await look(t, 'admin-ticks', computer, library: h, home: const SeesScreen('3'), then: () async {
        await tap(t, find.text('None'));
        expect(h.limitOf('3').rule('1', 0)!.ids, hasLength(400));
        await tap(t, find.text('All'));
        expect(h.limitOf('3').rule('1', 0), isNull);
        await t.enterText(find.byType(EditableText), 'group 12');
        await t.pump();
        await tap(t, find.text('None'));
        expect(h.limitOf('3').rule('1', 0)!.ids, {'11', for (var i = 119; i < 129; i++) '$i'}, reason: 'only what was found');
        await tap(t, find.text('New groups'));
        final r = h.limitOf('3').rule('1', 0)!;
        // Movies were "only" already, so the switch was off and shows new ones now; what is seen stays the same.
        expect([r.only, r.ids.contains('11'), h.limitOf('3').rule('1', 1)!.only, h.limitOf('3').rule('1', 1)!.ids], [false, true, false, {'5', '6', '7', '8', '9', 'x'}]);
        await tap(t, find.text('New groups'));
        expect([h.limitOf('3').rule('1', 0)!.only, h.limitOf('3').rule('1', 0)!.ids.length, h.limitOf('3').rule('1', 1)!.ids], [true, 389, {'0', '1', '2', '3', '4'}]);
      });
    });

    testWidgets('none is also none for adults, and only of the kind that is shown', (t) async {
      final h = House()..longer = true;
      await look(t, 'admin-none', computer, library: h, home: const SeesScreen('1'), then: () async {
        await tap(t, label('Movies'));
        await tap(t, find.text('None'));
        final l = h.limitOf('1');
        expect([l.rule('1', 1)!.ids, l.rule('1', 0), l.rule('1', 2), l.allows('1', const Sort('1:1:x', 1, 'x', adult: true))], [{for (var i = 0; i < 20; i++) '$i', 'x'}, null, null, false]);
        await tap(t, find.text('All'));
        expect(h.limitOf('1').groups, isEmpty);
      });
    });

    test('30 minutes more move both, the minutes and the hour', () {
      final h = House();
      h.setLimit('3', Limit.none.but('minutes', 60).but('until', '19:00'));
      h.clock = DateTime(2026, 12, 28, 18, 50);
      expect(h.timeLeft('3')!.inMinutes, 10);
      h.giveMore('3');
      expect(h.timeLeft('3')!.inMinutes, 40);
      h.setLimit('3', Limit.none.but('minutes', 60));
      expect(h.timeLeft('3')!.inMinutes, 90);
      h.clock = DateTime(2026, 12, 29, 18, 50);
      expect(h.timeLeft('3')!.inMinutes, 60, reason: 'only that day');
    });

    testWidgets('the first limit asks for a PIN when the admin has none', (t) async {
      final h = House(pin: false);
      await look(t, 'admin-first', computer, library: h, home: const PeopleScreen(who: '1'), then: () async {
        await tap(t, find.text('Recording'));
        expect(find.text('Choose a PIN'), findsOneWidget);
        await tap(t, shut());
        expect([h.limitOf('1').record, h.hasPin], [true, false], reason: 'nothing is set without it');
        await tap(t, find.text('Recording'));
        await digits(t, '2468'); await digits(t, '2468');
        expect([h.limitOf('1').record, h.hasPin], [false, true]);
        await tap(t, find.text('May change settings'));
        expect(h.limitOf('1').settings, isFalse, reason: 'asked once');
      });
    });

    testWidgets('remove and hand over', (t) async {
      DemoHome.one.joined = false; addTearDown(() => DemoHome.one.joined = true); // at a Home several can be admin, test/care_test.dart
      final h = House();
      await look(t, 'admin-hand-over', computer, library: h, home: const PeopleScreen(who: '0'), then: () async {
        expect(label('Remove Sam'), findsNothing);
        await tap(t, find.text('Alex'));
        await tap(t, label('Remove Alex')); await tap(t, find.text('Remove'));
        expect(h.people.map((p) => p.name), ['Sam', 'Noor', 'Kids']);
        await tap(t, find.text('Kids'));
        expect(find.text('Make admin'), findsNothing);
        await tap(t, find.text('Noor'));
        await tap(t, find.text('Make admin')); await tap(t, find.text('Make admin').last);
        await digits(t, '1111');
        expect(h.people.first.admin, isTrue);
        await digits(t, '1234');
        expect([for (final p in h.people) if (p.admin) p.name], ['Noor']);
      });
    });

    testWidgets('others do not see services, devices and people', (t) async {
      for (final (who, left) in const [('1', true), ('3', false)]) {
        await look(t, 'admin-settings-$who', computer, library: House()..become(who), home: const SettingsScreen());
        for (final s in const ['TV services', 'Your devices', 'People']) { expect(find.text(s), findsNothing, reason: s); }
        expect(find.text('Player'), left ? findsWidgets : findsNothing);
      }
    });

    testWidgets('five minutes before a note, then it is over, and the PIN gives more', (t) async {
      final h = House()..become('3')..kept['used'] = said({'3': {'2026-12-28': {'tv': 114}}});
      await look(t, 'admin-over', computer, library: h, home: const Scaffold(body: Text('Home')), then: () async {
        deck.play(const Playing('x', title: 'A film'));
        await t.pump(const Duration(seconds: 1));
        for (var i = 0; i < 50; i++) { await t.pump(const Duration(seconds: 1)); }
        expect(find.text('5 minutes left'), findsNothing);
        deck.engine!.pause();
        for (var i = 0; i < 600; i++) { await t.pump(const Duration(seconds: 1)); }
        expect(h.timeLeft('3')!.inMinutes, 5, reason: 'a pause does not count');
        deck.engine!.play();
        for (var i = 0; i < 14; i++) { await t.pump(const Duration(seconds: 1)); }
        expect(find.text('5 minutes left'), findsOneWidget);
        for (var i = 0; i < 10; i++) { await t.pump(const Duration(seconds: 1)); }
        expect(find.text('5 minutes left'), findsNothing, reason: 'quiet');
        for (var i = 0; i < 300; i++) { await t.pump(const Duration(seconds: 1)); }
        expect([find.text('That’s it for today').evaluate().length, deck.engine], [1, null]);
        await tap(t, find.text('30 minutes more'));
        await digits(t, '9999');
        expect(h.timeUp, isTrue);
        await digits(t, '1234');
        expect([h.timeUp, find.text('That’s it for today').evaluate().length, h.unlocked], [false, 0, false]);
        deck.play(const Playing('y', title: 'A film'));
        for (var i = 0; i < 3; i++) { await t.pump(const Duration(seconds: 1)); }
        expect(deck.engine, isNotNull);
        deck.close();
      });
    });

    testWidgets('see it as somebody, and back', (t) async {
      final h = House();
      await look(t, 'admin-as', computer, library: h, home: const Shelter(), then: () async {
        await tap(t, find.text('Open'));
        await tap(t, label('See it as Kids'));
        expect([h.me.name, find.byType(PeopleScreen).evaluate().length], ['Kids', 0]);
        await tap(t, label('Stop seeing it as Kids'));
        expect([h.me.name, find.byType(PeopleScreen).evaluate().length], ['Sam', 1]);
        await tap(t, label('See it as Kids'));
        expect(await t.binding.handlePopRoute(), isTrue);
        await t.pump(const Duration(milliseconds: 300));
        expect(h.me.name, 'Sam');
        await tap(t, label('See it as Kids'));
      });
    });
  });

  group('nobody gets in as the admin without the PIN', () {
    Future<void> open(WidgetTester t, House h) async {
      debugDefaultTargetPlatformOverride = TargetPlatform.linux;
      t.view.physicalSize = computer; t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      await t.runAsync(fonts);
      h.choose('intro', 'off');
      await t.pumpWidget(LectusPlay(library: h, start: true));
      await t.pump(const Duration(milliseconds: 600));
    }
    Future<void> over(WidgetTester t) async { await t.pumpWidget(const SizedBox()); await t.pump(const Duration(seconds: 1)); debugDefaultTargetPlatformOverride = null; }

    testWidgets('when the app opens, also with the question switched off', (t) async {
      final h = House()..choose('askwho', 'false');
      await open(t, h);
      expect([find.text('Who’s watching?').evaluate().length, Start.inside], [1, false]);
      expect(shut(), findsNothing);
      await tap(t, label('Sam, asks for the PIN'));
      expect(find.text('Enter your PIN'), findsOneWidget);
      await tap(t, shut()); // going back
      expect([find.text('Who’s watching?').evaluate().length, Start.inside], [1, false]);
      await t.binding.handlePopRoute(); await t.pump(const Duration(milliseconds: 300));
      expect(Start.inside, isFalse);
      // The pencil and Add are the admin's, and nobody is that yet.
      for (final s in ['Change people', 'Add somebody']) { await tap(t, label(s)); expect(find.text('Enter your PIN'), findsOneWidget, reason: s); await tap(t, shut()); }
      await tap(t, label('Sam, asks for the PIN'));
      await digits(t, '0000');
      expect(Start.inside, isFalse);
      await digits(t, '1234');
      await t.pump(const Duration(seconds: 1));
      expect([find.text('Who’s watching?').evaluate().length, Start.inside, h.me.name], [0, true, 'Sam']);
      await over(t);
    });

    testWidgets('alone with a PIN', (t) async {
      final h = House();
      for (final id in ['1', '2', '3']) { h.removePerson(id); }
      await open(t, h);
      expect(Start.inside, isFalse);
      await tap(t, label('Sam, asks for the PIN'));
      await digits(t, '1234');
      await t.pump(const Duration(seconds: 1));
      expect(Start.inside, isTrue);
      await over(t);
    });

    testWidgets('from somebody else, by the small picture', (t) async {
      final h = House()..become('1');
      h.setPinOf('2', '7777');
      await open(t, h);
      await tap(t, label('Noor'));
      await t.pump(const Duration(seconds: 1));
      expect([Start.inside, h.me.name], [true, 'Noor']);
      Start.ask(); await t.pump(const Duration(milliseconds: 400));
      expect(label('Noor'), findsWidgets);
      await tap(t, label('Sam, asks for the PIN'));
      await digits(t, '7777');
      expect(h.me.name, 'Noor');
      await tap(t, shut());
      await tap(t, label('Alex, asks for the PIN'));
      await digits(t, '7777');
      await t.pump(const Duration(seconds: 1));
      expect(h.me.name, 'Alex');
      await over(t);
    });

    testWidgets('one stream for everybody is the admin\'s to choose, and only with a Home', (t) async {
      final lib = House(pin: false), sid = lib.sidOf(1), words = find.text('One stream for everyone');
      await look(t, 'service-shared-phone', phone, library: lib, home: const Scaffold(body: SingleChildScrollView(child: ServicesPane(only: 1))));
      await tap(t, words);
      expect([lib.shares(sid), find.bySemanticsLabel('One stream for everyone, on').evaluate().length], [true, 1]);
      await tap(t, words);
      expect(lib.shares(sid), false);
      final h = DemoHome.one; addTearDown(() => h..joined = true..admin = true);
      for (final f in [() => h.admin = false, () => h..admin = true..joined = false]) { f(); lib.rename(2, 'Second TV'); await t.pump(); expect(words, findsNothing); }
    });

    testWidgets('how somebody signs in to the home: the admin sees everybody, the others change their own', (t) async {
      final h = DemoHome.one, had = h.names; h.said.clear(); addTearDown(() => h.names = had);
      final lib = House(pin: false);
      Finder field(String n) => find.descendant(of: find.byWidgetPredicate((w) => w is Entry && w.name == n), matching: find.byType(EditableText));
      Future<void> set(String p) async { await t.enterText(field('New password'), p); await t.enterText(field('The same again'), p); await tap(t, label('Save')); }
      await look(t, 'admin-login-phone', phone, library: lib, home: const PeopleScreen(who: '1'));
      expect([find.text('Password').evaluate().length, find.text('Not set').evaluate().length], [1, 1]);
      await tap(t, find.text('Password'));
      expect([find.text('Password for Noor'), find.text('With it Noor signs in on any other device.')], everyElement(findsOneWidget));
      expect(t.widget<EditableText>(field('Name')).controller.text, 'Noor');
      await set('password');
      expect([h.said, find.byType(LoginEdit).evaluate().length, find.text('Set').evaluate().length], [['setLogin 1 Noor password'], 0, 1]);
      await t.pumpWidget(const SizedBox());
      lib.become('1');
      await look(t, 'person-login-phone', phone, library: lib, home: PersonEdit(lib.people[1]));
      await tap(t, find.text('Password'));
      expect(find.text('Remove'), findsNothing);
      await set('another one');
      expect(h.said.last, 'setLogin 1 Noor another one');
      await t.pumpWidget(const SizedBox());
      await look(t, 'person-other-phone', phone, library: lib, home: PersonEdit(lib.people[2]));
      expect(find.text('Password'), findsNothing);
    });

    testWidgets('when who watches is removed on another device', (t) async {
      final h = House()..become('1');
      await open(t, h);
      await tap(t, label('Noor'));
      await t.pump(const Duration(seconds: 1));
      h.removePerson('1'); // it is the admin's turn now
      await t.pump(const Duration(milliseconds: 600));
      expect([h.me.name, Start.inside, find.text('Who’s watching?').evaluate().length], ['Sam', false, 1]);
      await over(t);
    });

    testWidgets('a reminder and links while the PIN is asked', (t) async {
      Links.begin(); // before the app, as in main
      final h = House();
      Plan due(Channel c) => Plan(id: 1, record: false, channel: c, title: 'Evening news', start: h.now, stop: h.now.add(const Duration(hours: 1)));
      final c = (await h.channels()).first;
      plans = Plans(lib: h); addTearDown(() { plans.dispose(); plans = Plans(); });
      await open(t, h);
      await tap(t, label('Sam, asks for the PIN'));
      plans.word.value = due(c); await t.pump(const Duration(milliseconds: 400));
      expect([find.text('Evening news is starting').evaluate().length, label('Watch').evaluate().length], [0, 0]);
      for (final l in ['lectusplay://film?key=1:1:1000', 'lectusplay://join?at=192.168.1.9:8300&key=${'0' * 32}', 'lectusplay://allow?at=192.168.1.9:8300&ask=${'0' * 16}', 'https://example.com/film/1']) {
        await t.binding.handlePushRoute(l); await t.pump(const Duration(milliseconds: 400));
        expect([t.takeException(), Start.inside, deck.engine, find.text('Enter your PIN').evaluate().isNotEmpty], [null, false, null, true], reason: l);
      }
      for (var i = 0; i < 4 && shut().evaluate().isNotEmpty; i++) { await tap(t, shut()); }
      expect([find.text('Who’s watching?').evaluate().length, Start.inside], [1, false]);
      await tap(t, label('Sam, asks for the PIN')); await digits(t, '1234'); await t.pump(const Duration(seconds: 1));
      expect([Start.inside, find.text('Evening news is starting').evaluate().length], [true, 1], reason: 'it waited');
      plans.word.value = null; await t.pump(const Duration(seconds: 1));
      await over(t);
    });

    testWidgets('a hidden channel is not named by a reminder or a recording', (t) async {
      final h = House()..become('3');
      final all = await h.channels(), c = all.first;
      h.veiled = {c.id};
      Plan plan(int id, bool record, String state) => Plan(id: id, record: record, channel: c, title: 'Evening news', start: h.now, stop: h.now.add(const Duration(hours: 1)), state: state);
      plans = Plans(lib: h, folder: null)..all.add(plan(1, true, 'now')); addTearDown(() { plans.all.clear(); plans.dispose(); plans = Plans(); });
      expect(plans.shown, isEmpty);
      await look(t, 'admin-card', computer, library: h, home: const Scaffold(body: SizedBox.expand()), then: () async {
        plans.word.value = plan(2, false, 'wait'); await t.pump(const Duration(milliseconds: 400));
        expect(find.textContaining('Evening news'), findsNothing);
        plans.word.value = plan(3, true, 'now'); await t.pump(const Duration(milliseconds: 400));
        expect([find.textContaining('Evening news').evaluate().length, find.textContaining(c.name).evaluate().length, find.text('A recording has started').evaluate().length, label('Stop recording').evaluate().length], [0, 0, 1, 0]);
        h.become('0'); await t.pump(const Duration(milliseconds: 400));
        expect(find.text('Evening news is being recorded'), findsOneWidget);
        plans.word.value = null; await t.pump(const Duration(milliseconds: 400));
      });
    });

    testWidgets('a link to what is the admin’s', (t) async {
      final h = House()..become('3');
      late BuildContext c;
      bool? ok;
      await look(t, 'admin-link', computer, library: h, home: Scaffold(body: Builder(builder: (x) { c = x; return const Text('Home'); })), then: () async {
        askAdmin(c).then((v) => ok = v); await t.pump(const Duration(milliseconds: 400));
        await digits(t, '1111');
        expect(ok, isNull);
        await digits(t, '1234');
        expect([ok, h.unlocked, h.me.name], [true, false, 'Kids'], reason: 'it opens this one thing');
      });
    });
  });
}

class Shelter extends StatelessWidget {
  const Shelter({super.key});
  @override
  Widget build(BuildContext context) => Scaffold(body: Center(child: TextButton(onPressed: () => Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => const PeopleScreen(who: '3'))), child: const Text('Open'))));
}
