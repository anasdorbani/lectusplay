import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/demo_music.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/kept_music.dart';
import 'package:lectusplay/listen.dart';
import 'package:lectusplay/music.dart';
import 'package:lectusplay/screens/down_page.dart';
import 'package:lectusplay/screens/music_album.dart';
import 'package:lectusplay/screens/music_artist.dart';
import 'package:lectusplay/screens/music_home.dart';
import 'package:lectusplay/screens/music_kept.dart';
import 'package:lectusplay/screens/music_words.dart';
import 'package:lectusplay/shell.dart';
import 'package:lectusplay/sound.dart';

import 'look.dart';

const three = [('phone', phone), ('tablet', tablet), ('computer', computer)];

void main() {
  late StillSounder player;
  late DemoMusic demo;
  setUp(() {
    Sounder.make = () => player = StillSounder();
    music = demo = DemoMusic(); sound = Sound((l) => music.tickets(l));
  });
  tearDown(() { sound.dispose(); Sounder.make = StillSounder.new; });

  final first = DemoMusic.all.first;
  Future<void> plays({int from = 0}) async { await sound.play(DemoMusic.of(first), from: from, album: true); player.seek(const Duration(seconds: 21)); }

  for (final (name, size) in [...three, ('upright', upright), ('flat', flat)]) {
    testWidgets('music, $name', (t) async {
      final lib = Demo(at: DateTime(2026, 12, 28, 20, 59)); Lately.add(lib, 'l1'); Lately.add(lib, 'a1');
      await plays();
      await look(t, 'music-$name', size, library: lib, home: const Scaffold(body: MusicPage()));
      expect(find.text('Continue'), findsOneWidget); expect(find.text('Sunday morning'), findsWidgets);
    });
    testWidgets('an album, $name', (t) async {
      await plays();
      await look(t, 'album-$name', size, home: AlbumScreen(first));
      expect(find.text('One clear call'), findsWidgets);
    });
    testWidgets('an artist, $name', (t) async => look(t, 'artist-$name', size, home: ArtistScreen(Artist(id: DemoMusic.by.first.id, name: DemoMusic.by.first.name))));
    testWidgets('a genre, $name', (t) async {
      await look(t, 'genre-$name', size, home: const GenreScreen(By('Folk', 'Folk')));
      expect(find.text('Folk'), findsWidgets); if (name != 'flat') expect(find.text('Heard most'), findsOneWidget);
    });
    testWidgets('a playlist, $name', (t) async => look(t, 'songs-$name', size, home: const ListScreen('Sunday morning', id: 'l1')));
    testWidgets('listening, $name', (t) async {
      await plays();
      await look(t, 'now-$name', size, then: () async => t.tap(find.bySemanticsLabel(RegExp('^Playing now: '))));
      expect(find.bySemanticsLabel('Stop by itself'), findsWidgets);
    });
    testWidgets('words and queue, $name', (t) async {
      await plays();
      await look(t, 'words-$name', size, then: () async {
        await t.tap(find.bySemanticsLabel(RegExp('^Playing now: '))); await t.pumpAndSettle();
        if (find.byType(SungWords).evaluate().isEmpty) await t.tap(find.bySemanticsLabel('Words').hitTestable());
        await t.pumpAndSettle();
      });
      expect(SungWords.at(await demo.words(DemoMusic.of(first).first), const Duration(seconds: 21)), 2);
      await t.tap(find.text('When I put out to sea,')); await t.pump();
      expect(player.at, const Duration(seconds: 24));
    });
    testWidgets('the queue, $name', (t) async {
      await plays();
      await look(t, 'queue-$name', size, then: () async {
        await t.tap(find.bySemanticsLabel(RegExp('^Playing now: '))); await t.pumpAndSettle();
        await t.tap(find.bySemanticsLabel('Queue').hitTestable());
      });
      await t.tap(find.bySemanticsLabel('Take out One clear call')); await t.pump();
      expect(sound.queue.map((s) => s.name), isNot(contains('One clear call')));
    });
  }

  testWidgets('the small bar: over the places of a phone, and away beside a film', (t) async {
    await plays();
    await look(t, 'bar-phone', phone, home: const Shell());
    final bar = t.getRect(find.bySemanticsLabel(RegExp('^Playing now: ')));
    expect(bar.bottom, lessThan(t.getRect(find.bySemanticsLabel('My list')).top));
    await t.tap(find.bySemanticsLabel('Pause')); await t.pump(); expect(sound.playing, false);
    await t.tap(find.bySemanticsLabel('Next')); await t.pump(); expect(sound.song!.name, 'One clear call');
    deck.play(Playing('x', title: 'The General')); await t.pump(const Duration(milliseconds: 300));
    expect(find.bySemanticsLabel(RegExp('^Playing now: ')).hitTestable(), findsNothing);
    deck.close(); await t.pump(const Duration(milliseconds: 300));
  });

  testWidgets('an album comes along: the sign, the line in Downloads, and away again', (t) async {
    final k = demo.kept, songs = DemoMusic.of(first);
    await look(t, 'kept-waits', phone, home: AlbumScreen(first), then: () async => t.tap(find.bySemanticsLabel('Download')));
    expect(k.all.length, songs.length); expect(find.bySemanticsLabel('Starts with Wi-Fi'), findsOneWidget);
    k.comes(2); await t.pump();
    expect(find.bySemanticsLabel(RegExp(r'^\d+ %, stop$')), findsOneWidget); expect(find.bySemanticsLabel(RegExp(', on this phone')), findsNWidgets(2));
  });

  Future<List<Song>> along() async {
    final songs = DemoMusic.of(first);
    await demo.kept.take(songs, album: first);
    // A playlist with one of its songs, and one more.
    await demo.kept.take([songs[1], DemoMusic.of(DemoMusic.all[1]).first], list: ('l9', 'Rain')); demo.kept.comes(99);
    return songs;
  }
  for (final (name, size) in [...three, ('flat', flat)]) {
    testWidgets('what is on this device, $name', (t) async {
      await along();
      await look(t, 'kept-$name', size, home: const KeptScreen());
      expect(find.text('Rain'), findsOneWidget); expect(find.text('Crossing the Bar'), findsOneWidget);
    });
  }
  testWidgets('Downloads has one line for all songs', (t) async {
    await along(); demo.kept.comes(3);
    await look(t, 'kept-downs', phone, home: const DownsScreen(), then: () async => expect(find.textContaining(RegExp(r'^\d+ songs, 93 MB')), findsOneWidget));
    expect(find.textContaining('Nothing is on this phone'), findsNothing);
  });
  testWidgets('away with an album: a playlist keeps its songs', (t) async {
    final k = demo.kept, songs = await along();
    await look(t, 'kept-album', phone, home: AlbumScreen(first), then: () async => t.tap(find.bySemanticsLabel('On this phone').first));
    await t.tap(find.text('Take away from this phone')); await t.pumpAndSettle();
    expect([for (final x in k.all) x.song.name], [songs[1].name, DemoMusic.of(DemoMusic.all[1]).first.name], reason: 'the playlist still wants them');
    // The playlist is another one now.
    await k.listed('l9', 'Rain', [songs[2]]); expect([for (final x in k.all) x.song.name], [songs[2].name]);
    await k.listed('l1', 'Sunday', songs); expect(k.all.length, 1, reason: 'nobody took this one along');
  });

  testWidgets('a press on Play before the songs are there is not lost', (t) async {
    final wait = demo.wait = Completer<void>();
    await t.pumpWidget(LibraryOf(notifier: Demo(), child: MaterialApp(home: AlbumScreen(first))));
    await t.pump(); await t.tap(find.bySemanticsLabel('Play')); await t.pump();
    expect((sound.playing, find.bySemanticsLabel('Play, one moment').evaluate().length), (false, 1));
    wait.complete(); await t.pump(); await t.pump(); await t.pump();
    expect((sound.playing, sound.song!.name), (true, 'Sunset and evening star'));
  });

  test('how long songs are together', () {
    List<Song> l(int n, int seconds) => [for (var i = 0; i < n; i++) Song(id: '$i', name: 'x', length: Duration(seconds: seconds))];
    expect([lengthOf(l(2, 20)), lengthOf(l(1, 60)), lengthOf(l(7, 240)), lengthOf(l(3, 0))], ['2 songs, 40 s', '1 song, 1 min', '7 songs, 28 min', '3 songs']);
  });

  test('what is written with a song comes back', () {
    const s = Song(id: 'x', name: 'One "clear" call', by: [By('Ines Calder', 'r1')], album: 'Crossing', albumId: 'a1', length: Duration(milliseconds: 1234), number: 2, disc: 1, words: true, gain: -3.5);
    final a = KeptAbout.read('x', const KeptAbout(s, picture: 'home:/Items/a1', by: [By('Ada', 'r2')], year: 1999, own: true, lists: {'l1': ('Rain', 4)}).write(), 'file:///c.jpg'), b = a.song;
    expect((b.name, b.artist, b.album, b.albumId, b.length, b.number, b.disc, b.words, b.gain, b.cover), (s.name, s.artist, s.album, s.albumId, s.length, 2, 1, true, -3.5, 'file:///c.jpg'));
    expect((a.picture, a.by.single.name, a.year, a.own), ('home:/Items/a1', 'Ada', 1999, true)); expect(a.lists, {'l1': ('Rain', 4)});
    for (final bad in ['', '[]', '{"by":3,"lists":{"a":1},"long":"x"}']) { expect(KeptAbout.read('x', bad, '').wanted, false); }
  });

  test('half of a song counts as heard, a jump does not', () {
    var now = DateTime(2026); final e = Ear(now: () => now); const long = Duration(minutes: 3);
    bool to(int s, {int? past, bool over = false}) { now = now.add(Duration(seconds: past ?? 10)); return e.hears('a', Duration(seconds: s), long, over: over); }
    expect([to(10), to(20), to(150)], [false, false, false]);
    expect([to(160), to(170), to(180, over: true)], everyElement(false));
    expect([for (var s = 10; s <= 180; s += 10) if (to(s, over: s == 180)) s], [90]);
    expect([for (var s = 10; s <= 180; s += 10) if (to(s)) s], [90], reason: 'again from its beginning');
  });

  test('heard most says nothing while there is little to say', () {
    Song s(String id, int plays) => Song(id: id, name: id, plays: plays);
    expect(mostOf([s('a', 9), s('b', 2), s('c', 0)]), isEmpty);
    expect(mostOf([s('a', 1), s('b', 1), s('c', 1)]), isEmpty);
    expect([for (final x in mostOf([s('a', 1), s('b', 3), s('c', 0), s('d', 7), s('e', 1)], count: 3)) x.id], ['d', 'b', 'a']);
  });

  testWidgets('what was heard most is a list that makes itself', (t) async {
    await look(t, 'music-heard', computer, home: const Scaffold(body: MusicPage()), then: () async => t.tap(find.bySemanticsLabel(RegExp('^Heard most, '))));
    expect(find.byType(ListScreen), findsOneWidget); expect(find.text('Too full for sound'), findsWidgets);
  });

  testWidgets('nothing while nobody heard anything, and genres lead to their page', (t) async {
    demo.played = false;
    await look(t, 'music-new', const Size(1440, 1600), home: const Scaffold(body: MusicPage()));
    expect(find.text('Heard most'), findsNothing);
    await t.tap(find.bySemanticsLabel('Folk')); await t.pumpAndSettle();
    expect(find.byType(GenreScreen), findsOneWidget);
    await t.tap(find.bySemanticsLabel('Mixed')); await t.pump();
    expect((sound.playing, sound.song!.album), (true, 'Night Ferry'));
  });

  testWidgets('all albums, and all artists', (t) async {
    await look(t, 'albums-phone', phone, home: const AllMusic(false)); expect(find.text('Gymnopédies'), findsOneWidget);
    await look(t, 'artists-computer', computer, home: const AllMusic(true)); expect(find.text('Northline Trio'), findsOneWidget);
  });

  testWidgets('a song: its menu, a heart, a playlist', (t) async {
    await look(t, 'song-menu', phone, home: AlbumScreen(first), then: () async => t.tap(find.bySemanticsLabel('More about One clear call')));
    await t.tap(find.text('Favourite')); await t.pumpAndSettle();
    expect(demo.hearts, {'a1-1': true});
    await t.tap(find.bySemanticsLabel('More about One clear call')); await t.pumpAndSettle();
    await t.tap(find.text('Add to a playlist')); await t.pumpAndSettle();
    await t.tap(find.text('Falling asleep')); await t.pumpAndSettle();
    expect((await demo.inList('l3')).single.name, 'One clear call');
    await t.pump(const Duration(seconds: 6));
    await t.tap(find.bySemanticsLabel('More about One clear call')); await t.pumpAndSettle();
    await t.tap(find.text('Add to a playlist')); await t.pumpAndSettle(); await t.tap(find.text('New playlist')); await t.pumpAndSettle();
    await t.enterText(find.byType(TextField), 'Rain'); await t.testTextInput.receiveAction(TextInputAction.go); await t.pumpAndSettle();
    expect((demo.own.last.name, demo.own.last.songs.length), ('Rain', 1));
  });

  testWidgets('Play begins the album, and it stands under Continue', (t) async {
    final lib = Demo(at: DateTime(2026, 12, 28, 20, 59));
    await look(t, 'album-played', phone, library: lib, home: AlbumScreen(DemoMusic.all[3]), then: () async => t.tap(find.bySemanticsLabel('Play')));
    expect((sound.playing, sound.song!.name, Lately.of(lib).join()), (true, 'Sunset and evening star', 'a4'));
  });
}
