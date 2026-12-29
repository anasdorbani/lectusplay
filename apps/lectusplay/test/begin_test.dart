import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Step;
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/demo_home.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/faces.dart';
import 'package:lectusplay/main.dart';
import 'package:lectusplay/intro.dart';
import 'package:lectusplay/screens/add.dart';
import 'package:lectusplay/screens/admin.dart' show PeopleList;
import 'package:lectusplay/screens/login.dart';
import 'package:lectusplay/screens/people.dart';
import 'package:lectusplay/screens/pin.dart';
import 'package:lectusplay/screens/sign_in.dart';
import 'package:lectusplay/screens/welcome.dart';
import 'package:lectusplay/screens/who.dart';
import 'package:lectusplay/shell.dart';
import 'package:lectusplay/start.dart';

import 'look.dart' show fonts;

/// The start: the welcome, the first person, and "Who's watching?".
const sizes = {
  'phone': Size(390, 844), 'small': Size(360, 640), 'side': Size(844, 390), 'tablet': Size(1180, 820), 'upright': Size(820, 1180),
  'laptop': Size(1280, 800), 'desk': Size(1440, 900), 'big': Size(2560, 1440),
};
/// The names come from the set as it is now.
final four = [Person(id: '0', name: 'Sam', face: faces[1], color: colors[0]), Person(id: '7', name: 'Noor', face: faces[4], color: colors[8]), Person(id: '8', name: 'Alex', face: faces[3], color: colors[3]), Person(id: '9', name: 'Kids', face: faces[7], color: colors[5], kids: true)];
String label(int i) => '${faces[i][0].toUpperCase()}${faces[i].substring(1)}';

/// A library whose people, services and lists the test decides.
class Desk extends Demo {
  Desk({super.empty, List<Person> people = const [Person(id: '0', name: 'Me')], this.mine = '0', this.pin}) : _all = [for (final p in people) Person(id: p.id, name: p.name, face: p.face, color: p.color, kids: p.kids, admin: p.id == '0')], super(at: DateTime(2026, 12, 28, 20, 59));
  final List<Person> _all;
  final _more = <Service>[];
  String mine;
  String? pin;
  @override
  bool unlocked = false;
  @override
  bool unlock(String digits) => unlocked = digits == pin;
  @override
  void setPin(String? digits) => pin = digits;
  @override
  bool pinOf(String who) => who == '0' && pin != null;
  @override
  bool pinIs(String who, String digits) => pinOf(who) && digits == pin;
  final logins = <SignIn>[], became = <String>[];
  var flow = StreamController<List<Step>>();
  @override
  List<Person> get people => _all;
  @override
  Person get me => _all.firstWhere((p) => p.id == mine);
  @override
  void become(String id) { mine = id; became.add(id); notifyListeners(); }
  @override
  Person? savePerson(Person p) {
    final kept = p.id.isEmpty ? Person(id: '${1000 + _all.length}', name: p.name, face: p.face, color: p.color, kids: p.kids) : p, i = _all.indexWhere((x) => x.id == kept.id);
    i < 0 ? _all.add(kept) : _all[i] = kept;
    notifyListeners();
    return kept;
  }
  @override
  bool get hasPin => pin != null;
  @override
  List<Service> get services => [...super.services, ..._more];
  void arrived() { _more.add(Service(id: 9, name: 'My TV', channels: 620, movies: 11000, shows: 860, updated: now)); notifyListeners(); }
  void joined() { _all..clear()..addAll([for (final p in four) Person(id: p.id, name: p.name, face: p.face, color: p.color, kids: p.kids, admin: p.id == '0')]); notifyListeners(); }
  @override
  Stream<List<Step>> signIn(SignIn login, {int? service}) { logins.add(login); flow = StreamController(); return flow.stream; }
}

const inside = [Step('Signed in', done: true), Step('Channels', done: true, note: '620'), Step('Movies', note: '11,000 so far')];
bool touch(Size s) => s.shortestSide < 600 || s == sizes['tablet'] || s == sizes['upright'];

