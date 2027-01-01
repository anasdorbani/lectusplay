import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Step;
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/demo_sources.dart';
import 'package:lectusplay/main.dart';
import 'package:lectusplay/pick.dart';
import 'package:lectusplay/screens/add.dart';
import 'package:lectusplay/screens/devices.dart';
import 'package:lectusplay/screens/player.dart';
import 'package:lectusplay/screens/services.dart';
import 'package:lectusplay/screens/sign_in.dart';

import 'look.dart';

final at = DateTime(2026, 12, 28, 20, 59);

class Desk extends Demo {
  Desk({super.empty, this.given, this.source}) : super(at: at);
  final List<Service>? given;
  final Source? source;
  final logins = <(SignIn, int?)>[];
  var flow = StreamController<List<Step>>();
  MediaDoor? pretend;
  @override
  List<Service> get services => given ?? super.services;
  @override
  MediaDoor door() => pretend ?? super.door();
  @override
  SignIn? login(int service) => source != null ? SignIn.other(source!) : given != null ? null : super.login(service);
  @override
  Stream<List<Step>> signIn(SignIn login, {int? service}) { logins.add((login, service)); flow = StreamController(); return flow.stream; }
}

/// A network without servers, or one that never answers.
class Empty extends DemoDoor {
  Empty({this.never = false});
  final bool never;
  bool stopped = false;
  @override
  Stream<MediaPlaceOf> find() => never ? StreamController<MediaPlaceOf>().stream : const Stream.empty();
  @override
  void stop() => stopped = true;
}

class Picks extends Folders {
  Picks({this.there = true, this.folder, this.file, this.broken = false});
  @override
  final bool there;
  final bool broken;
  final ({String path, String mark})? folder;
  final ({String path, String name})? file;
  @override
  Future<({String path, String mark})?> choose({bool write = false}) async => broken ? throw 'no' : folder;
  @override
  Future<({String path, String name})?> playlist() async => broken ? throw 'no' : file;
}

final kinds = [
  Service(id: 1, name: 'My TV', channels: 1240, movies: 18300, shows: 4120, updated: at.subtract(const Duration(hours: 2)), addresses: const [Address('http://tv.example.com:8080', Health.good, 48), Address('http://two.example.com', Health.bad)]),
  Service(id: 2, name: 'Living room shelf', kind: 'jellyfin', about: 'Ada', channels: 3, movies: 410, shows: 62, updated: at.subtract(const Duration(minutes: 8)), addresses: const [Address('http://192.168.1.20:8096', Health.good, 4)]),
  Service(id: 3, name: 'Old films', kind: 'folder', about: '/home/ada/Films/Old films', movies: 38, shows: 2, updated: at),
  Service(id: 4, name: 'Attic', kind: 'home', movies: 120, updated: at),
  Service(id: 5, name: 'Harbour channels', kind: 'file', about: '/home/ada/harbour.m3u', channels: 64, updated: at),
  const Service(id: 6, name: 'Links', kind: 'link', channels: 1, movies: 1),
  const Service(id: 7, name: 'Study', kind: 'emby', about: 'Bo', on: false),
];

Future<void> show(WidgetTester t, Widget home, {Library? lib, Size size = computer, double text = 1}) async {
  t.view.physicalSize = size; t.view.devicePixelRatio = 1;
  t.platformDispatcher.textScaleFactorTestValue = text;
  addTearDown(t.view.reset); addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
  await t.runAsync(fonts);
  await t.pumpWidget(LectusPlay(library: lib ?? Desk(), home: home));
  await wait(t);
}

Future<void> wait(WidgetTester t, [int ms = 500]) async { await t.pump(); await t.pump(); await t.pump(Duration(milliseconds: ms)); }
Finder field(String name) => find.descendant(of: find.byWidgetPredicate((w) => w is Entry && w.name == name), matching: find.byType(EditableText));
Future<void> tap(WidgetTester t, String text) async { final f = find.text(text).last; await t.ensureVisible(f); await t.pump(); await t.tap(f); await wait(t); }

