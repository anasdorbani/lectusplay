import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Step;
import 'package:lectusplay/data.dart';
import 'package:lectusplay/portal.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/main.dart';
import 'package:lectusplay/screens/remote.dart';
import 'package:lectusplay/screens/services.dart';
import 'package:lectusplay/screens/settings.dart';
import 'package:lectusplay/screens/sign_in.dart';
import 'package:lectusplay/screens/update.dart';
import 'package:lectusplay/tv_link.dart';

import 'look.dart';

const all = [('phone', phone), ('tablet', tablet), ('upright', upright), ('computer', computer)];
const small = Size(360, 640);
final at = DateTime(2026, 12, 28, 20, 59);
const fresh = Fresh('1.1', ['Use only one of your TV services', 'Episodes show the day they came out', 'Films start faster after a pause'], bytes: 28000000);
const film = {'page': 'Player', 'sleep': 0, 'now': {'title': 'Metropolis', 'sub': '', 'pic': 'a1', 'live': false, 'paused': false, 'list': false, 'alike': true, 'pos': 2292, 'len': 8940}};

/// A library whose answers the test decides.
class Desk extends Demo {
  Desk({super.empty}) : super(at: at);
  final logins = <SignIn>[];
  var flow = StreamController<List<Step>>();
  Completer<void>? installing;
  void Function(double)? progress;
  @override
  Stream<List<Step>> signIn(SignIn login, {int? service}) { logins.add(login); flow = StreamController(); return flow.stream; }
  @override
  Future<void> install(void Function(double part) p) { progress = p; return (installing = Completer()).future; }
}

Future<void> show(WidgetTester t, Widget home, {Library? lib, Size size = phone, double text = 1}) async {
  t.view.physicalSize = size; t.view.devicePixelRatio = 1;
  t.platformDispatcher.textScaleFactorTestValue = text;
  addTearDown(t.view.reset); addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
  await t.runAsync(fonts);
  await t.pumpWidget(LectusPlay(library: lib ?? Demo(at: at), home: home));
  await t.pump();
}

Future<void> wait(WidgetTester t, [int ms = 500]) async { await t.pump(); await t.pump(Duration(milliseconds: ms)); }
Finder field(String name) => find.descendant(of: find.byWidgetPredicate((w) => w is Entry && w.name == name), matching: find.byType(EditableText));
Finder press(String label) => find.bySemanticsLabel(label);
String text(WidgetTester t, String name) => t.widget<EditableText>(field(name)).controller.text;
Future<void> fill(WidgetTester t) async {
  await t.enterText(field('Server address'), 'tv.example.com:8080');
  await t.enterText(field('Username'), 'living-room');
  await t.enterText(field('Password'), 'password');
}

