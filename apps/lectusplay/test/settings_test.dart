import 'dart:io';
import 'dart:convert';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Step;
import 'package:lectusplay/screens/papers.dart';
import 'package:lectusplay/auto_backup.dart';
import 'package:lectusplay/data.dart' hide Source;
import 'package:lectusplay/pick.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/demo_home.dart';
import 'package:lectusplay/faces.dart';
import 'package:lectusplay/look.dart';
import 'package:lectusplay/main.dart';
import 'package:lectusplay/screens/marks.dart';
import 'package:lectusplay/screens/admin.dart' show ServicesSeen;
import 'package:lectusplay/own_lists.dart' show OwnList;
import 'package:lectusplay/screens/own_lists.dart';
import 'package:lectusplay/screens/people.dart';
import 'package:lectusplay/screens/pin.dart';
import 'package:lectusplay/screens/services.dart';
import 'package:lectusplay/screens/settings.dart';
import 'package:lectusplay/screens/settings_pages.dart';
import 'package:lectusplay/screens/sign_in.dart';
import 'package:lectusplay/shell.dart';

import 'look.dart';

final at = DateTime(2026, 12, 28, 20, 59);
const pages = ['services', 'devices', 'people', 'away', 'home', 'player', 'subtitles', 'channels', 'look', 'accounts', 'about'];

Demo listed() {
  final d = three();
  for (final k in const ['trakt.token', 'simkl.token', 'mdblist.key']) { d.choose(k, 'T'); }
  d.putOnHome(const [OwnList('trakt', 'watchlist', 'Watchlist'), OwnList('mdblist', '31', 'Old and good')]);
  return d;
}
Demo three() {
  final d = Demo(at: at);
  d.savePerson(d.me.but(name: 'Ada'));
  d.savePerson(const Person(name: 'Lin'));
  d.savePerson(const Person(name: 'Mia', kids: true));
  return d;
}

Finder press(String label) => find.bySemanticsLabel(label);
Finder field(String name) => find.descendant(of: find.byWidgetPredicate((w) => w is Entry && w.name == name), matching: find.byType(EditableText));
Future<void> wait(WidgetTester t, [int ms = 500]) async { await t.pump(); await t.pump(Duration(milliseconds: ms)); await t.pump(Duration(milliseconds: ms)); }
Future<void> tap(WidgetTester t, String label) async {
  // A long page makes its rows only when they come into sight.
  if (press(label).evaluate().isEmpty) await t.scrollUntilVisible(press(label), 100, scrollable: find.byType(Scrollable).last);
  final f = press(label).last;
  await t.ensureVisible(f); await t.pump(); await t.tap(f); await wait(t);
}

/// The page of the first service, from the list of them.
Future<void> open(WidgetTester t) async { await t.tap(find.text(three().services.first.name).hitTestable().last); await wait(t); }

Future<void> show(WidgetTester t, Widget home, {Demo? lib, Size size = phone, double text = 1}) async {
  t.view.physicalSize = size; t.view.devicePixelRatio = 1;
  t.platformDispatcher.textScaleFactorTestValue = text;
  addTearDown(t.view.reset); addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
  await t.runAsync(fonts);
  await t.pumpWidget(LectusPlay(library: lib ?? three(), home: home));
  await wait(t);
}