Future<GlobalKey> open(WidgetTester t, Library lib, {Size size = const Size(1440, 900), double text = 1, bool calm = false, bool intro = false, Widget? home}) async {
  if (!intro) lib.choose('intro', 'off');
  debugDefaultTargetPlatformOverride = touch(size) ? TargetPlatform.iOS : TargetPlatform.linux;
  FocusManager.instance.highlightStrategy = touch(size) ? FocusHighlightStrategy.alwaysTouch : FocusHighlightStrategy.alwaysTraditional;
  t.view.physicalSize = size; t.view.devicePixelRatio = 1;
  if (size == sizes['phone']) t.view.padding = t.view.viewPadding = const FakeViewPadding(top: 47, bottom: 26);
  if (size == sizes['side']) t.view.padding = t.view.viewPadding = const FakeViewPadding(left: 47, right: 47, bottom: 20);
  t.platformDispatcher.textScaleFactorTestValue = text;
  if (calm) t.platformDispatcher.accessibilityFeaturesTestValue = const FakeAccessibilityFeatures(disableAnimations: true);
  addTearDown(t.view.reset); addTearDown(t.platformDispatcher.clearAllTestValues);
  addTearDown(() { Arriving.one.forget(); Start.clock = DateTime.now; FocusManager.instance.highlightStrategy = FocusHighlightStrategy.automatic; });
  await t.runAsync(fonts);
  final key = GlobalKey();
  await t.pumpWidget(RepaintBoundary(key: key, child: LectusPlay(library: lib, start: true, home: home)));
  await settle(t);
  return key;
}

Future<void> settle(WidgetTester t) async { for (var i = 0; i < 5; i++) { await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 40))); await t.pump(const Duration(milliseconds: 220)); } }

Future<void> picture(WidgetTester t, GlobalKey key, String name) => t.runAsync(() async {
  final image = await (key.currentContext!.findRenderObject()! as RenderRepaintBoundary).toImage();
  final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
  await (await File('build/look/$name.png').create(recursive: true)).writeAsBytes(bytes!.buffer.asUint8List());
});

/// Like testWidgets, and puts the system back at the end.
void check(String name, Future<void> Function(WidgetTester) body) => testWidgets(name, (t) async { try { await body(t); } finally { debugDefaultTargetPlatformOverride = null; } });

/// Signs in on the page that is open.
Future<void> login(WidgetTester t) async {
  if (find.byType(SignInScreen).evaluate().isEmpty) { await t.tap(find.bySemanticsLabel(RegExp('^TV service'))); await settle(t); }
  if (find.byType(AddScreen).evaluate().isNotEmpty) { await t.tap(find.text('TV service')); await settle(t); } // sources agent: first what to add
  Finder field(String n) => find.descendant(of: find.byWidgetPredicate((w) => w is Entry && w.name == n), matching: find.byType(EditableText));
  await t.enterText(field('Server address'), 'tv.example.com:8080');
  await t.enterText(field('Username'), 'living-room');
  await t.enterText(field('Password'), 'password');
  await t.testTextInput.receiveAction(TextInputAction.go);
  await t.pump();
}

void leave(WidgetTester t) { for (final s in const [AppLifecycleState.inactive, AppLifecycleState.hidden, AppLifecycleState.paused]) { t.binding.handleAppLifecycleStateChanged(s); } }
void comeBack(WidgetTester t) { for (final s in const [AppLifecycleState.hidden, AppLifecycleState.inactive, AppLifecycleState.resumed]) { t.binding.handleAppLifecycleStateChanged(s); } }

