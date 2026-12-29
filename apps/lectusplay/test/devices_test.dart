import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show ExternalLibrary;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/demo_home.dart';
import 'package:lectusplay/home.dart';
import 'package:lectusplay/home_sync.dart';
import 'package:lectusplay/links.dart';
import 'package:lectusplay/outside.dart';
import 'package:lectusplay/parts.dart' show MainButton;
import 'package:lectusplay/rust/frb_generated.dart';
import 'package:lectusplay/screens/devices.dart';
import 'package:lectusplay/screens/login.dart';
import 'package:lectusplay/screens/sign_in.dart' show Entry;

import 'look.dart';
import 'setup_test.dart' show all, at, press, show;

/// Sample titles with a sample Home.
class House extends Demo implements HomeHost {
  House(this.home, {super.empty}) : super(at: at);
  @override
  final DemoHome home;
  @override
  dynamic noSuchMethod(Invocation i) => super.noSuchMethod(i);
}

/// Long enough for what begins only after the next frame.
Future<void> wait(WidgetTester t, [int ms = 500]) async { for (var i = 0; i < 3; i++) { await t.runAsync(() => Future<void>.delayed(Duration.zero)); await t.pump(Duration(milliseconds: ms ~/ 3 + 1)); } await t.pump(const Duration(milliseconds: 300)); }

/// A computer that can be the home itself.
class Here extends HomeHere {
  @override
  bool on = false, busy = false;
  @override
  String why = '';
  NoHome? wrong;
  @override
  bool get there => true;
  @override
  String get address => on ? '192.168.1.31:18333' : '';
  @override
  Future<void> start() async { final w = wrong; wrong = null; if (w != null) throw w; on = true; notifyListeners(); }
  @override
  Future<void> stop() async { on = false; notifyListeners(); }
}

/// For this test, this computer can be the home.
Here here({bool on = false}) { addTearDown(() => HomeHere.one = HomeHere()); return HomeHere.one = Here()..on = on; }
const fresh = FoundHome(address: '192.168.1.20', id: 'h', name: 'LectusPlay Home', new_: true);
Finder go(String n) => find.widgetWithText(MainButton, n);
Finder field(String n) => find.descendant(of: find.byWidgetPredicate((w) => w is Entry && w.name == n), matching: find.byType(EditableText));

const tv = GuestOut(ask: '0011223344556677', name: 'Fire TV', kind: 'tv', digits: '47');
const key = '00112233445566778899aabbccddeeff';

