import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/demo_music.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/listen.dart';
import 'package:lectusplay/music.dart';
import 'package:lectusplay/screens/music_album.dart';
import 'package:lectusplay/screens/music_artist.dart';
import 'package:lectusplay/screens/music_home.dart';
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