void main() {
  setUpAll(() => Faces.one.read(File('assets/start/faces.json').readAsStringSync()));
  group('pictures', () {
    for (final MapEntry(key: n, value: s) in sizes.entries) {
      check('welcome, $n', (t) async { await picture(t, await open(t, Desk(empty: true), size: s), 'start-welcome-$n'); });
      check('account, $n', (t) async {
        final key = await open(t, Desk(empty: true), size: s);
        await t.tap(find.bySemanticsLabel('Get started')); await settle(t);
        await picture(t, key, 'start-account-$n');
      });
      check('who, $n', (t) async { await picture(t, await open(t, Desk(people: four), size: s), 'start-who-$n'); });
      check('person, $n', (t) async {
        final lib = Desk(empty: true)..choose('start', 'person')..choose('startLogin', '{"playlist":"http://tv.example.com/list.m3u"}');
        final key = await open(t, lib, size: s);
        lib.flow.add(inside);
        await t.enterText(find.byType(EditableText).first, 'Noor');
        final c = t.widget<Tint>(find.byWidgetPredicate((w) => w is Tint && w.color == colors[8])); expect(c.on, isFalse);
        t.widget<RoundChoice>(find.ancestor(of: find.byWidget(c), matching: find.byType(RoundChoice))).onTap!();
        t.widget<RoundChoice>(find.byWidgetPredicate((w) => w is RoundChoice && w.label == label(4))).onTap!();
        await settle(t);
        await picture(t, key, 'start-person-$n');
      });
    }
    for (final n in ['phone', 'tablet', 'desk']) {
      check('the picture flies to its place, $n', (t) async {
        final key = await open(t, Desk(people: four), size: sizes[n]!);
        final from = t.getRect(find.byWidgetPredicate((w) => w is Face && w.face == faces[4] && w.size > 60));
        await t.tap(find.bySemanticsLabel('Noor')); await t.pump(); await t.pump(); await t.pump(const Duration(milliseconds: 1)); await t.pump(const Duration(milliseconds: 70));
        final small = find.descendant(of: find.byType(Who), matching: find.byType(Face)), it = find.descendant(of: find.byKey(const ValueKey('flight')), matching: find.byType(Face));
        final now = t.getRect(it), to = t.getRect(small.first);
        expect(now.width, inExclusiveRange(to.width, from.width));
        await picture(t, key, 'start-fly-$n');
        await settle(t);
        expect(find.byKey(const ValueKey('flight')), findsNothing);
        expect(t.widget<Face>(small.first).face, faces[4]);
        await picture(t, key, 'start-home-$n');
        await t.tap(find.byType(Who).first); await settle(t);
        expect(find.byType(WhoPage), findsOneWidget);
        await t.tap(find.bySemanticsLabel('Close')); await settle(t);
        expect(find.byType(WhoPage), findsNothing);
      });
    }
    for (final n in ['small', 'phone', 'side', 'tablet', 'desk']) {
      check('PIN, $n', (t) async {
        final key = await open(t, Desk(people: four, mine: '9', pin: '4711'), size: sizes[n]!);
        await picture(t, key, 'start-locked-$n');
        await t.tap(find.bySemanticsLabel('Sam, asks for the PIN')); await settle(t);
        for (final k in [LogicalKeyboardKey.digit4, LogicalKeyboardKey.numpad7]) { await t.sendKeyEvent(k); }
        await settle(t);
        await picture(t, key, 'start-pin-$n');
      });
    }
    for (final n in ['small', 'phone', 'side', 'tablet', 'laptop']) {
      check('large text, $n', (t) async {
        final s = sizes[n]!;
        await picture(t, await open(t, Desk(empty: true), size: s, text: 2), 'start-welcome-$n-large');
        await t.pumpWidget(const SizedBox());
        await picture(t, await open(t, Desk(people: four), size: s, text: 2, home: WhoPage(people: four, me: four.first, onPick: (_, _) {}, onAdd: () {}, onEdit: () {}, onClose: () {})), 'start-who-$n-large');
        await t.pumpWidget(const SizedBox());
        final lib = Desk(empty: true)..choose('start', 'person')..choose('startLogin', '{"playlist":"http://tv.example.com/list.m3u"}');
        final key = await open(t, lib, size: s, text: 2);
        lib.flow.add([const Step('Channels', failed: true, note: 'The service does not answer. Try again in a few minutes.')]); unawaited(lib.flow.close());
        await settle(t);
        await picture(t, key, 'start-person-$n-large');
      });
    }
  });

  test('the pictures are those of design/brand/faces.json, whatever is in it', () async {
    TestWidgetsFlutterBinding.ensureInitialized();
    await Faces.one.load();
    final f = [File('../../design/brand/faces.json'), File('../../../design/brand/faces.json')].firstWhere((f) => f.existsSync()), text = f.readAsStringSync();
    expect(File('assets/start/faces.json').readAsStringSync(), text, reason: 'copy it again');
    final all = jsonDecode(text) as Map<String, dynamic>, people = (all['faces'] as List).cast<Map<String, dynamic>>();
    expect(faces, [for (final x in people) x['name']]);
    expect(colors, [for (final x in all['colors'] as List) (x as Map)['name']]);
    for (final x in people) { for (final l in (x['layers'] as List).cast<List<dynamic>>()) { final b = pathOf(l[1] as String).getBounds(); expect(b.isEmpty || !b.isFinite, isFalse, reason: '${x['name']}'); } }
    for (final (id, name) in [('0', 'nobody'), ('13', ''), ('2147483647', '?')]) {
      final p = Person(id: id, name: 'Sam', face: name, color: name);
      expect((faceOf(p), colorOf(p)), (faces[int.parse(id) % faces.length], colors[int.parse(id) % colors.length]));
    }
    final p = Person(id: '5', name: 'Sam', face: faces[2], color: colors[1]);
    expect((faceOf(p), colorOf(p)), (faces[2], colors[1]));
  });

  group('the first time', () {
    check('an account, a service, and Home', (t) async {
      final h = DemoHome.one, had = h.names, lib = Desk(empty: true);
      h.joined = false; h.names = const []; h.said.clear(); addTearDown(() { h.joined = true; h.names = had; });
      await open(t, lib);
      expect(find.byType(WelcomePage), findsOneWidget);
      await t.tap(find.bySemanticsLabel('Get started')); await settle(t);
      expect(find.text('Create your account'), findsOneWidget);
      await t.tap(find.bySemanticsLabel('Back')); await settle(t);
      await t.tap(find.bySemanticsLabel('Get started')); await settle(t);
      await t.tap(find.text('Continue')); await settle(t);
      expect(find.text('Type your name'), findsOneWidget);
      await t.enterText(find.byType(EditableText).first, 'Noor'); await t.enterText(find.byType(EditableText).last, 'short');
      await t.tap(find.text('Continue')); await settle(t);
      expect([find.text('At least 6 characters').evaluate().length, h.said], [1, isEmpty]);
      // The app was closed: the name is still there, the password is not.
      leave(t); comeBack(t); await settle(t);
      await t.pumpWidget(const SizedBox()); await open(t, lib);
      expect([find.text('Noor').evaluate().length, t.widget<EditableText>(find.byType(EditableText).last).controller.text], [1, '']);
      await t.enterText(find.byType(EditableText).last, 'correct horse');
      await t.tap(find.text('Continue')); await settle(t);
      expect([h.said, find.byType(AddScreen).evaluate().length, lib.me.name], [['setLogin 0 Noor correct horse'], 1, 'Noor']);
      await login(t);
      lib.flow.add(inside); await settle(t);
      expect(find.byType(PersonPage), findsNothing); // nobody is asked twice
      lib.arrived(); await settle(t); await settle(t);
      for (final p in [WelcomePage, PersonPage, WhoPage, SignInScreen]) { expect(find.byType(p), findsNothing); }
      expect([find.byType(Shell).evaluate().length, lib.choice('start', '')], [1, '']);
    });

    check('an account without a password; and that of a new home, which needs one', (t) async {
      final h = DemoHome.one, had = h.names;
      h.joined = false; h.names = const []; h.said.clear(); addTearDown(() { h.joined = true; h.names = had; h.fresh = null; });
      await open(t, Desk(empty: true));
      await t.tap(find.bySemanticsLabel('Get started')); await settle(t);
      expect(find.text('Password, optional'), findsOneWidget);
      await t.enterText(find.byType(EditableText).first, 'Noor');
      await t.tap(find.text('Continue')); await settle(t);
      expect([find.byType(AddScreen).evaluate().length, h.said], [1, isEmpty]);
      await t.pumpWidget(const SizedBox());
      h.fresh = '192.168.1.20:18333';
      await open(t, Desk(empty: true));
      await t.tap(find.bySemanticsLabel('Get started')); await settle(t);
      expect(find.text('Password, optional'), findsNothing);
      await t.enterText(find.byType(EditableText).first, 'Noor');
      await t.tap(find.text('Continue')); await settle(t);
      expect([find.text('Choose a password').evaluate().length, h.said], [1, isEmpty]);
      await t.enterText(find.byType(EditableText).last, 'correct horse');
      await t.tap(find.text('Continue')); await settle(t);
      expect([find.byType(AddScreen).evaluate().length, h.said], [1, ['setUp 192.168.1.20:18333 Noor correct horse']]);
    });

    check('login, name, and Home as soon as there are titles', (t) async {
      final lib = Desk(empty: true)..choose('start', 'add'); // as before the account came first
      await open(t, lib);
      expect(find.byType(Shell), findsNothing);
      await login(t);
      lib.flow.add(const [Step('Signing in')]); await settle(t);
      expect(find.byType(SignInScreen), findsOneWidget); // not before the login works
      lib.flow.add(inside); await settle(t);
      expect(find.byType(SignInScreen), findsNothing);
      expect(find.byType(PersonPage), findsOneWidget);
      expect(find.text('11,620 titles'), findsOneWidget);
      expect(lib.flow.hasListener, isTrue);
      await t.tap(find.text('Start watching')); await settle(t);
      expect(find.text('Type your name'), findsOneWidget);
      await t.enterText(find.byType(EditableText).first, 'Noor');
      await t.tap(find.bySemanticsLabel(label(4)));
      await t.tap(find.bySemanticsLabel(colors[2])); await settle(t);
      expect({for (final f in t.widgetList<Face>(find.byType(Face))) f.color}, {colors[2]}); // all at once
      await t.tap(find.bySemanticsLabel('For a child'));
      await t.tap(find.text('Start watching')); await settle(t);
      expect(find.byType(PersonPage), findsOneWidget); // nothing to watch yet
      expect((lib.me.id, lib.me.name, lib.me.face, lib.me.color, lib.me.kids), ('0', 'Noor', faces[4], colors[2], true));
      lib.arrived(); await settle(t);
      expect(find.byType(PersonPage), findsNothing);
      expect(find.byType(Shell), findsOneWidget);
      expect(lib.flow.hasListener, isTrue); // the guide is still coming
      expect((lib.choice('start', ''), lib.choice('startLogin', '')), ('', ''));
    });

    check('the arrows go from the name along the colours and through the characters', (t) async {
      final lib = Desk(empty: true)..choose('start', 'person')..choose('startLogin', '{"playlist":"http://tv.example.com/list.m3u"}');
      await open(t, lib);
      Future<void> press(LogicalKeyboardKey k) async { await t.sendKeyEvent(k); await t.pump(); }
      (String, String) now() { final f = t.widgetList<Face>(find.byType(Face)).firstWhere((f) => f.on); return (f.face, f.color); }
      expect(now(), (faces[0], colors[0])); // the first person gets the first of both
      await t.enterText(find.byType(EditableText).first, 'Noor');
      await press(LogicalKeyboardKey.arrowDown); await press(LogicalKeyboardKey.arrowDown); await press(LogicalKeyboardKey.arrowRight); await press(LogicalKeyboardKey.arrowRight);
      expect(now(), (faces[0], colors[2]));
      await press(LogicalKeyboardKey.arrowDown); await press(LogicalKeyboardKey.arrowDown); await press(LogicalKeyboardKey.arrowRight);
      expect(now(), (faces[7], colors[2]));
      await press(LogicalKeyboardKey.arrowUp); await press(LogicalKeyboardKey.arrowUp); await press(LogicalKeyboardKey.arrowLeft);
      expect(now(), (faces[1], colors[1]));
    });

    check('what breaks is said in one sentence and tried again', (t) async {
      final lib = Desk(empty: true);
      lib.choose('start', 'add'); // as before the account came first
      await open(t, lib, size: sizes['phone']!);
      await login(t);
      lib.flow.add(inside); await settle(t);
      lib.flow.addError('gone'); await settle(t);
      expect(find.text(broken.note), findsOneWidget);
      await t.tap(find.bySemanticsLabel('Try again')); await settle(t);
      expect(find.text(broken.note), findsNothing);
      expect(lib.logins, hasLength(2));
      lib.flow.add(const [Step('Channels', failed: true, note: 'Too many screens.')]); unawaited(lib.flow.close()); await settle(t);
      expect(find.text('Too many screens.'), findsOneWidget);
      await t.tap(find.bySemanticsLabel('Change login')); await settle(t);
      expect(find.byType(AddScreen), findsOneWidget);
      await login(t);
      lib.flow.add(inside); await settle(t);
      expect(find.byType(PersonPage), findsOneWidget);
    });

    check('goes on where it was left', (t) async {
      final lib = Desk(empty: true);
      lib.choose('start', 'add');
      await open(t, lib);
      expect(find.byType(AddScreen), findsOneWidget);
      await login(t);
      lib.flow.add(inside); await settle(t);
      await t.enterText(find.byType(EditableText).first, 'Noor');
      leave(t); comeBack(t); await settle(t);
      await t.pumpWidget(const SizedBox()); Arriving.one.forget(stop: true);
      await open(t, lib); // the lists begin again by themselves, the name is still there
      expect(find.byType(PersonPage), findsOneWidget);
      expect(find.text('Noor'), findsOneWidget);
      expect(lib.logins.last.user, 'living-room');
      lib.arrived(); await settle(t);
      await t.pumpWidget(const SizedBox());
      await open(t, lib); // with the lists there and no name confirmed
      expect(find.byType(PersonPage), findsOneWidget);
      await t.tap(find.text('Start watching')); await settle(t);
      expect(find.byType(PersonPage), findsNothing);
      expect(lib.people, hasLength(1));
    });

    check('from another device: its people, then its services', (t) async {
      final lib = Desk(empty: true);
      await open(t, lib);
      lib.joined(); await settle(t);
      expect(find.byType(WelcomePage), findsOneWidget);
      lib.arrived(); await settle(t);
      expect(find.byType(WhoPage), findsOneWidget);
      expect(find.byType(PersonPage), findsNothing);
      await t.tap(find.bySemanticsLabel('Noor')); await settle(t);
      expect(find.byType(WhoPage), findsNothing);
      expect(lib.me.name, 'Noor');
    });

    check('joining stays open until everything came', (t) async {
      final lib = Desk(empty: true);
      await open(t, lib);
      DemoHome.one.joined = false; addTearDown(() => DemoHome.one.joined = true);
      t.widget<WelcomePage>(find.byType(WelcomePage)).onJoin(); await settle(t);
      lib.joined(); lib.arrived(); await settle(t);
      final page = find.byType(LoginPage);
      expect(page, findsOneWidget);
      Navigator.of(t.element(page)).pop(); await settle(t); // as after a code
      expect(page, findsNothing);
      expect(find.byType(WhoPage), findsOneWidget);
    });

    check('signing in opens the app as that person, without their PIN', (t) async {
      final lib = Desk(empty: true, pin: '4711');
      await open(t, lib);
      DemoHome.one.joined = false; addTearDown(() => DemoHome.one.joined = true);
      await t.tap(find.bySemanticsLabel('Sign in to my home')); await settle(t);
      lib.joined(); lib.arrived(); await settle(t);
      Start.enter(lib, '7'); Navigator.of(t.element(find.byType(LoginPage))).popUntil((r) => r.isFirst); await settle(t); await settle(t);
      for (final p in [LoginPage, WelcomePage, WhoPage, PersonPage, PinPage]) { expect(find.byType(p), findsNothing); }
      expect(lib.me.id, '7');
      expect(Start.inside, isTrue);
    });

    check('a home without anything in it: what to watch comes next', (t) async {
      final lib = Desk(empty: true);
      await open(t, lib);
      DemoHome.one.joined = false; addTearDown(() => DemoHome.one.joined = true);
      await t.tap(find.bySemanticsLabel('Sign in to my home')); await settle(t);
      final page = t.element(find.byType(LoginPage));
      DemoHome.one.joined = true; Navigator.of(page).pop(); await settle(t);
      expect(find.byType(AddScreen), findsOneWidget);
    });

    check('a home without anything in it: who is not the admin hears that it comes, and it opens by itself', (t) async {
      final lib = Desk(empty: true, pin: '4711');
      await open(t, lib);
      DemoHome.one.joined = false; addTearDown(() => DemoHome.one.joined = true);
      await t.tap(find.bySemanticsLabel('Sign in to my home')); await settle(t);
      lib.joined(); DemoHome.one.joined = true;
      Start.enter(lib, '7'); Navigator.of(t.element(find.byType(LoginPage))).popUntil((r) => r.isFirst); await settle(t);
      expect(find.byType(AddScreen), findsNothing);
      expect([find.text('Nothing to watch yet'), find.text('Sam adds a TV service, then it opens here by itself.')], everyElement(findsOneWidget));
      expect(find.bySemanticsLabel('Get started'), findsNothing);
      lib.arrived(); await settle(t); await settle(t);
      for (final p in [WelcomePage, WhoPage, PersonPage, PinPage]) { expect(find.byType(p), findsNothing); }
      expect(lib.me.name, 'Noor');
    });

    check('the admin of a home without anything in it, with a PIN: adding, and then nothing asks for it', (t) async {
      final lib = Desk(empty: true, pin: '4711');
      await open(t, lib);
      DemoHome.one.joined = false; addTearDown(() => DemoHome.one.joined = true);
      await t.tap(find.bySemanticsLabel('Sign in to my home')); await settle(t);
      lib.joined(); DemoHome.one.joined = true;
      Start.enter(lib, '0'); Navigator.of(t.element(find.byType(LoginPage))).popUntil((r) => r.isFirst); await settle(t);
      expect(find.byType(AddScreen), findsOneWidget);
      lib.arrived(); await settle(t); await settle(t);
      for (final p in [AddScreen, WelcomePage, WhoPage, PersonPage, PinPage]) { expect(find.byType(p), findsNothing); }
    });

    check('who had the app before keeps everything and begins with Home', (t) async {
      final lib = Desk();
      await open(t, lib);
      expect(find.byType(Shell), findsOneWidget);
      for (final p in [WelcomePage, PersonPage, WhoPage]) { expect(find.byType(p), findsNothing); }
      expect(lib.resume, isNotEmpty);
    });
  });

  group('who is watching', () {
    check('Enter goes on with the last person', (t) async {
      final lib = Desk(people: four, mine: '7');
      await open(t, lib);
      expect(find.byType(WhoPage), findsOneWidget);
      expect(t.widgetList<Face>(find.byType(Face)).where((f) => f.on).single.face, faces[4]);
      await t.sendKeyEvent(LogicalKeyboardKey.enter); await settle(t);
      expect(find.byType(WhoPage), findsNothing);
      expect(lib.became, isEmpty);
    });

    check('arrows and the pointer move the highlight', (t) async {
      final lib = Desk(people: four);
      await open(t, lib);
      String high() => t.widgetList<Face>(find.descendant(of: find.byType(WhoPage), matching: find.byType(Face))).where((f) => f.on).single.face;
      expect(high(), faces[1]);
      await t.sendKeyEvent(LogicalKeyboardKey.arrowRight); await settle(t);
      expect(high(), faces[4]);
      final m = await t.createGesture(kind: PointerDeviceKind.mouse);
      await m.addPointer(location: Offset.zero); addTearDown(m.removePointer);
      await m.moveTo(t.getCenter(find.bySemanticsLabel('Alex'))); await settle(t);
      expect(high(), faces[3]);
      await t.sendKeyEvent(LogicalKeyboardKey.enter); await settle(t);
      expect(lib.became, ['8']);
    });

    check('a child needs the PIN to become somebody else', (t) async {
      final lib = Desk(people: four, mine: '9', pin: '4711');
      await open(t, lib);
      Future<void> digits(String d) async { for (final c in d.split('')) { await t.sendKeyEvent(LogicalKeyboardKey(c.codeUnitAt(0))); } await settle(t); }
      await t.tap(find.bySemanticsLabel('Sam, asks for the PIN')); await settle(t);
      await digits('1234');
      expect(find.text('That is not it. Try again.'), findsOneWidget);
      await t.sendKeyEvent(LogicalKeyboardKey.escape); await settle(t);
      expect(find.byType(PinPage), findsNothing);
      expect(lib.became, isEmpty);
      await t.tap(find.bySemanticsLabel('Sam, asks for the PIN')); await settle(t);
      await digits('4711');
      expect(find.byType(WhoPage), findsNothing);
      expect(lib.became, ['0']);
    });

    check('a new PIN is typed twice, on the number pad', (t) async {
      final lib = Desk(people: four);
      await open(t, lib, size: sizes['phone']!);
      final done = makePin(t.element(find.byType(WhoPage))); await settle(t);
      Future<void> digits(String d) async { for (final c in d.split('')) { await t.tap(find.bySemanticsLabel(c)); await t.pump(); } await settle(t); }
      await digits('4711'); expect(find.text('Type it again'), findsOneWidget);
      await digits('4712'); expect(find.text('Those two were not the same.'), findsOneWidget);
      await digits('4711'); await digits('4711');
      expect(await done, isTrue);
      expect(lib.pin, '4711');
    });

    check('for fingers the person of last time stands out', (t) async {
      await open(t, Desk(people: four), size: sizes['phone']!);
      expect(t.widgetList<Face>(find.byType(Face)).where((f) => f.on).single.face, faces[1]);
    });

    check('without motion the picture does not fly', (t) async {
      final lib = Desk(people: four);
      await open(t, lib, calm: true);
      await t.tap(find.bySemanticsLabel('Noor')); await t.pump(); await t.pump(); await t.pump(const Duration(milliseconds: 10));
      expect(find.byKey(const ValueKey('flight')), findsNothing);
      await t.pump(const Duration(milliseconds: 130)); await t.pump();
      expect(find.byType(WhoPage), findsNothing);
    });

    check('asks again after half an hour away, not sooner, and not over a film', (t) async {
      final lib = Desk(people: four);
      var now = DateTime(2026, 12, 28, 20);
      await open(t, lib);
      Start.clock = () => now;
      await t.sendKeyEvent(LogicalKeyboardKey.enter); await settle(t);
      leave(t); now = now.add(const Duration(minutes: 29)); comeBack(t); await settle(t);
      expect(find.byType(WhoPage), findsNothing);
      deck.engine = Still(); leave(t); now = now.add(const Duration(minutes: 40)); comeBack(t); await settle(t);
      expect(find.byType(WhoPage), findsNothing);
      deck.engine = null; leave(t); now = now.add(const Duration(minutes: 30)); comeBack(t); await settle(t);
      expect(find.byType(WhoPage), findsOneWidget);
    });

    check('one person is not asked, but can open it and close it', (t) async {
      await open(t, Desk(people: const [Person(id: '0', name: 'Sam')]));
      expect(find.byType(WhoPage), findsNothing);
      Start.ask(); await settle(t);
      expect(find.byType(WhoPage), findsOneWidget);
      await t.sendKeyEvent(LogicalKeyboardKey.escape); await settle(t);
      expect(find.byType(WhoPage), findsNothing);
      expect(find.byType(Shell), findsOneWidget);
    });

    check('it can be turned off', (t) async {
      final lib = Desk(people: four)..choose('askwho', 'false');
      await open(t, lib);
      expect(find.byType(WhoPage), findsNothing);
      Start.ask(); await settle(t);
      expect(find.byType(WhoPage), findsOneWidget);
    });

    check('somebody new, and the people behind the pencil', (t) async {
      final lib = Desk(people: four.take(2).toList());
      await open(t, lib);
      await t.tap(find.bySemanticsLabel('Add somebody')); await settle(t);
      expect(find.byType(PersonEdit), findsOneWidget);
      await t.enterText(find.byType(EditableText).first, 'Robin'); await t.testTextInput.receiveAction(TextInputAction.done); await settle(t);
      expect(find.byType(PersonEdit), findsNothing);
      expect(find.text('Robin'), findsOneWidget);
      await t.tap(find.bySemanticsLabel('Change people')); await settle(t);
      expect(find.byType(PeopleList), findsOneWidget);
    });

    check('a child needs the PIN to add somebody', (t) async {
      await open(t, Desk(people: four, mine: '9', pin: '4711'));
      await t.tap(find.bySemanticsLabel('Add somebody')); await settle(t);
      expect(find.byType(PersonEdit), findsNothing);
      expect(find.byType(PinPage), findsOneWidget);
    });

    check('the opening is before it, and a key ends that', (t) async {
      final lib = Desk(people: four);
      await open(t, lib, intro: true);
      expect(find.byType(Intro), findsOneWidget);
      await t.sendKeyEvent(LogicalKeyboardKey.enter); await settle(t); await settle(t);
      expect(find.byType(Intro), findsNothing);
      expect(find.byType(WhoPage), findsOneWidget); // the key chose nobody
      await t.sendKeyEvent(LogicalKeyboardKey.enter); await settle(t);
      expect(find.byType(WhoPage), findsNothing);
    });

    check('in another colour the app is built anew and asks nothing', (t) async {
      await open(t, Desk(people: four), home: const Start(again: true));
      expect(find.byType(WhoPage), findsNothing);
      leave(t); Start.clock = () => DateTime.now().add(const Duration(minutes: 31)); comeBack(t); await settle(t);
      expect(find.byType(WhoPage), findsOneWidget);
    });

    for (final (name, size) in [('phone', const Size(390, 844)), ('side', const Size(800, 360)), ('tablet', const Size(1180, 820)), ('desk', const Size(1280, 800))]) {
      check('one person finds the small picture, $name', (t) async {
        await open(t, Desk(people: const [Person(id: '0', name: 'Sam')]), size: size);
        await t.tap(find.byType(Who).hitTestable()); await settle(t);
        expect(find.byType(WhoPage), findsOneWidget);
        expect(t.takeException(), isNull);
      });
    }
  });
}

class Still extends Fake implements Engine {}