void main() {
  group('pictures', () {
    for (final (n, s) in all) {
      testWidgets('services on $n', (t) => look(t, 'services-$n', s, home: const ServicesScreen()));
      testWidgets('settings on $n', (t) => look(t, 'settings-$n', s, home: const SettingsScreen()));
      testWidgets('sign in on $n', (t) async {
        final lib = Desk();
        await look(t, 'signin-$n', s, library: lib, home: const SignInScreen(), then: () async {
          await fill(t);
          await t.tap(find.text('Sign in'));
          await t.pump();
          lib.flow.add(const [Step('Signed in', done: true), Step('Channels', done: true, note: '1,240'), Step('Movies', note: '9,400 so far')]);
        });
      });
      testWidgets('update on $n', (t) => look(t, 'update-$n', s, library: Demo(at: at)..fresh = fresh));
      testWidgets('remote on $n', (t) async {
        final tv = FakeTv(state: film, art: File('assets/demo/film-1.jpg').readAsBytesSync());
        TvLink.one = tv;
        await tv.connect('192.168.1.20', '1234');
        await look(t, 'remote-$n', s, home: const RemoteScreen());
      });
    }
    testWidgets('first sign in', (t) => look(t, 'signin-first', phone, library: Demo(at: at, empty: true)));
    testWidgets('sign in still', (t) => look(t, 'signin-still', phone, home: const SignInScreen(), then: () => fill(t)));
    for (final (n, s) in all) {
      testWidgets('portal on $n', (t) => look(t, 'portal-$n', s, home: const SignInScreen(), then: () async {
        await t.tap(find.text('Stalker portal')); await wait(t);
        await t.enterText(field('Portal address'), 'tv.example.com/c/'); await t.enterText(field('MAC address'), '00:1A:79:12:34:56');
      }));
    }
    testWidgets('sign in failed', (t) async {
      final lib = Desk();
      await look(t, 'signin-failed', phone, library: lib, home: const SignInScreen(), then: () async {
        await fill(t); await t.tap(find.text('Sign in')); await t.pump();
        lib.flow.add(const [Step('Signing in', failed: true, note: 'The password is not right.')]);
        unawaited(lib.flow.close());
      });
    });
    testWidgets('remote, not connected', (t) { TvLink.one = FakeTv(); return look(t, 'remote-connect', phone, home: const RemoteScreen()); });
    testWidgets('remote on a flat phone', (t) async {
      TvLink.one = FakeTv(state: film, art: File('assets/demo/film-1.jpg').readAsBytesSync());
      await TvLink.one.connect('192.168.1.20', '1234');
      await look(t, 'remote-flat', flat, home: const RemoteScreen());
    });
    testWidgets('update on a flat phone', (t) => look(t, 'update-flat', flat, library: Demo(at: at)..fresh = fresh));
    testWidgets('remove', (t) => look(t, 'services-remove', phone, home: const ServicesScreen(), then: () => t.tap(press('Remove'))));
    testWidgets('addresses', (t) => look(t, 'services-addresses', phone, home: const ServicesScreen(), then: () => t.tap(press('Addresses'))));
    testWidgets('addresses on a computer', (t) => look(t, 'services-addresses-computer', computer, home: const ServicesScreen(), then: () => t.tap(press('Addresses'))));
    testWidgets('updating a service', (t) async {
      final lib = Desk();
      await look(t, 'services-updating', phone, library: lib, home: const ServicesScreen(), then: () async {
        await t.tap(press('Update now, 2 h ago')); await t.pump();
        lib.flow.add(const [Step('Signed in', done: true), Step('Channels', done: true, note: '1,240'), Step('Movies', note: '9,400 so far')]);
      });
      await t.tap(press('Stop the update')); await wait(t);
    });
    testWidgets('typing on the TV', (t) async {
      TvLink.one = FakeTv(state: {'page': 'Search', 'field': {'id': 's1', 'label': 'Movies, shows, channels', 'text': '', 'now': true}});
      await TvLink.one.connect('192.168.1.20', '1234');
      await look(t, 'remote-typing', phone, home: const RemoteScreen(), then: () async => t.pump(const Duration(seconds: 1)));
    });
    testWidgets('installing', (t) async {
      for (final (n, s, b) in [('phone', phone, 'Update now'), ('computer', computer, 'Restart')]) {
        final lib = Desk()..fresh = fresh;
        await look(t, 'update-installing-$n', s, library: lib, then: () async { await t.tap(find.text(b)); await t.pump(); lib.progress!(.4); });
        await t.pumpWidget(const SizedBox());
      }
    });
    testWidgets('new things', (t) => look(t, 'update-news', computer, library: Demo(at: at)..fresh = fresh, then: () => t.tap(find.text('What’s new'))));
  });

  group('small phone, large text', () {
    for (final (n, w) in [('services', const ServicesScreen()), ('settings', const SettingsScreen()), ('sign in', const SignInScreen()), ('first', const SignInScreen(first: true)), ('remote', const RemoteScreen())]) {
      testWidgets(n, (t) async {
        TvLink.one = FakeTv(state: film);
        if (n == 'remote') await TvLink.one.connect('10.0.0.2', '1234');
        await show(t, w, size: small, text: 1.3);
        await wait(t);
        t.view.viewInsets = const FakeViewPadding(bottom: 280);
        await wait(t);
        expect(t.takeException(), isNull);
      });
    }
    testWidgets('update, also in landscape', (t) async {
      for (final s in [small, flat, upright, computer]) {
        await show(t, const Scaffold(body: Stack(fit: StackFit.expand, children: [UpdateNotice()])), lib: Demo(at: at)..fresh = const Fresh('1.1', ['One', 'Two'], store: true), size: s, text: 1.3);
        await wait(t);
        expect(find.textContaining('MB'), findsNothing);
        expect(t.takeException(), isNull);
      }
    });
    testWidgets('every button is at least 44', (t) async {
      final h = t.ensureSemantics();
      TvLink.one = FakeTv(state: film);
      await TvLink.one.connect('10.0.0.2', '1234');
      for (final w in [const ServicesScreen(), const SettingsScreen(), const SignInScreen(), const RemoteScreen()]) {
        await show(t, w, size: small);
        await wait(t);
        await expectLater(t, meetsGuideline(iOSTapTargetGuideline));
        await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
      }
      h.dispose();
    });
  });

  group('sign in', () {
    testWidgets('a pasted list becomes one field for each', (t) async {
      final lib = Desk();
      await show(t, const SignInScreen(), lib: lib);
      t.binding.defaultBinaryMessenger.setMockMethodCallHandler(SystemChannels.platform, (c) async => c.method == 'Clipboard.getData' ? {'text': 'http://a.example.com:80\nhttp://b.example.com\r\n\n  http://c.example.com\n'} : c.method == 'Clipboard.hasStrings' ? {'value': true} : null);
      await t.tap(field('Server address'));
      await t.pump();
      await t.state<EditableTextState>(field('Server address')).pasteText(SelectionChangedCause.keyboard);
      await wait(t);
      expect(text(t, 'Server address'), 'http://a.example.com:80');
      expect(text(t, 'Server address 2'), 'http://b.example.com');
      expect(text(t, 'Server address 3'), 'http://c.example.com');
      await t.tap(press('Remove this address').first);
      await t.pump();
      expect(text(t, 'Server address 2'), 'http://c.example.com');
      await t.tap(press('Add another address'));
      await t.pump();
      expect(field('Server address 3'), findsOneWidget);
      await t.enterText(field('Username'), 'me');
      await t.enterText(field('Password'), 'pw');
      await t.ensureVisible(find.text('Sign in'));
      await t.tap(find.text('Sign in'));
      await t.pump();
      expect(lib.logins.single.addresses, ['http://a.example.com:80', 'http://c.example.com']);
      expect((lib.logins.single.user, lib.logins.single.password), ('me', 'pw'));
    });
    testWidgets('says what is missing', (t) async {
      final lib = Desk();
      await show(t, const SignInScreen(), lib: lib);
      await t.enterText(field('Username'), 'me');
      await t.tap(find.text('Sign in'));
      await t.pump();
      expect(find.text('Type the server address'), findsOneWidget);
      expect(find.text('Type your username'), findsNothing);
      expect(find.text('Type your password'), findsOneWidget);
      expect(lib.logins, isEmpty);
      await t.tap(find.text('Playlist link'));
      await wait(t);
      await t.tap(find.text('Sign in'));
      await t.pump();
      expect(find.text('Paste the link of your playlist'), findsOneWidget);
      await t.enterText(field('Playlist link'), 'http://a.example.com/list.m3u');
      await t.tap(find.text('Sign in'));
      await t.pump();
      expect(lib.logins.single.playlist, 'http://a.example.com/list.m3u');
    });
    testWidgets('a Stalker portal', (t) async {
      final lib = Desk();
      await show(t, const SignInScreen(only: true), lib: lib);
      expect(find.text('Playlist link'), findsNothing);
      await t.tap(find.text('Stalker portal')); await wait(t);
      expect(field('Username'), findsNothing);
      await t.tap(find.text('Sign in')); await t.pump();
      expect(find.text('Type the address of the portal'), findsOneWidget);
      expect(find.textContaining('Type the MAC address'), findsOneWidget);
      await t.enterText(field('Portal address'), 'http://tv.example.com/c/');
      await t.enterText(field('MAC address'), '00-1a-79-12-34-ab');
      await t.tap(press('It also has a username')); await t.pump();
      await t.enterText(field('Username'), 'ann'); await t.enterText(field('Password'), 'lamp');
      await t.ensureVisible(find.text('Sign in')); await t.tap(find.text('Sign in')); await t.pump();
      final l = lib.logins.single;
      expect([l.addresses.single, l.user, l.password], ['http://tv.example.com/c/', '00:1A:79:12:34:AB', 'ann:lamp']);
      expect([macOf('001a791234ab'), macOf('00:1a:79'), macOf('ann')], ['00:1A:79:12:34:AB', null, null]);
    });
    testWidgets('steps, then stop', (t) async {
      final lib = Desk();
      await show(t, const SignInScreen(), lib: lib);
      await fill(t);
      await t.tap(find.text('Sign in'));
      await t.pump();
      lib.flow.add(const [Step('Signed in', done: true), Step('Movies', note: '9,400 so far')]);
      await wait(t, 50);
      expect(find.text('9,400 so far'), findsOneWidget);
      expect(find.byType(Turning), findsOneWidget);
      expect(find.text('Sign in'), findsNothing);
      await t.tap(find.text('Stop'));
      await t.pump();
      expect(lib.flow.hasListener, isFalse);
      expect(find.text('Sign in'), findsOneWidget);
      expect(find.text('Signed in'), findsNothing);
      expect(text(t, 'Username'), 'living-room');
    });
    testWidgets('a failure keeps the form', (t) async {
      final lib = Desk();
      await show(t, const SignInScreen(), lib: lib);
      await fill(t);
      for (final broken in [false, true]) {
        await t.tap(find.text('Sign in'));
        await t.pump();
        broken ? lib.flow.addError(const SocketException('x')) : lib.flow.add(const [Step('Signing in', failed: true, note: 'The password is not right.')]);
        unawaited(lib.flow.close());
        await wait(t);
        expect(find.text(broken ? 'Look at your connection, then try again.' : 'The password is not right.'), findsOneWidget);
        expect([text(t, 'Server address'), text(t, 'Username'), text(t, 'Password')], ['tv.example.com:8080', 'living-room', 'password']);
        expect(find.byType(SignInScreen), findsOneWidget);
      }
    });
    testWidgets('goes to the app when it is finished', (t) async {
      final lib = Desk();
      await show(t, Builder(builder: (c) => GestureDetector(onTap: () => Navigator.of(c).push(MaterialPageRoute<void>(builder: (_) => const SignInScreen())), child: const Text('app'))), lib: lib);
      await t.tap(find.text('app'));
      await wait(t);
      await fill(t);
      await t.tap(find.text('Sign in'));
      await t.pump();
      lib.flow.add(const [Step('Signed in', done: true)]);
      unawaited(lib.flow.close());
      await wait(t); await wait(t);
      expect(find.byType(SignInScreen), findsNothing);
    });
    testWidgets('the eye shows the password, and first has no close button', (t) async {
      await show(t, const SignInScreen(first: true));
      expect(press('Close'), findsNothing);
      expect(t.widget<EditableText>(field('Password')).obscureText, isTrue);
      await t.tap(press('Show the password'));
      await t.pump();
      expect(t.widget<EditableText>(field('Password')).obscureText, isFalse);
      expect(t.widget<EditableText>(field('Password')).autofillHints, [AutofillHints.password]);
      expect(t.widget<EditableText>(field('Password')).autocorrect, isFalse);
    });
  });

  group('services', () {
    testWidgets('several can be on, each is turned by itself', (t) async {
      final lib = Demo(at: at);
      await show(t, const ServicesScreen(), lib: lib);
      expect(find.text('Off. Its login, lists and history are kept.'), findsOneWidget);
      await t.ensureVisible(press('Use Second TV, off')); await t.pump();
      await t.tap(press('Use Second TV, off'));
      await wait(t);
      expect([for (final s in lib.services) s.on], [true, true]);
      expect(find.text('Off. Its login, lists and history are kept.'), findsNothing);
      await t.ensureVisible(press('Use My TV, on')); await t.pump();
      await t.tap(press('Use My TV, on'));
      await wait(t);
      expect([for (final s in lib.services) s.on], [false, true]);
      expect(find.text('Off. Its login, lists and history are kept.'), findsOneWidget);
    });
    testWidgets('remove asks first', (t) async {
      final lib = Demo(at: at);
      await show(t, const ServicesScreen(), lib: lib);
      await t.tap(press('Remove')); await wait(t);
      await t.tap(find.text('Keep')); await wait(t);
      expect(lib.services.length, 2);
      await t.tap(press('Remove')); await wait(t);
      await t.tap(find.text('Remove').last); await wait(t);
      expect(lib.services.single.name, 'Second TV');
    });
    testWidgets('an update shows its steps and can be stopped', (t) async {
      final lib = Desk();
      await show(t, const ServicesScreen(), lib: lib);
      await t.tap(press('Update now, 2 h ago'));
      await t.pump();
      lib.flow.add(const [Step('Channels', note: '620 so far')]);
      await wait(t);
      expect(find.text('620 so far'), findsOneWidget);
      await t.tap(press('Stop the update'));
      await wait(t);
      expect(lib.flow.hasListener, isFalse);
      expect(find.text('620 so far'), findsNothing);
      await t.tap(press('Update now, 2 h ago'));
      await t.pump();
      lib.flow.add(const [Step('Channels', done: true, note: '1,300')]);
      unawaited(lib.flow.close());
      await wait(t);
      expect(find.text('1,300'), findsOneWidget);
      await t.pump(const Duration(seconds: 3)); await wait(t);
      expect(find.text('1,300'), findsNothing);
    });
    testWidgets('addresses with their speed', (t) async {
      await show(t, const ServicesScreen());
      await t.tap(press('Addresses')); await wait(t);
      for (final s in ['tv.example.com:8080', '48 ms', '95 ms', 'Checking', 'Not working']) { expect(find.text(s), findsOneWidget); }
    });
    testWidgets('settings: clearing the history asks', (t) async {
      final lib = Demo(at: at);
      await show(t, const SettingsScreen(page: 'player'), lib: lib);
      await wait(t);
      await t.ensureVisible(press('Clear history')); await t.tap(press('Clear history')); await wait(t);
      expect(lib.resume, isNotEmpty);
      await t.tap(find.text('Clear')); await wait(t);
      expect(lib.resume, isEmpty);
    });
  });

  group('update', () {
    Future<Desk> open(WidgetTester t, {Size size = phone, Fresh f = fresh}) async {
      final lib = Desk()..fresh = f;
      await show(t, ListenableBuilder(listenable: lib, builder: (_, _) => Scaffold(body: Stack(fit: StackFit.expand, children: [const Center(child: TextField()), if (lib.fresh != null) const UpdateNotice()]))), lib: lib, size: size);
      await wait(t);
      return lib;
    }
    testWidgets('later, by the button and by dragging', (t) async {
      var lib = await open(t);
      expect(find.text('28 MB'), findsOneWidget);
      await t.tap(find.text('Later')); await wait(t); await wait(t);
      expect(lib.fresh, isNull);
      expect(find.byType(UpdateNotice), findsNothing);
      lib = await open(t);
      await t.drag(find.text('LectusPlay 1.1 is ready'), const Offset(0, 40)); await wait(t);
      expect(lib.fresh, isNotNull);
      await t.drag(find.text('LectusPlay 1.1 is ready'), const Offset(0, 260)); await wait(t); await wait(t);
      expect(lib.fresh, isNull);
    });
    testWidgets('install, then a failure gives the button back', (t) async {
      final lib = await open(t);
      await t.tap(find.text('Update now')); await wait(t);
      lib.progress!(.4); await wait(t);
      expect(t.getSemantics(find.bySemanticsLabel('Updating')).value, '40%');
      await t.tap(find.text('Later'), warnIfMissed: false); await wait(t);
      expect(lib.fresh, isNotNull);
      lib.installing!.completeError(const SocketException('x')); await wait(t);
      expect(find.text('The update did not work. Try again.'), findsOneWidget);
      lib.installing = null;
      await t.tap(find.text('Update now')); await wait(t);
      expect(lib.installing, isNotNull);
      expect(find.text('The update did not work. Try again.'), findsNothing);
    });
    testWidgets('from a store', (t) async {
      final lib = await open(t, f: const Fresh('1.1', ['One'], bytes: 28000000, store: true));
      expect(find.text('28 MB'), findsNothing);
      await t.tap(find.text('Open the store')); await t.pump();
      expect(lib.installing, isNotNull);
    });
    testWidgets('the card does not block the app, and opens the list', (t) async {
      await open(t, size: tablet);
      expect(find.text(fresh.news[1]), findsNothing);
      await t.tap(find.byType(TextField)); await wait(t);
      expect(t.widget<EditableText>(find.byType(EditableText)).focusNode.hasFocus, isTrue);
      await t.tap(find.text('What’s new')); await wait(t);
      expect(find.text(fresh.news[1]), findsOneWidget);
    });
  });

  group('remote', () {
    Future<FakeTv> open(WidgetTester t, [Map<String, Object?> state = film]) async {
      final tv = FakeTv(state: state);
      TvLink.one = tv;
      await tv.connect('192.168.1.20', '1234');
      await show(t, const RemoteScreen());
      await wait(t, 100);
      tv.asked.clear();
      return tv;
    }
    testWidgets('holding a direction repeats, a tap does not', (t) async {
      final tv = await open(t);
      await t.tap(press('Down')); await wait(t, 600);
      expect(tv.done, [{'what': 'key', 'key': 'down'}]);
      tv.asked.clear();
      final g = await t.startGesture(t.getCenter(press('Up')));
      await t.pump(const Duration(milliseconds: 420)); await t.pump(const Duration(milliseconds: 130)); await t.pump(const Duration(milliseconds: 130));
      await g.up(); await wait(t, 800);
      expect(tv.done, [{'what': 'key', 'key': 'up'}, for (var i = 1; i < 4; i++) {'what': 'key', 'key': 'up', 'again': i}]);
    });
    testWidgets('every button', (t) async {
      final tv = await open(t);
      for (final b in ['OK', 'Back', 'Home', 'Back 10 seconds', 'Pause', 'Forward 10 seconds', 'Subtitles', 'Sound', 'List']) { await t.tap(press(b).last); await t.pump(); }
      expect(tv.done, [
        {'what': 'key', 'key': 'ok'}, {'what': 'key', 'key': 'back'}, {'what': 'go', 'to': 'home'}, {'what': 'seek', 'to': 2282}, {'what': 'key', 'key': 'playpause'}, {'what': 'seek', 'to': 2292}, {'what': 'key', 'key': 'subs'}, {'what': 'key', 'key': 'sound'}, {'what': 'alike'},
      ]);
      tv.asked.clear();
      await t.tap(press('Sleep timer')); await wait(t);
      await t.tap(find.text('30 min')); await wait(t);
      expect(tv.done, [{'what': 'sleep', 'minutes': 30}]);
    });
    testWidgets('watch here instead', (t) async {
      final tv = await open(t);
      await t.tap(press('Watch here instead')); await wait(t);
      expect(tv.done, [{'what': 'stop'}]);
    });
    testWidgets('keys of a computer', (t) async {
      final tv = await open(t);
      for (final k in [LogicalKeyboardKey.arrowLeft, LogicalKeyboardKey.enter, LogicalKeyboardKey.backspace, LogicalKeyboardKey.space]) { await t.sendKeyEvent(k); }
      await t.sendKeyDownEvent(LogicalKeyboardKey.arrowUp); await t.pump(); await t.sendKeyRepeatEvent(LogicalKeyboardKey.arrowUp); await t.sendKeyUpEvent(LogicalKeyboardKey.arrowUp);
      await t.pump();
      expect(tv.done, [for (final k in ['left', 'ok', 'back', 'playpause', 'up']) {'what': 'key', 'key': k}, {'what': 'key', 'key': 'up', 'again': 1}]);
    });
    testWidgets('typing on the TV', (t) async {
      final tv = await open(t);
      await t.tap(press('Type on the TV')); await wait(t);
      expect(find.text('Choose a place to type on the TV first'), findsOneWidget);
      tv.state = {...film, 'field': {'id': 's1', 'label': 'Search', 'text': '', 'now': false}};
      await t.pump(const Duration(seconds: 1)); await wait(t, 100);
      await t.tap(press('Type on the TV').first); await wait(t);
      tv.asked.clear();
      await t.enterText(find.byType(EditableText), 'gen'); await t.pump();
      await t.testTextInput.receiveAction(TextInputAction.send); await t.pump();
      expect(tv.done, [{'what': 'text', 'id': 's1', 'text': 'gen'}, {'what': 'text', 'id': 's1', 'text': 'gen', 'done': 1}]);
      await t.pump(const Duration(seconds: 4));
    });
    testWidgets('connecting', (t) async {
      final tv = FakeTv(state: film);
      TvLink.one = tv;
      await show(t, const RemoteScreen());
      await t.enterText(field('Address on the TV'), 'example.com');
      await t.tap(find.text('Connect')); await wait(t);
      expect(find.textContaining('Type the numbers'), findsOneWidget);
      expect(tv.asked, isEmpty);
      await t.enterText(field('Address on the TV'), '192.168.1.20:8090');
      await t.enterText(field('The 4 numbers'), '0000');
      await t.tap(find.text('Connect')); await wait(t);
      expect(find.text('That is not the code on the TV.'), findsOneWidget);
      await t.enterText(field('The 4 numbers'), '1234');
      await t.tap(find.text('Connect')); await wait(t);
      expect(find.text('Metropolis'), findsOneWidget);
    });
    test('addresses of a home network only', () {
      expect(TvLink.parse(' http://192.168.1.20:8090/#1234 '), ('192.168.1.20', 8090));
      expect(TvLink.parse('10.0.0.5'), ('10.0.0.5', 8090));
      for (final a in ['', 'tv.example.com', '8.8.8.8', '192.168.1.999', '172.32.0.1', '192.168.1.2:99999']) { expect(TvLink.parse(a), isNull, reason: a); }
    });
    test('the requests as the TV wants them', () async {
      final got = <String>[];
      final server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
      final port = server.port;
      server.listen((r) async {
        final body = await utf8.decodeStream(r);
        got.add('${r.method} ${r.uri.path} ${r.headers.value('x-pass') ?? ''} $body');
        expect(r.headers.contentLength, utf8.encode(body).length);
        expect(r.headers.value('host'), '127.0.0.1:$port');
        final o = jsonDecode(body) as Map;
        final (code, say) = switch (r.uri.path) { '/unlock' => o['code'] == '4321' ? (200, '{"pass":"abc"}') : (403, 'That is not the code on the TV.'), '/state' => (200, jsonEncode(film)), '/pic' => (200, 'x'), _ => o['key'] == 'menu' ? (403, 'Type the code from the TV again.') : (200, '') };
        r.response..statusCode = code..write(say);
        await r.response.close();
      });
      await HttpOverrides.runWithHttpOverrides(() async {
        final tv = TvLink();
        await expectLater(tv.connect('127.0.0.1:$port', '1111'), throwsA(isA<Said>().having((e) => e.words, 'words', 'That is not the code on the TV.')));
        expect(tv.connected, isFalse);
        await tv.connect('127.0.0.1:$port', '4321');
        expect(tv.now!.title, 'Metropolis');
        await Future<void>.delayed(const Duration(milliseconds: 50));
        expect(utf8.decode(tv.picture!), 'x');
        got.clear();
        tv..key('up')..key('up', again: 1)..key('up', again: 2)..key('ok', long: true);
        await tv.send({'what': 'go', 'to': 'home'});
        expect(got, ['POST /do abc {"what":"key","key":"up"}', 'POST /do abc {"what":"key","key":"up","again":1}', 'POST /do abc {"what":"key","key":"ok","hold":1}', 'POST /do abc {"what":"go","to":"home"}']);
        await tv.send({'what': 'key', 'key': 'menu'}); // the TV forgot this phone
        expect(tv.connected, isFalse);
        expect(tv.said, 'Type the code from the TV again.');
        await server.close(force: true);
        await expectLater(tv.connect('127.0.0.1:$port', '4321'), throwsA(isA<Said>().having((e) => e.away, 'away', isTrue)));
      }, _Real());
    });
  });
}

class _Real extends HttpOverrides {}