void main() {
  tearDown(() => Theme8.one.begin('Purple'));

  group('pictures', () {
    for (final p in pages) {
      for (final (n, s) in const [('phone', phone), ('computer', computer)]) { testWidgets('$p on $n', (t) => look(t, 'set-$p-$n', s, library: three(), home: SettingsScreen(page: p))); }
    }
    for (final (n, s) in sizes) {
      testWidgets('own lists on $n', (t) => look(t, 'set-lists-$n', s, library: listed(), home: const OwnListsScreen()));
      testWidgets('no own lists on $n', (t) => look(t, 'set-lists-none-$n', s, library: three(), home: const OwnListsScreen()));
      testWidgets('ten numbers on $n', (t) => look(t, 'set-rate-$n', s, library: listed(), home: Scaffold(body: Builder(builder: (c) => Center(child: TextButton(onPressed: () => rateIt(c, Demo.films.first), child: const Text('rate'))))), then: () => tap(t, 'rate')));
      testWidgets('settings on $n', (t) => look(t, 'set-$n', s, library: three(), home: const SettingsScreen()));
      testWidgets('person on $n', (t) => look(t, 'set-person-$n', s, library: three(), home: const PersonEdit(null)));
      testWidgets('categories on $n', (t) => look(t, 'set-sorts-$n', s, library: three(), home: SortsScreen(three().services.first), then: () => tap(t, 'Single categories')));
      testWidgets('reviews on $n', (t) async { final d = three(), m = Demo.films.firstWhere((f) => f.id == 'film-1'), told = await d.reviews(m); await look(t, 'reviews-$n', s, library: d, home: ReviewsScreen(m, told)); });
      testWidgets('marks on $n', (t) { final d = three(); return look(t, 'marks-$n', s, library: d, home: Scaffold(body: Center(child: Padding(padding: const EdgeInsets.all(20), child: Marks(Demo.films.firstWhere((f) => f.id == 'film-1')))))); });
    }
    for (final (n, s) in const [('phone', phone), ('computer', computer)]) {
      testWidgets('a child on $n', (t) { final d = three(); d.become(d.people.last.id); return look(t, 'set-kid-$n', s, library: d, home: const SettingsScreen()); });
    }
    // Larger words, here and everywhere: nothing may run over its place.
    for (final (n, s, h) in [('look', phone, const SettingsScreen(page: 'look')), ('home', phone, const Shell(start: 0)), ('live', phone, const Shell(start: 1)), ('live-computer', computer, const Shell(start: 1)), ('home-computer', computer, const Shell(start: 0))]) {
      testWidgets('larger text, $n', (t) => look(t, 'larger-$n', s, library: three()..choose('textsize', '1.3'), home: h));
    }
    for (final c in const ['Teal', 'White']) {
      testWidgets('in $c', (t) async { Theme8.one.begin(c); await look(t, 'set-color-$c', computer, library: three(), home: const SettingsScreen(page: 'look')); });
    }
    testWidgets('a key', (t) => look(t, 'set-key', phone, library: three(), home: const SettingsScreen(page: 'accounts'), then: () => tap(t, 'OpenSubtitles, Find subtitles')));
    testWidgets('addresses', (t) => look(t, 'set-addresses', computer, library: three(), home: const SettingsScreen(page: 'services'), then: () async { await open(t); await tap(t, 'Addresses'); }));
  });

  testWidgets('every page fits a small phone with large text', (t) async {
    for (final p in pages) {
      await show(t, SettingsScreen(page: p), size: const Size(360, 640), text: 1.3);
      expect(t.takeException(), isNull, reason: p);
      await t.pumpWidget(const SizedBox());
    }
    final d = three();
    for (final w in [const PersonEdit(null), SortsScreen(d.services.first), ReviewsScreen(Demo.films[2], await d.reviews(Demo.films[2]))]) {
      await show(t, w, lib: d, size: const Size(360, 640), text: 1.3);
      expect(t.takeException(), isNull);
      await t.pumpWidget(const SizedBox());
    }
  });

  testWidgets('the list stands beside the page on a computer, and opens one on a phone', (t) async {
    await show(t, const SettingsScreen(), size: computer);
    await tap(t, 'Subtitles');
    expect(find.byType(SubtitlesPane), findsOneWidget);
    expect(find.text('Settings'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
    await show(t, const SettingsScreen());
    await tap(t, 'Subtitles, Medium');
    expect(find.byType(SubtitlesPane), findsOneWidget);
    await tap(t, 'Back');
    expect(find.byType(SubtitlesPane), findsNothing);
  });

  testWidgets('choices are kept as the player reads them', (t) async {
    final d = three();
    await show(t, const SettingsScreen(page: 'player'), lib: d);
    await tap(t, 'A jump goes, 10 seconds'); await t.tap(find.text('30 seconds')); await wait(t);
    await tap(t, 'Play the next episode by itself, on');
    await tap(t, 'Hide repeats, on');
    expect([d.choice('keys.jump', ''), d.choice('autonext', ''), d.choice('merge', '')], ['30', 'Off', 'false']);
    await t.pumpWidget(const SizedBox());
    await show(t, const SettingsScreen(page: 'subtitles'), lib: d);
    await tap(t, 'Size, Medium'); await t.tap(find.text('Large')); await wait(t);
    await tap(t, 'Show subtitles, Off'); await t.tap(find.text('French')); await wait(t);
    expect([d.choice('subtitles', ''), d.choice('sublang', '')], ['Large', 'fr']);
  });

  testWidgets('another colour changes everything and stays on its page', (t) async {
    final d = three();
    await show(t, const SettingsScreen(page: 'look'), lib: d, size: computer);
    Color main() => Hue.purple.withValues();
    expect(main(), const Color(0xFF7C3AED));
    await tap(t, 'Teal');
    expect([main(), d.choice('theme', '')], [const Color(0xFF0F766E), 'Teal']);
    expect(find.byType(LookPane), findsOneWidget);
    await tap(t, 'White');
    expect(Hue.on.withValues(), Hue.ink);
    expect(t.takeException(), isNull);
  });

  testWidgets('somebody new, changed, and removed', (t) async {
    final d = three();
    await show(t, const SettingsScreen(page: 'people'), lib: d);
    await tap(t, 'Add');
    await tap(t, 'Add');
    expect(find.text('Type a name'), findsOneWidget);
    await t.enterText(field('Name'), 'Omar');
    await tap(t, colors.last);
    await tap(t, 'Add');
    expect([d.people.last.name, d.people.last.color], ['Omar', colors.last]);
    expect({for (final p in d.people.take(d.people.length - 1)) faceOf(p)}, isNot(contains(faceOf(d.people.last))));      // a picture that nobody has
    await t.tap(find.text('Omar').hitTestable().last); await wait(t);
    await tap(t, 'Name and picture of Omar');
    await tap(t, 'For a child, off');
    await tap(t, 'Save');
    expect(d.people.last.kids, isTrue);
    expect(d.people.first.admin, isTrue);
    await tap(t, 'Remove Omar'); await tap(t, 'Remove');
    expect(d.people.length, 3);
  });

  testWidgets('only the admin sees services, devices and people', (t) async {
    const theirs = ['TV services', 'Your devices', 'People'];
    final d = three()..setPin('1234');
    for (final size in const [phone, computer]) {
      d.become('0');
      await show(t, const SettingsScreen(), lib: d, size: size);
      for (final s in theirs) { expect(find.text(s), findsWidgets, reason: s); }
      await t.pumpWidget(const SizedBox());
      for (final p in d.people.skip(1)) {
        d.become(p.id);
        await show(t, const SettingsScreen(), lib: d, size: size);
        for (final s in theirs) { expect(find.text(s), findsNothing, reason: s); }
        expect(find.text('Name and picture'), findsOneWidget);
        expect(find.text('Player'), p.kids ? findsNothing : findsWidgets);
        await t.pumpWidget(const SizedBox());
      }
    }
  });

  testWidgets('by a link the admin’s pages ask for the PIN, and stay shut without one', (t) async {
    final d = three()..setPin('1234');
    d.become(d.people[1].id);
    await show(t, const SettingsScreen(page: 'services'), lib: d, size: computer);
    expect([find.byType(PinPage).evaluate().length, find.byType(ServicesSeen).evaluate().length], [1, 0]);
    for (final n in const [LogicalKeyboardKey.digit1, LogicalKeyboardKey.digit2, LogicalKeyboardKey.digit3, LogicalKeyboardKey.digit4]) { await t.sendKeyEvent(n); await t.pump(); }
    await wait(t);
    expect(find.byType(ServicesSeen), findsOneWidget);
    await t.pumpWidget(const SizedBox());
    d.setPin(null);
    await show(t, const SettingsScreen(page: 'services'), lib: d, size: computer);
    expect(find.byType(ServicesSeen), findsNothing);
  });

  testWidgets('categories are left out by language and brought back', (t) async {
    final d = three();
    await show(t, SortsScreen(d.services.first), lib: d);
    await tap(t, 'French, on');
    expect(d.leftOut, containsAll(['1:0:5', '1:1:3']));
    expect(press('French, off'), findsOneWidget);
    await tap(t, 'Keep everything');
    expect(d.leftOut, isEmpty);
    await tap(t, 'Single categories');
    await t.enterText(field('Search'), 'sport'); await wait(t);
    expect(find.text('EN | SPORTS'), findsOneWidget);
    expect(find.text('EN | NEWS'), findsNothing);
  });

  testWidgets('a guide link that is wrong says so', (t) async {
    final d = three();
    await show(t, const SettingsScreen(page: 'services'), lib: d);
    await open(t);
    await tap(t, 'Guide link, From the service');
    await t.enterText(field('XMLTV address'), 'guide'); await tap(t, 'Save');
    expect(find.text('No guide could be read from this link.'), findsOneWidget);
    await t.enterText(field('XMLTV address'), 'http://epg.example.com/a.xml'); await tap(t, 'Save');
    expect(press('Guide link, Own'), findsOneWidget);
  });

  testWidgets('a key is kept and never shown again', (t) async {
    final d = three();
    await show(t, const SettingsScreen(page: 'accounts'), lib: d);
    await tap(t, 'SubDL, Find subtitles');
    await t.enterText(field('API key'), 'abc123'); await tap(t, 'Save');
    expect(d.choice('subdl.key', ''), 'abc123');
    await tap(t, 'SubDL, Ready');
    expect(find.textContaining('abc123'), findsNothing);
    await tap(t, 'Remove the key');
    expect(d.choice('subdl.key', ''), '');
  });

  testWidgets('backup: saved, opened after asking, and refused when it is none', (t) async {
    DemoHome.one.joined = false; addTearDown(() => DemoHome.one.joined = true); // a Home keeps copies itself
    final d = three(), save = BackupFile.save, open = BackupFile.open;
    addTearDown(() { BackupFile.save = save; BackupFile.open = open; });
    (String, String)? kept;
    BackupFile.save = (n, s) async { kept = (n, s); return true; };
    BackupFile.open = () async => utf8.encode('no backup');
    await show(t, const SettingsScreen(page: 'backup'), lib: d);
    await tap(t, 'Save a backup');
    expect(kept!.$1, 'lectusplay-2026-12-28.json');
    expect(kept!.$2, d.backup());
    await tap(t, 'Open a backup');
    await tap(t, 'Use it');
    expect(find.text('This is not a backup of LectusPlay.'), findsOneWidget);
    await t.pump(const Duration(seconds: 8));
  });

  Map<String, dynamic> keeps(WidgetTester t) {
    DemoHome.one.joined = false; final folders = Folders.one, file = <String, dynamic>{'services': [1]};
    Folders.one = _OneFolder();
    AutoBackup.one = AutoBackup(() => file, () {}, () => '{}', (_) async => null, now: () => DateTime(2026, 12, 28, 9));
    addTearDown(() { DemoHome.one.joined = true; Folders.one = folders; AutoBackup.one = null; });
    return file;
  }
  testWidgets('automatic backup: where to, and a password', (t) async {
    keeps(t);
    await show(t, const SettingsScreen(page: 'backup'), lib: three());
    await tap(t, 'Automatic backup, Off');
    expect(find.text('A server with WebDAV'), findsOneWidget);
    await tap(t, 'A folder, Also one that Google Drive, iCloud or Dropbox keeps');
    expect(find.text('A password for the backup'), findsOneWidget);
    await t.enterText(find.byType(EditableText).last, 'short'); await tap(t, 'Start');
    expect(find.text('It needs 8 characters or more.'), findsOneWidget);
  });
  testWidgets('automatic backup: how it stands, how often, and stopped', (t) async {
    final file = keeps(t);
    file['auto'] = {'where': 'folder', 'path': '/x', 'place': 'Copies', 'lock': 'a long password', 'last': DateTime(2026, 12, 28, 8).millisecondsSinceEpoch};
    await show(t, const SettingsScreen(page: 'backup'), lib: three());
    expect(find.text('They go to Copies, locked with your password.'), findsOneWidget);
    await tap(t, 'Automatic backup, Every day'); await tap(t, 'Every week');
    expect(file['auto']['often'], 'week');
    await tap(t, 'Stop making backups'); await tap(t, 'Stop');
    expect(file.containsKey('auto'), isFalse);
  });

  testWidgets('marks lead to what was said, and a press opens all of it', (t) async {
    final d = three();
    await show(t, Scaffold(body: Center(child: Marks(Demo.films.firstWhere((f) => f.id == 'film-1')))), lib: d);
    await t.tap(find.byType(Marks)); await wait(t);
    expect(find.byType(ReviewsScreen), findsOneWidget);
    expect(find.text('What critics said'), findsOneWidget);
    await t.tap(find.text('ada')); await wait(t);
    expect(find.byType(SelectableText), findsOneWidget);
  });
  testWidgets('places that give marks are written as names, TMDB with the logo it asks for', (t) async {
    await show(t, const Scaffold(body: Column(children: [Source('Rotten Tomatoes'), Source('IMDb'), Source('CinemaScore'), Source('TMDB')])));
    expect([for (final n in const ['Rotten Tomatoes', 'IMDb', 'CinemaScore']) find.text(n).evaluate().length], [1, 1, 1]);
    expect(((t.widget<Image>(find.byType(Image)).image) as AssetImage).assetName, 'assets/logos/tmdb.png');
  });
  testWidgets('the terms and privacy are in the app, as the website has them', (t) async {
    for (final n in const ['terms', 'privacy']) {
      final s = File('assets/legal/$n.md').readAsStringSync(), l = paper(s);
      expect([l.length > 20, l.any((x) => x.contains('](') || x.startsWith('|'))], [true, false]);
    }
    await show(t, const SettingsScreen(page: 'about'), size: computer);
    await t.tap(find.bySemanticsLabel('Terms of use')); await wait(t);
    expect(find.byType(PaperPage), findsOneWidget);
    await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 200))); await wait(t);
    expect(find.text('What you may add'), findsOneWidget);
  });
  testWidgets('arrows go from the list to the page and back', (t) async {
    await show(t, const SettingsScreen(page: 'player'), size: computer);
    bool inPane() => FocusManager.instance.primaryFocus!.context!.findAncestorWidgetOfExactType<PlayerPane>() != null;
    Focus.of(t.element(find.text('People'))).requestFocus(); await t.pump();
    await t.sendKeyEvent(LogicalKeyboardKey.arrowRight); await t.pump();
    expect(inPane(), isTrue);
    await t.sendKeyEvent(LogicalKeyboardKey.arrowLeft); await t.pump();
    expect(inPane(), isFalse);
  });
}

class _OneFolder extends Folders {
  @override
  Future<({String path, String mark})?> choose({bool write = false}) async => (path: '/home/ada/Copies', mark: '');
}