void main() {
  setUp(() => Folders.one = Picks(folder: (path: '/home/ada/Films', mark: 'm'), file: (path: '/home/ada/harbour.m3u', name: 'harbour.m3u')));

  group('pictures', () {
    for (final (n, s) in sizes) {
      testWidgets('add on $n', (t) => look(t, 'add-$n', s, home: const AddScreen()));
    }
    for (final (n, s) in const [('phone', phone), ('flat', flat), ('upright', upright), ('computer', computer)]) {
      testWidgets('first add on $n', (t) => look(t, 'add-first-$n', s, library: Desk(empty: true), home: const AddScreen(first: true)));
      testWidgets('media server on $n', (t) => look(t, 'add-media-$n', s, home: const MediaForm()));
      testWidgets('person on $n', (t) => look(t, 'add-person-$n', s, home: const MediaForm(), then: () => tap(t, 'Living room shelf')));
      testWidgets('code on $n', (t) async {
        await look(t, 'add-code-$n', s, home: const MediaForm(), then: () async { await tap(t, 'Living room shelf'); await tap(t, 'Use a code instead'); });
        await t.pumpWidget(const SizedBox()); await t.pump(const Duration(seconds: 7));
      });
      testWidgets('plex on $n', (t) async {
        await look(t, 'add-plex-code-$n', s, home: const PlexForm());
        await t.pump(const Duration(seconds: 7)); await look(t, 'add-plex-who-$n', s, home: null);
        await tap(t, 'Ada'); await look(t, 'add-plex-servers-$n', s, home: null);
      });
      testWidgets('progress on $n', (t) async {
        final lib = Desk();
        await look(t, 'add-steps-$n', s, library: lib, home: const MediaForm(), then: () async {
          await tap(t, 'Living room shelf'); await tap(t, 'Ada'); await tap(t, 'Sign in');
          lib.flow.add(const [Step('Signed in', done: true), Step('Channels', done: true, note: '3'), Step('Movies', note: '410 so far')]);
        });
      });
      testWidgets('folder on $n', (t) async { Folders.one = Picks(there: n == 'computer'); await look(t, 'add-folder-$n', s, home: const FolderForm()); });
      testWidgets('playlist on $n', (t) => look(t, 'add-playlist-$n', s, home: const PlaylistForm()));
      testWidgets('link on $n', (t) => look(t, 'add-link-$n', s, home: const LinkForm(), then: () => t.enterText(field('Address'), 'https://films.example.com/old/Sherlock%20Jr.mp4')));
      testWidgets('kinds of services on $n', (t) => look(t, 'add-services-$n', n == 'phone' ? const Size(390, 2600) : n == 'computer' ? const Size(1440, 2500) : s, library: Desk(given: kinds), home: const ServicesScreen()));
    }
    testWidgets('what went wrong', (t) => look(t, 'add-wrong', phone, home: const MediaForm(), then: () async { await t.enterText(field('Server address'), 'nowhere'); await tap(t, 'Next'); }));
  });

  group('every size and big letters', () {
    for (final (n, s) in const [('a small phone', Size(320, 568)), ('a phone', phone), ('a phone on its side', flat), ('a small window', Size(700, 480)), ('a computer', computer)]) {
      testWidgets('fits on $n', (t) async {
        for (final w in const [AddScreen(), AddScreen(first: true), MediaForm(), FolderForm(), PlaylistForm(), LinkForm(), ServicesScreen(), PlexForm()]) {
          await show(t, w, size: s, text: 1.8, lib: Desk(given: kinds));
          expect(t.takeException(), isNull);
          await t.pumpWidget(const SizedBox());
        }
        await t.pump(const Duration(seconds: 7));
      });
    }
  });

  group('Plex', () {
    testWidgets('a code, who it is with a PIN, and the server', (t) async {
      final lib = Desk();
      await show(t, const MediaForm(), lib: lib); await tap(t, 'Plex');
      expect(find.text('ABCD'), findsOneWidget); expect(find.text('Open the page'), findsOneWidget);
      await t.pump(const Duration(seconds: 7)); await wait(t);
      await tap(t, 'Bo'); await t.enterText(field('PIN'), '0000'); await tap(t, 'Next');
      expect(find.text('That PIN is not right.'), findsOneWidget);
      await t.enterText(field('PIN'), '1234'); await tap(t, 'Next');
      expect(find.text('Does not answer'), findsOneWidget);
      await tap(t, 'Cabin'); expect(lib.logins, isEmpty);
      await tap(t, 'Shelf');
      final o = lib.logins.single.$1.other!;
      expect([o.kind, o.name, o.server, o.userId, o.ways.length, '$o'.contains('key')], ['plex', 'Shelf', 'p1', '7', 1, false]);
    });
    testWidgets('signing in again takes the server of before by itself', (t) async {
      final lib = Desk();
      await show(t, PlexForm(service: 4, known: Source.media(const MediaPlaceOf(address: 'https://old.example:32400', id: 'p1', name: 'Shelf', plex: true), const MediaPassOf('Ada', '7', ''))), lib: lib);
      await t.pump(const Duration(seconds: 7)); await wait(t); await tap(t, 'Ada');
      expect([lib.logins.single.$2, lib.logins.single.$1.other!.address], [4, 'https://shelf.example:32400']);
    });
  });

  group('the choices', () {
    testWidgets('each opens its form', (t) async {
      for (final (name, kind) in [('TV service', SignInScreen), ('Playlist', PlaylistForm), ('Media server', MediaForm), ('Folder', FolderForm), ('Link', LinkForm), ('From another device', homeOf(Desk()).joined ? DevicesScreen : JoinHome)]) {
        await show(t, const AddScreen());
        await tap(t, name);
        expect(find.byType(kind), findsOneWidget, reason: name);
        await t.pumpWidget(const SizedBox()); await t.pump(const Duration(seconds: 1));
      }
    });
    testWidgets('the plus of the services leads there', (t) async {
      await show(t, const ServicesScreen());
      await t.tap(find.bySemanticsLabel('Add a service')); await wait(t);
      expect(find.byType(AddScreen), findsOneWidget);
    });
  });

  group('a media server', () {
    testWidgets('found, a person, a password', (t) async {
      final lib = Desk();
      await show(t, const MediaForm(), lib: lib);
      expect(find.text('Study'), findsOneWidget);
      await tap(t, 'Living room shelf');
      await tap(t, 'Sign in');
      expect(find.text('Type your username'), findsOneWidget);
      await tap(t, 'Ada');
      await t.enterText(field('Password'), 'wrong');
      await tap(t, 'Sign in');
      expect(find.text('The username or password is not right.'), findsOneWidget);
      expect(lib.logins, isEmpty);
      await t.enterText(field('Password'), 'lamp');
      await tap(t, 'Sign in');
      final o = lib.logins.single.$1.other!;
      expect([o.kind, o.user, o.userId, o.address, o.token], ['jellyfin', 'Ada', 'u-Ada', 'http://192.168.1.20:8096', 'key']);
      expect('$o', isNot(contains('key')));
      lib.flow.add(const [Step('Signed in', done: true), Step('Movies', note: '40 so far')]); await wait(t);
      expect(find.text('40 so far'), findsOneWidget);
      await tap(t, 'Stop');
      expect(lib.flow.hasListener, false);
      expect(find.text('Sign in'), findsOneWidget);
    });
    testWidgets('somebody without a password is in with one press', (t) async {
      final lib = Desk();
      await show(t, const MediaForm(), lib: lib);
      await tap(t, 'Study'); await tap(t, 'Guest');
      expect([lib.logins.single.$1.other!.kind, lib.logins.single.$1.other!.user], ['emby', 'Guest']);
      expect(find.text('Use a code instead'), findsNothing); // Emby has none
    });
    testWidgets('a code, and back to the password', (t) async {
      final lib = Desk();
      await show(t, const MediaForm(), lib: lib);
      await tap(t, 'Living room shelf'); await tap(t, 'Use a code instead');
      expect(find.text('482 913'), findsOneWidget);
      await tap(t, 'Use a password instead');
      await t.pump(const Duration(seconds: 7));
      expect(lib.logins, isEmpty); // the code came too late
      await tap(t, 'Use a code instead'); await t.pump(const Duration(seconds: 7)); await wait(t);
      expect(lib.logins.single.$1.other!.user, 'Ada');
    });
    testWidgets('nothing found: an address, and what is wrong with it', (t) async {
      await show(t, const MediaForm(), lib: Desk()..pretend = Empty());
      expect(find.text('No server found in your home network.'), findsOneWidget);
      await tap(t, 'Next');
      expect(find.text('Type the address of your server'), findsOneWidget);
      await t.enterText(field('Server address'), 'nowhere'); await tap(t, 'Next');
      expect(find.textContaining('No answer from nowhere'), findsOneWidget);
      await t.enterText(field('Server address'), '192.168.1.31'); await tap(t, 'Next');
      expect(find.text('Study'), findsOneWidget);
    });
    testWidgets('an address can be typed while it is still looking, and leaving ends all', (t) async {
      final d = Empty(never: true);
      await show(t, const MediaForm(), lib: Desk()..pretend = d);
      expect(find.text('Looking in your home network'), findsOneWidget);
      await t.enterText(field('Server address'), '192.168.1.20'); await tap(t, 'Next');
      expect(find.text('Living room shelf'), findsOneWidget);
      await t.pumpWidget(const SizedBox());
      expect(d.stopped, true);
    });
    testWidgets('signing in again goes to the known server at once', (t) async {
      final lib = Desk(given: kinds, source: Source.media(DemoDoor.shelf, const MediaPassOf('Ada', 'u-Ada', '')));
      await show(t, const ServicesScreen(), lib: lib, size: const Size(900, 3000));
      await tap(t, 'Sign in again');
      expect(find.text('Living room shelf'), findsWidgets);
      expect(t.widget<EditableText>(field('Username')).controller.text, 'Ada');
      await t.enterText(field('Password'), 'lamp');
      await tap(t, 'Sign in');
      expect(lib.logins.single.$2, 2);
    });
  });

  testWidgets('a folder is chosen, and what fails is said', (t) async {
    final lib = Desk();
    await show(t, const FolderForm(), lib: lib);
    await tap(t, 'Choose a folder');
    expect([lib.logins.single.$1.other!.path, lib.logins.single.$1.other!.mark, lib.logins.single.$1.other!.name], ['/home/ada/Films', 'm', 'Films']);
    lib.flow.add(const [Step('Looking through the folder', failed: true, note: 'There are no films in this folder.')]); unawaited(lib.flow.close()); await wait(t);
    expect(find.text('There are no films in this folder.'), findsOneWidget);
    Folders.one = Picks(broken: true);
    await tap(t, 'Choose a folder');
    expect(find.text('The folder could not be opened. Try again.'), findsOneWidget);
    await tap(t, 'Films on Attic');
    expect(lib.logins.last.$1.other!.kind, 'home');
  });

  testWidgets('a playlist as a link or a file', (t) async {
    final lib = Desk();
    await show(t, const PlaylistForm(), lib: lib);
    await tap(t, 'Add');
    expect(find.text('Paste the link of your playlist'), findsOneWidget);
    await tap(t, 'Choose a file');
    expect([lib.logins.single.$1.other!.kind, lib.logins.single.$1.other!.name], ['file', 'harbour']);
    await tap(t, 'Stop');
    await t.enterText(field('Playlist link'), 'http://tv.example.com/list.m3u'); await tap(t, 'Add');
    expect(lib.logins.last.$1.playlist, 'http://tv.example.com/list.m3u');
    // It closes when everything is there.
    lib.flow.add(const [Step('Channels', done: true)]); unawaited(lib.flow.close()); await wait(t);
    expect(find.text('Stop'), findsNothing);
  });

  testWidgets('a link opens, is kept, and goes', (t) async {
    final lib = Desk();
    await show(t, const LinkForm(), lib: lib);
    await tap(t, 'Open');
    expect(find.text('Paste the address of a film or channel'), findsOneWidget);
    await t.enterText(field('Address'), 'file:///etc/x'); await tap(t, 'Open');
    expect(find.byType(PlayerScreen), findsNothing);
    await t.enterText(field('Address'), 'https://films.example.com/old/Sherlock%20Jr.mp4'); await t.pump();
    await tap(t, 'Open');
    expect(find.byType(PlayerScreen), findsOneWidget);
    expect((lib.links.last.name, lib.links.last.live), ('Sherlock Jr', false));
    await t.pumpWidget(const SizedBox()); await t.pump(const Duration(seconds: 1));
    await show(t, const LinkForm(), lib: lib);
    await t.tap(find.bySemanticsLabel('Remove Detour')); await wait(t);
    expect(lib.links.map((l) => l.name), isNot(contains('Detour')));
  });

  test('names and kinds of addresses', () {
    expect(Link.named('https://films.example.org/old/The%20General.mp4?key=1'), 'The General');
    expect(Link.named('https://cam.example.com/live/index.m3u8'), 'cam.example.com');
    expect([for (final u in ['rtsp://cam.example.com/1', 'https://a.example.com/live.m3u8', 'https://a.example.com/film.mp4', 'udp://239.0.0.1:1234']) Link.likeLive(u)], [true, true, false, true]);
    expect([Link.wrong('https://a.example.com/x'), Link.wrong('udp://239.0.0.1:1234')], [null, null]);
    expect(Link.wrong('a film'), isNotNull);
    expect(Link.wrong('ftp://a.example.com/x'), contains('ftp:'));
  });
}