void main() {
  // What an address may be is decided in the core: apps/r.sh lectusplay/rust cargo build --release
  setUpAll(() async {
    var d = Directory.current;
    while (!File('${d.path}/tests/fake_tv.py').existsSync()) { d = d.parent; }
    await RustLib.init(externalLibrary: ExternalLibrary.open(Platform.environment['LECTUSPLAY_BRIDGE'] ?? '${d.path}/apps/lectusplay/rust/target/release/liblectusplay_bridge.so'));
  });
  group('pictures', () {
    for (final (n, s) in all) {
      testWidgets('joined on $n', (t) => look(t, 'devices-$n', s, library: House(DemoHome()), home: const DevicesScreen()));
      testWidgets('not joined on $n', (t) => look(t, 'devices-alone-$n', s, library: House(DemoHome(joined: false)), home: const DevicesScreen()));
      testWidgets('this computer can be the home on $n', (t) { here(); return look(t, 'home-here-$n', s, library: House(DemoHome(joined: false)), home: const DevicesScreen()); });
      testWidgets('this computer is the home on $n', (t) { here(on: true); return look(t, 'home-on-$n', s, library: House(DemoHome()), home: const DevicesScreen()); });
      testWidgets('a server on $n', (t) => look(t, 'server-$n', s, home: const ServerPage()));
      testWidgets('asking on $n', (t) => look(t, 'join-$n', s, library: House(DemoHome(joined: false)), home: const JoinHome()));
      testWidgets('nothing found on $n', (t) => look(t, 'join-none-$n', s, library: House(DemoHome(joined: false)..near = const []), home: const JoinHome()));
      testWidgets('typing a code on $n', (t) => look(t, 'join-code-$n', s, library: House(DemoHome(joined: false)), home: const JoinHome(), then: () => t.tap(find.text('Type a code'))));
      testWidgets('in on $n', (t) async {
        final h = DemoHome(joined: false);
        await look(t, 'join-done-$n', s, library: House(h), home: JoinHome(onDone: () {}), then: () async => h.letting!.complete());
      });
      testWidgets('let it in on $n', (t) => look(t, 'allow-$n', s, library: House(DemoHome()..guests = const [tv])));
    }
  });
  group('signing in, pictures', () {
    Future<void> typed(WidgetTester t) async { await t.enterText(field('Name'), 'Sam'); await t.enterText(field('Password'), 'password'); }
    for (final (n, s) in const [...all, ('small', Size(360, 640)), ('side', Size(844, 390)), ('laptop', Size(1280, 800)), ('big', Size(2560, 1440))]) {
      testWidgets('found on $n', (t) => look(t, 'login-$n', s, library: House(DemoHome(joined: false)), home: const LoginPage(), then: () => typed(t)));
      testWidgets('a new home on $n', (t) => look(t, 'login-new-$n', s, library: House(DemoHome(joined: false)..near = const [fresh]), home: const LoginPage(), then: () => typed(t)));
      testWidgets('nothing found on $n', (t) => look(t, 'login-none-$n', s, library: House(DemoHome(joined: false)..near = const []), home: const LoginPage()));
      testWidgets('too many tries on $n', (t) async {
        final h = DemoHome(joined: false)..wrong = const NoHome(code: 'many', words: 'Too many tries. Wait 43 seconds.');
        await look(t, 'login-many-$n', s, library: House(h), home: const LoginPage(), then: () async { await typed(t); await t.testTextInput.receiveAction(TextInputAction.go); });
        await t.pumpWidget(const SizedBox());
      });
      testWidgets('a login on $n', (t) => look(t, 'login-edit-$n', s, library: House(DemoHome()), home: const LoginEdit(Person(id: '0', name: 'Sam'), had: 'Sam')));
    }
  });

  tearDown(() => Links.listen(null));

  testWidgets('signing in: Enter goes on, a wrong password, too many tries, then in as that person', (t) async {
    final h = DemoHome(joined: false)..near = const [FoundHome(address: '192.168.1.20', id: 'h', name: 'LectusPlay Home', new_: false, logins: true)], lib = House(h);
    await show(t, const LoginPage(), lib: lib); await wait(t);
    expect([find.text('LectusPlay Home'), find.text('On this network')], everyElement(findsOneWidget));
    await t.tap(go('Sign in')); await wait(t);
    expect(find.text('Type your name'), findsOneWidget);
    await t.enterText(field('Name'), 'Sam'); await t.testTextInput.receiveAction(TextInputAction.next); await t.pump();
    expect(t.widget<EditableText>(field('Password')).focusNode.hasFocus, isTrue);
    h.wrong = const NoHome(code: 'login', words: 'x');
    await t.enterText(field('Password'), 'wrong one'); await t.testTextInput.receiveAction(TextInputAction.go); await wait(t);
    expect(find.text('The name or the password is not right'), findsOneWidget);
    h.wrong = const NoHome(code: 'many', words: 'Too many tries. Wait 3 seconds.');
    await t.testTextInput.receiveAction(TextInputAction.go); await t.pump();
    expect(find.text('Too many tries. Wait 3 s'), findsOneWidget);
    final tries = h.said.length;
    await t.testTextInput.receiveAction(TextInputAction.go); await t.pump(const Duration(seconds: 1));
    expect([h.said.length, find.text('Too many tries. Wait 2 s').evaluate().length], [tries, 1]);
    await t.pump(const Duration(seconds: 1)); await t.pump(const Duration(seconds: 1));
    h.wrong = const NoHome(code: 'away', words: 'Home does not answer.');
    await t.tap(go('Sign in')); await wait(t);
    expect(find.text('Home does not answer.'), findsOneWidget);
    await t.tap(press('Show the password')); await t.pump();
    expect(t.widget<EditableText>(field('Password')).obscureText, isFalse);
    await t.enterText(field('Password'), 'password'); await t.tap(go('Sign in')); await wait(t);
    expect([h.said.last, h.joined, lib.me.id], ['login 192.168.1.20 Sam password', true, '0']);
  });

  testWidgets('signing in: several homes, or an address', (t) async {
    final h = DemoHome(joined: false)..near = const [FoundHome(address: '192.168.1.20', id: 'h', name: 'LectusPlay Home', new_: false), FoundHome(address: '192.168.1.31', id: 'i', name: 'Attic', new_: false)];
    await show(t, const LoginPage(), lib: House(h)); await wait(t);
    await t.enterText(field('Name'), 'Sam'); await t.enterText(field('Password'), 'password');
    await t.tap(find.text('LectusPlay Home')); await wait(t);
    await t.tap(find.text('Attic')); await wait(t);
    expect(find.text('Attic'), findsOneWidget);
    await t.tap(find.text('Attic')); await wait(t);
    await t.tap(find.text('Type an address')); await wait(t);
    await t.tap(go('Sign in')); await wait(t);
    expect(find.textContaining('This is not an address'), findsOneWidget);
    await t.enterText(field('Address of your home'), '192.168.1.9'); await t.tap(go('Sign in')); await wait(t);
    expect(h.said, ['login 192.168.1.9 Sam password']);
  });

  testWidgets('a home where nobody has a login says so', (t) async {
    final h = DemoHome(joined: false)..near = const [FoundHome(address: '192.168.1.20', id: 'h', name: 'LectusPlay Home', new_: false)]..wrong = const NoHome(code: 'login', words: 'x');
    await show(t, const LoginPage(), lib: House(h)); await wait(t);
    await t.enterText(field('Name'), 'Sam'); await t.enterText(field('Password'), 'password'); await t.tap(go('Sign in')); await wait(t);
    expect(find.text('Nobody has a login there yet. Use a code'), findsOneWidget);
  });

  testWidgets('a new home: make the login, and go on after a mistake without joining twice', (t) async {
    final h = DemoHome(joined: false)..near = const [fresh];
    await show(t, const LoginPage(), lib: House(h)); await wait(t);
    expect([find.text('Make your login'), find.text('New, on this network'), find.text('Without a login')], everyElement(findsOneWidget));
    expect(find.text('Type a code'), findsNothing);
    await t.enterText(field('Name'), 'Sam'); await t.enterText(field('Password'), 'short'); await t.tap(press('Start this home')); await wait(t);
    expect([find.text('At least 6 characters').evaluate().length, h.said], [1, isEmpty]);
    await t.enterText(field('Password'), 'password'); await t.tap(press('Start this home')); await wait(t);
    expect(h.said, ['join 192.168.1.20 ', 'setLogin 0 Sam password']);
  });

  testWidgets('signing in with a code goes to the same home', (t) async {
    final h = DemoHome(joined: false);
    await show(t, Builder(builder: (c) => Center(child: TextButton(onPressed: () => Navigator.push(c, MaterialPageRoute<void>(builder: (_) => const LoginPage())), child: const Text('go')))), lib: House(h));
    await t.tap(find.text('go')); await wait(t);
    await t.tap(press('Type a code')); await wait(t);
    await t.enterText(find.byType(EditableText), '482913'); await wait(t);
    expect(h.said, ['join 192.168.1.20 482913']);
    await t.tap(find.text('Start watching')); await wait(t);
    expect([find.byType(JoinHome), find.byType(LoginPage)], everyElement(findsNothing));
  });

  testWidgets('this computer is the home: on, joined, off again', (t) async {
    final h = DemoHome(joined: false), c = here();
    await show(t, const DevicesScreen(), lib: House(h), size: const Size(1280, 1400)); await wait(t);
    expect(find.text('Found at 192.168.1.20'), findsOneWidget);
    c.wrong = const NoHome(code: 'port', words: 'Another program has the port');
    await t.tap(press('Use this computer as the home, off')); await wait(t);
    expect([h.joined, find.text('Another program has the port').evaluate().length], [false, 1]);
    await t.pump(const Duration(seconds: 6)); await wait(t);
    await t.tap(press('Use this computer as the home, off')); await wait(t);
    expect(h.said.where((s) => s.startsWith('join')), ['join 127.0.0.1:18333 ']);
    expect([find.text('This computer is the home'), find.text('192.168.1.31:18333'), find.text('Add a device')], everyElement(findsOneWidget));
    expect(find.text('Leave'), findsNothing);
    await t.tap(press('This computer is the home, on')); await wait(t);
    await t.tap(find.text('Stop')); await wait(t);
    expect([h.joined, c.on], [false, false]);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('no switch where it cannot be the home; the server page copies and opens', (t) async {
    final went = <String>[], was = Outside.open;
    Outside.open = (u) async { went.add(u); return true; }; addTearDown(() => Outside.open = was);
    await show(t, const DevicesScreen(), lib: House(DemoHome(joined: false)..near = const []), size: const Size(500, 1400)); await wait(t);
    expect(find.text('Use this computer as the home'), findsNothing);
    expect(find.text('Not found in this network'), findsOneWidget);
    await t.tap(press('How')); await wait(t);
    await t.tap(press('Windows')); await t.tap(press('Open the guide')); await wait(t);
    expect(went, [endsWith('releases/latest/download/lectusplay-home-windows.exe'), endsWith('README.md')]);
    expect(find.text(ServerPage.docker), findsOneWidget);
  });

  testWidgets('a login is changed: twice the same, a name somebody has, removed', (t) async {
    final h = DemoHome();
    await show(t, const LoginEdit(Person(id: '0', name: 'Sam'), had: 'Sam'), lib: House(h), size: const Size(500, 1000)); await wait(t);
    await t.enterText(field('New password'), 'password'); await t.enterText(field('The same again'), 'passwort'); await t.tap(press('Save')); await wait(t);
    expect([find.text('The two are not the same').evaluate().length, h.said], [1, isEmpty]);
    h.wrong = const NoHome(code: 'name', words: 'Somebody else has this name');
    await t.enterText(field('The same again'), 'password'); await t.tap(press('Save')); await wait(t);
    expect(find.text('Somebody else has this name'), findsOneWidget);
    await t.tap(press('Remove')); await wait(t);
    await t.tap(press('Remove').last); await wait(t);
    expect(h.said.last, 'removeLogin 0');
  });


  testWidgets('large text and small phones', (t) async {
    for (final w in [const DevicesScreen(), const JoinHome(), const LoginPage(), const ServerPage(), const LoginEdit(Person(id: '0', name: 'Sam'), had: 'Sam')]) {
      await show(t, w, lib: House(DemoHome(joined: w is DevicesScreen)), size: const Size(320, 568), text: 2);
      await wait(t);
      expect(t.takeException(), isNull);
      await t.pumpWidget(const SizedBox());
    }
  });

  testWidgets('switches, sync, letting go, leaving', (t) async {
    final h = DemoHome();
    await show(t, const DevicesScreen(), lib: House(h), size: const Size(500, 1600));
    await wait(t);
    await t.tap(press('Settings, off')); await wait(t);
    expect(h.off, isEmpty);
    await t.tap(press('Bring everything up to date now')); await wait(t);
    expect(h.said, ['sync']);
    await t.tap(find.text('iPhone')); await wait(t);
    await t.tap(find.text('Remove')); await wait(t);
    expect(h.said.last, 'letGo c');
    expect(find.text('iPhone'), findsNothing);
    await t.tap(find.text('Type a code')); await wait(t);
    expect(find.text('482 913'), findsOneWidget);
    await t.tap(find.text('Leave')); await wait(t);
    await t.tap(find.text('Leave').last); await wait(t);
    expect([h.said.last, h.joined], ['leave', false]);
    expect(press('Sign in'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('somebody who is not the admin changes nothing', (t) async {
    final h = DemoHome()..admin = false..guests = const [tv];
    await show(t, const DevicesScreen(), lib: House(h), size: const Size(500, 1600));
    await wait(t);
    expect(find.text('Only the admin adds devices and changes what is shared'), findsOneWidget);
    for (final s in ['Leave', 'Type a code', 'Progress and history', 'Let Fire TV in?']) { expect(find.text(s), findsNothing); }
    await t.tap(find.text('iPhone')); await wait(t);
    expect(h.said, isEmpty);
    // The admin takes over the device, and is asked.
    h..admin = true..tell(); await wait(t);
    expect(find.text('Let Fire TV in?'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('joining: found by itself, let in on another device', (t) async {
    final h = DemoHome(joined: false);
    var done = 0;
    await show(t, JoinHome(onDone: () => done++), lib: House(h));
    await wait(t);
    expect(h.said, ['ask 192.168.1.20']);
    expect([find.text('47'), find.text('This number shows there too')], everyElement(findsOneWidget));
    h.letting!.complete(); await wait(t);
    await t.tap(find.text('Start watching')); await wait(t);
    expect(done, 1);
  });

  testWidgets('joining: the first device, only after a press', (t) async {
    final h = DemoHome(joined: false)..near = const [FoundHome(address: '192.168.1.20', id: 'h', name: 'LectusPlay Home', new_: true)];
    await show(t, const JoinHome(), lib: House(h));
    await wait(t);
    expect(h.said, isEmpty);
    await t.tap(find.text('LectusPlay Home')); await wait(t);
    expect(h.said, ['join 192.168.1.20 ']);
    expect(find.text('You’re in'), findsOneWidget);
  });

  testWidgets('joining: an address, a wrong code, the right one', (t) async {
    final h = DemoHome(joined: false)..near = const [];
    await show(t, const JoinHome(), lib: House(h));
    await wait(t);
    await t.enterText(find.byType(EditableText), '192.168.1.9'); await t.tap(press('Join')); await wait(t);
    expect(h.said, ['ask 192.168.1.9']);
    await t.tap(find.text('Type a code')); await wait(t);
    h.wrong = const NoHome(code: 'code', words: 'This code is not right');
    await t.enterText(find.byType(EditableText), '111111'); await wait(t);
    expect(find.text('This code is not right'), findsOneWidget);
    await t.enterText(find.byType(EditableText), '482913'); await wait(t);
    expect([h.said.last, h.joined], ['join 192.168.1.9 482913', true]);
  });

  testWidgets('let it in: anywhere, once, and gone when another device answered', (t) async {
    final h = DemoHome();
    await show(t, const Scaffold(body: SizedBox()), lib: House(h));
    h..guests = const [tv]..tell(); await wait(t);
    expect([find.text('Let Fire TV in?'), find.text('47')], everyElement(findsOneWidget));
    h..guests = const []..tell(); await wait(t);
    expect(find.text('Let Fire TV in?'), findsNothing);
    expect(h.said, isEmpty);
    h..guests = const [GuestOut(ask: '1', name: 'Pixel', kind: 'phone', digits: '12')]..tell(); await wait(t);
    await t.tap(find.text('Let it in')); await wait(t);
    expect(h.said, ['answer 1 true']);
    // Put away without an answer: it does not come back by itself.
    const other = GuestOut(ask: '2', name: 'MacBook', kind: 'computer', digits: '80');
    h..guests = const [other]..tell(); await wait(t);
    await t.tapAt(const Offset(10, 10)); await wait(t);
    h.tell(); await wait(t);
    expect(find.text('Let MacBook in?'), findsNothing);
    expect(h.said.length, 1);
    await wait(t, 6000);
  });

  group('links', () {
    Uri join(String at, [String k = key]) => Uri(scheme: 'lectusplay', host: 'join', queryParameters: {'at': at, 'key': k});
    Future<void> follow(WidgetTester t, Uri u) async { await t.runAsync(() async => WidgetsBinding.instance.handlePushRoute('$u')); await wait(t); }

    testWidgets('a device with nothing joins at once', (t) async {
      final h = DemoHome(joined: false);
      Links.begin();
      await show(t, const Scaffold(body: SizedBox()), lib: House(h, empty: true));
      await follow(t, join('192.168.1.20:18333'));
      expect(h.said, ['join 192.168.1.20:18333 $key']);
      expect(find.text('You’re in'), findsOneWidget);
    });

    testWidgets('one with services of its own, or another home, asks', (t) async {
      final h = DemoHome(joined: false);
      await show(t, const Scaffold(body: SizedBox()), lib: House(h));
      await follow(t, join('192.168.1.21:18333'));
      expect([find.text('Join this home?'), h.said], [findsOneWidget, isEmpty]);
      await t.tap(find.text('No')); await wait(t);
      expect(h.said, isEmpty);
      h..joined = true..address = '192.168.1.20';
      await follow(t, join('192.168.1.22:18333'));
      expect(find.text('Join another home?'), findsOneWidget);
      await t.tap(find.text('Join')); await wait(t);
      expect(h.said, ['join 192.168.1.22:18333 $key']);
    });

    testWidgets('bad ones do nothing', (t) async {
      final h = DemoHome(joined: false);
      await show(t, const Scaffold(body: SizedBox()), lib: House(h, empty: true));
      for (final u in [join('8.8.8.8:18333'), join('home.example:18333'), join('192.168.1.20@evil.example'), join('192.168.1.23:18333', 'short'), Uri.parse('lectusplay://other?at=192.168.1.20'), Uri.parse('https://example.com/join')]) { await follow(t, u); }
      expect(h.said, isEmpty);
      await wait(t, 6000);
    });

    testWidgets('allow asks here, and never answers by itself', (t) async {
      final h = DemoHome();
      await show(t, const Scaffold(body: SizedBox()), lib: House(h));
      await follow(t, Uri.parse('lectusplay://allow?at=192.168.1.20%3A18333&ask=0011223344556677'));
      expect([find.text('Let Fire TV in?'), h.said], [findsOneWidget, isEmpty]);
      await t.tap(find.text('No')); await wait(t);
      expect(h.said, ['answer 0011223344556677 false']);
    });
  });
}
