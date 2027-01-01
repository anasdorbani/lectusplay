import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/go.dart';
import 'package:lectusplay/main.dart';
import 'package:lectusplay/screens/live_guide.dart';
import 'package:lectusplay/screens/mini.dart';
import 'package:lectusplay/record.dart';
import 'package:lectusplay/screens/player.dart';
import 'package:lectusplay/screens/player_head.dart';
import 'package:lectusplay/screens/player_panel.dart';
import 'package:lectusplay/shell.dart';

import 'look.dart';

final _at = DateTime(2026, 12, 28, 20, 59);

/// The sample service, able to do everything the design shows, writing down what it is told.
class Full extends Demo implements Replays {
  Full() : super(at: _at);
  final seen = <(Playing, Duration, Duration)>[];
  final guides = <String>[];
  bool plain = false;
  int many = 0;
  @override
  void watched(Playing s, Duration at, Duration length) => seen.add((s, at, length));
  @override
  Future<List<Programme>> guide(Channel c) async { guides.add(c.id); return plain || many > 0 ? const [] : super.guide(c); }
  @override
  Future<List<Channel>> channels({String? group}) async => many > 0 ? [for (var i = 0; i < many; i++) Channel(id: 'n$i', name: 'Number $i')] : super.channels(group: group);
  @override
  Future<Playing> open({Item? item, Episode? episode, Channel? channel, Version? version, bool fromStart = false}) async {
    final p = await super.open(item: item, episode: episode, channel: channel, version: version, fromStart: fromStart);
    return Playing(['http:/', channel?.id ?? item!.id, ?episode?.id, ?version?.id].join('/'), title: p.title, note: p.note, live: p.live, from: p.from, item: item, episode: episode, channel: channel, gain: p.gain);
  }

  @override
  Future<Playing> replay(Channel c, Programme p) async => Playing('replay/${c.id}', title: p.name, note: c.name, channel: c);
}

/// Writes down what it is asked, and counts how many connections are open at the same time.
class Fake extends StillEngine {
  Fake() { all.add(this); }
  static final all = <Fake>[];
  static final log = <String>[];
  static int open_ = 0, most = 0;
  static Duration slow = Duration.zero;
  static void clear() { all.clear(); log.clear(); open_ = most = 0; slow = Duration.zero; deck = Deck(); Engine.make = Fake.new; }
  String? broken;
  Duration? pretend;

  /// A channel that is kept: so much before the picture, and so much between it and now.
  Duration kept = Duration.zero, since = Duration.zero;
  @override
  Duration get behind => kept;
  @override
  Duration get late => since;
  @override
  Duration get ahead => kept + since > Duration.zero ? since + const Duration(seconds: 2) : super.ahead;
  @override
  void seek(Duration to) { if (kept + since > Duration.zero) { final by = to - position; kept += by; since -= by; log.add('wound ${by.inSeconds}'); } super.seek(to); }
  bool _connected = false;
  @override
  String? get failure => broken;
  @override
  Duration get length => pretend ?? super.length;
  @override
  Future<void> open(String url, Duration from, {bool live = false, String poster = '', Duration about = Duration.zero, Map<String, String> headers = const {}}) {
    log.add('open $url');
    broken = null;
    _connected = true;
    if (++open_ > most) most = open_;
    return super.open(url, from, live: live, poster: poster, about: about);
  }

  @override
  Future<void> stop() async {
    if (slow > Duration.zero) await Future<void>.delayed(slow);
    await super.stop();
    if (_connected) { _connected = false; open_--; log.add('stop'); }
  }

  void fail(String words) { broken = words; pause(); }
}

/// Only writes down what is asked of the recordings.
class Asked extends Plans {
  bool may = false;
  Plan? on;
  final log = <String>[];
  void tell() => notifyListeners();
  @override
  bool get canRecord => may;
  @override
  Plan? recording(Channel c) => on?.channel.id == c.id ? on : null;
  @override
  Future<void> record(Channel c, [Programme? p]) async { log.add('record ${c.name} ${p?.name}'); on = Plan(id: 1, record: true, channel: c, title: p?.name ?? c.name, start: _at, stop: _at); tell(); }
  @override
  Future<void> cancel(Plan p) async { log.add('cancel'); on = null; tell(); }
}

/// Tells what it knows of a film only when it is told to.
class Late extends Full {
  final come = Completer<void>();
  @override
  Future<Item> item(String id) async { await come.future; return super.item(id); }
}

/// Never shows a picture, as a channel that takes long.
class Slow extends StillEngine {
  @override
  bool get waiting => true;
}

Future<void> settle(WidgetTester t, [int n = 6]) async { for (var i = 0; i < n; i++) { await t.pump(const Duration(milliseconds: 100)); } }

/// A row further down in the side panel.
Future<void> reach(WidgetTester t, Finder f) async { await t.dragUntilVisible(f, find.byType(ListView).last, const Offset(0, -60)); await t.ensureVisible(f); await settle(t); }

/// The light behind the posters gives up looking after a while.
Future<void> dark(WidgetTester t) async { await t.pumpWidget(const SizedBox()); for (var i = 0; i < 3; i++) { await t.pump(const Duration(seconds: 21)); } }

Future<Full> app(WidgetTester t, Widget home, {Size size = flat, Full? lib}) async {
  t.view.physicalSize = size; t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
  final l = lib ?? Full();
  await t.pumpWidget(LectusPlay(library: l, home: home));
  await settle(t);
  return l;
}

Playing film([Duration from = const Duration(minutes: 38, seconds: 12)]) { final m = Demo.films[2]; return Playing('http://film-1/b', title: m.name, note: m.versions[1].name, item: m, from: from); }
Future<Playing> episode(Full l, int n) async => l.open(item: Demo.showsAll[0], episode: (await l.episodes(Demo.showsAll[0], 1))[n - 1]);
Finder label(Pattern s) => find.bySemanticsLabel(s);
double controls(WidgetTester t, [String name = 'Metropolis']) => t.widget<AnimatedOpacity>(find.ancestor(of: name == 'Waking' ? find.byType(PlayerHead) : find.text(name), matching: find.byType(AnimatedOpacity)).first).opacity;

void main() {
  setUp(Fake.clear);

  group('pictures', () {
    setUp(() => Engine.make = StillEngine.new);
    for (final (n, s) in [('Live', phone), ('LiveFlat', flat), ('TabLive', tablet), ('UprightLive', upright), ('DeskLive', computer)]) {
      testWidgets('live, $n', (t) => look(t, n, s, library: Full(), home: const Shell(start: 1)));
      testWidgets('live search, $n', (t) => look(t, '${n}Search', s, library: Full(), home: const Shell(start: 1), then: () async {
        await t.tap(label('Search channels and programmes')); await t.pump(const Duration(milliseconds: 400));
        if (s == phone) t.view.viewInsets = const FakeViewPadding(bottom: 300 * 1.5);
        await t.enterText(find.byType(EditableText), 'harb'); await t.pump(const Duration(milliseconds: 200));
      }));
    }
    testWidgets('live, scrolled', (t) => look(t, 'LiveLow', phone, library: Full()..many = 60, home: const Shell(start: 1), then: () => t.drag(find.text('Number 2'), const Offset(0, -300))));
    testWidgets('live, groups', (t) => look(t, 'LiveGroups', phone, library: Full(), home: const Shell(start: 1), then: () => t.tap(find.text('All channels'))));
    testWidgets('live, day', (t) => look(t, 'LiveDay', phone, library: Full(), home: const Shell(start: 1), then: () => t.tap(label('Programmes of this channel'))));
    testWidgets('live, no guide', (t) => look(t, 'LivePlain', phone, library: Full()..plain = true, home: const Shell(start: 1)));
    testWidgets('live, by number', (t) => look(t, 'LiveNumber', phone, library: Full(), home: const Shell(start: 1), then: () => t.tap(label('Order: by name'))));
    testWidgets('live, the next channel comes', (t) async {
      Engine.make = Slow.new;
      await look(t, 'LiveWait', phone, library: Full(), home: const Shell(start: 1));
      await look(t, 'DeskLiveWait', computer, library: Full(), home: const Shell(key: ValueKey(1), start: 1));
    });
    testWidgets('live, a channel that fails', (t) async {
      Engine.make = Fake.new;
      for (final (n, s) in [('Live', phone), ('TabLive', tablet), ('DeskLive', computer)]) { await look(t, '${n}Fail', s, library: Full(), home: Shell(key: ValueKey(n), start: 1), then: () async => Fake.all.last.fail('Your TV service closed the connection.')); }
    });
    testWidgets('live, tablet groups', (t) => look(t, 'TabLiveGroups', tablet, library: Full(), home: const Shell(start: 1), then: () => t.tap(find.text('All channels'))));
    testWidgets('live, computer without a guide', (t) => look(t, 'DeskLivePlain', computer, library: Full()..plain = true, home: const Shell(start: 1)));
    testWidgets('how it grows', (t) async {
      for (final (n, s) in [('Live', phone), ('TabLive', tablet), ('DeskLive', computer)]) {
        for (final ms in [60, 130, 220, 600]) {
          await look(t, '${n}Grow$ms', s, library: Full(), home: Shell(key: ValueKey('$n$ms'), start: 1), then: () async { await t.tap(label('Pitch One, full screen')); await t.pump(); await t.pump(Duration(milliseconds: ms)); }, still: true);
          Navigator.of(t.element(find.byType(Shell, skipOffstage: false)), rootNavigator: true).popUntil((r) => r.isFirst);
          await settle(t);
        }
      }
    });
    for (final (n, size) in [('WoundDesk', computer), ('WoundFlat', flat), ('WoundUp', phone), ('WoundLittle', const Size(320, 640))]) {
      testWidgets('wound $n', (t) async {
        Fake.clear();
        final asked = Asked()..may = true; plans = asked; addTearDown(() => plans = Plans());
        final c = Demo.all.firstWhere((c) => c.name == 'Pitch One');
        await look(t, n, size, library: Full(), home: PlayerScreen(Playing('http://x/pitch', title: c.name, live: true, channel: c)), then: () async {
          (deck.engine! as Fake)..kept = const Duration(minutes: 45)..since = const Duration(minutes: 12, seconds: 5);
          await asked.record(c);
          await t.sendKeyEvent(LogicalKeyboardKey.f5);
          await t.pump(const Duration(milliseconds: 300));
        });
      });
    }
    testWidgets('player', (t) => look(t, 'Player', flat, library: Full(), home: PlayerScreen(film(const Duration(minutes: 38, seconds: 11)))));
    testWidgets('player, computer', (t) => look(t, 'DeskPlayer', computer, library: Full(), home: PlayerScreen(film(const Duration(minutes: 38, seconds: 11)))));
    testWidgets('player, upright', (t) => look(t, 'PlayerUp', phone, library: Full(), home: PlayerScreen(film())));
    testWidgets('player, versions', (t) => look(t, 'PlayerVersions', flat, library: Full(), home: PlayerScreen(film()), then: () => t.tap(label('Version'))));
    for (final (n, s) in [('', flat), ('Up', phone), ('Desk', computer), ('Tab', tablet)]) {
      testWidgets('player, panels $n', (t) async {
        for (final what in ['Audio', 'Subtitles', 'Settings']) { await look(t, 'Panel$n$what', s, library: Full(), home: PlayerScreen(film(), key: ValueKey(what)), then: () async { if (label(what).evaluate().isNotEmpty) { await t.tap(label(what)); } else { await t.tap(label('Settings')); await settle(t); await t.tap(label(RegExp('^$what'))); } }); for (var n = 0; n < 2 && find.byType(SidePanel).evaluate().isNotEmpty; n++) { await t.binding.handlePopRoute(); await settle(t); } }
        await look(t, 'Panel${n}Link', s, library: Full(), home: PlayerScreen(film(), key: const ValueKey('link')), then: () async { await t.tap(label('Settings')); await settle(t); await reach(t, find.text('Network and picture')); await t.tap(find.text('Network and picture')); });
      });
      testWidgets('player, an episode $n', (t) async { final l = Full(); await look(t, 'Show$n', s, library: l, home: PlayerScreen(await episode(l, 3))); });
      testWidgets('player, a channel $n', (t) => look(t, 'Channel$n', s, library: Full(), home: PlayerScreen(Playing('', title: 'Pitch One', live: true, channel: Demo.all[2]))));
      testWidgets('player, continue $n', (t) => look(t, 'Ask$n', s, library: Full(), home: PlayerScreen(film(), ask: true)));
      testWidgets('player, shelves $n', (t) async {
        final l = Full();
        await look(t, 'Shelf$n', s, library: l, home: PlayerScreen(await episode(l, 3)), then: () async { if (s != phone) await t.tap(label('Episodes')); });
        await t.pumpWidget(const SizedBox()); await settle(t);
        await look(t, 'ShelfLive$n', s, library: Full(), home: PlayerScreen(Playing('', title: 'Pitch One', live: true, channel: Demo.all[2]), key: const ValueKey(2)), then: () async { if (s != phone) await t.tap(label('Channels')); });
      });
    }
    testWidgets('player, small over the pages', (t) => look(t, 'Mini', phone, library: Full(), home: const Shell(start: 2), then: () async {
      Navigator.of(t.element(find.byType(Shell))).push(PageRouteBuilder<void>(pageBuilder: (_, _, _) => PlayerScreen(film())));
      await settle(t, 8); await t.binding.handlePopRoute(); await settle(t);
      addTearDown(Mini.one.close);
    }));
    testWidgets('player, tablet and upright', (t) async { for (final (n, s) in [('TabPlayer', tablet), ('UprightPlayer', upright)]) { await t.pumpWidget(const SizedBox()); await settle(t); await look(t, n, s, library: Full(), home: PlayerScreen(film(), key: ValueKey(n))); } });
    testWidgets('player, computer versions', (t) => look(t, 'DeskVersions', computer, library: Full(), home: PlayerScreen(film()), then: () => t.tap(label('Version'))));
    testWidgets('player, more like this', (t) => look(t, 'PlayerMore', flat, library: Full(), home: PlayerScreen(film()), then: () => t.tap(label('More like this'))));
    testWidgets('episodes', (t) async {
      final l = Full(), p = await episode(l, 3);
      await look(t, 'Episodes', flat, library: l, home: PlayerScreen(Playing('', title: p.title, note: 'The Keeper’s Log, English 4K', item: p.item, episode: p.episode)), then: () => t.tap(label('Episodes')));
    });
    testWidgets('next', (t) async {
      final l = Full(), p = await episode(l, 3);
      await look(t, 'PlayerNext', flat, library: l, home: PlayerScreen(Playing('', title: p.title, note: p.note, item: p.item, episode: p.episode, from: const Duration(minutes: 48, seconds: 36))));
    });
    testWidgets('live, full', (t) => look(t, 'PlayerLive', flat, library: Full(), home: PlayerScreen(Playing('', title: 'Pitch One', live: true, channel: Demo.all[2]))));
    testWidgets('failure', (t) async {
      Engine.make = Fake.new;
      await look(t, 'PlayerFailure', flat, library: Full(), home: PlayerScreen(film()), then: () async => Fake.all.last.fail('Your TV service closed the connection.'));
    });
    testWidgets('large text', (t) async {
      t.platformDispatcher.textScaleFactorTestValue = 1.3;
      addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
      for (final (n, s) in [('phone', phone), ('flat', flat), ('tablet', tablet), ('upright', upright), ('computer', computer)]) {
        await t.pumpWidget(const SizedBox()); await settle(t);
        await look(t, 'large-live-$n', s, library: Full(), home: Shell(key: ValueKey(n), start: 1));
        await t.pumpWidget(const SizedBox()); await settle(t);
        await look(t, 'large-player-$n', s, library: Full(), home: PlayerScreen(film(), key: ValueKey('p$n')));
      }
    });
  });

  group('one connection', () {
    testWidgets('first tap plays small, second fills the screen with the same engine, and it comes back', (t) async {
      await app(t, const Shell(start: 1), size: phone);
      expect(Fake.log, ['open http://c3']);
      await t.drag(find.byType(ListView).first, const Offset(0, 600)); // the list opened at the channel that plays
      await settle(t);
      await t.tap(find.text('Evening news'));
      await settle(t);
      expect(find.byType(PlayerScreen), findsNothing);
      expect(Fake.log, ['open http://c3', 'stop', 'open http://c1']);
      await t.tap(find.text('Evening news').last);
      await settle(t);
      expect(find.byType(PlayerScreen), findsOneWidget);
      expect(Fake.log.length, 3);
      await t.binding.handlePopRoute();
      await settle(t);
      expect(find.byType(PlayerScreen), findsNothing);
      expect(Fake.log.length, 3);
      expect(deck.ready, isTrue);
      expect((Fake.all.length, Fake.most, Fake.open_), (1, 1, 1));
    });

    testWidgets('fast switching never opens two, and the last one wins', (t) async {
      await app(t, const Shell(start: 1), size: tablet);
      Fake.slow = const Duration(milliseconds: 250);
      for (final n in ['Harbour News, ', 'Northline, ', 'Harbour News, ', 'Northline, ']) { await t.tap(label(RegExp('^$n(?!full)')).first); await t.pump(const Duration(milliseconds: 40)); }
      await settle(t, 20);
      expect(Fake.most, 1);
      expect(Fake.log.last, 'open http://c2');
      Fake.slow = Duration.zero;
    });

    testWidgets('leaving the Live tab closes it, coming back opens it again', (t) async {
      await app(t, const Shell(start: 1), size: phone);
      await t.tap(label('Movies'));
      await settle(t);
      expect((Fake.open_, deck.playing), (0, null));
      await t.tap(label('Live'));
      await settle(t);
      expect((Fake.open_, Fake.most), (1, 1));
      await dark(t);
    });

    testWidgets('a film started over a channel closes the channel first', (t) async {
      final l = await app(t, const Shell(start: 1), size: phone);
      Fake.slow = const Duration(milliseconds: 200);
      Navigator.of(t.element(find.byType(Shell))).push(PageRouteBuilder<void>(pageBuilder: (_, _, _) => PlayerScreen(film())));
      await settle(t, 12);
      expect(Fake.log, ['open http://c3', 'stop', 'open http://film-1/b']);
      await t.binding.handlePopRoute();
      await settle(t, 12);
      expect(Fake.log.sublist(3), ['stop', 'open http://c3']);
      expect(Fake.most, 1);
      expect(l.seen, isNotEmpty);
      Fake.slow = Duration.zero;
    });

    testWidgets('a past programme can be watched again', (t) async {
      await app(t, const Shell(start: 1), size: phone);
      await t.tap(label('Programmes of this channel'));
      await settle(t);
      await t.tap(find.text('Earlier today'));
      await settle(t, 10);
      expect(Fake.log, ['open http://c3', 'stop', 'open replay/c3']);
      await t.binding.handlePopRoute();
      await settle(t, 10);
      expect(Fake.log.last, 'open http://c3');
      expect(Fake.most, 1);
    });
  });

  testWidgets('a long list loads only the guides it shows', (t) async {
    for (final (s, most) in [(phone, 20), (computer, 30)]) {
      debugDefaultTargetPlatformOverride = s == computer ? TargetPlatform.linux : TargetPlatform.iOS;
      final l = await app(t, Shell(key: ValueKey(s), start: 1), size: s, lib: Full()..many = 1240);
      expect(l.guides.length, lessThan(most));
      expect(find.text('Number 1'), findsWidgets);
      debugDefaultTargetPlatformOverride = null;
    }
  });

  testWidgets('arrow keys move in the time guide and Enter plays', (t) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.linux;
    await app(t, const Shell(start: 1), size: computer);
    for (final k in [LogicalKeyboardKey.arrowDown, LogicalKeyboardKey.arrowDown, LogicalKeyboardKey.enter]) { await t.sendKeyEvent(k); await settle(t); }
    expect(Fake.log.last, 'open http://c10');
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await settle(t);
    expect(find.byType(PlayerScreen), findsOneWidget);
    expect(Fake.log.length, 3);
    debugDefaultTargetPlatformOverride = null;
  });

  group('player', () {
    testWidgets('controls hide and return', (t) async {
      await app(t, PlayerScreen(film()));
      expect(controls(t), 1);
      await t.pump(const Duration(seconds: 4));
      expect(controls(t), 0);
      await t.tapAt(const Offset(420, 120));
      await settle(t);
      expect(controls(t), 1);
      Fake.all.last.pause();
      await t.pump(const Duration(seconds: 8));
      expect(controls(t), 1);
    });

    testWidgets('double tap jumps ten seconds', (t) async {
      await app(t, PlayerScreen(film()));
      final was = deck.engine!.position;
      for (var i = 0; i < 2; i++) { await t.tapAt(const Offset(780, 190)); await t.pump(const Duration(milliseconds: 50)); }
      expect((deck.engine!.position - was).inSeconds, inInclusiveRange(9, 11));
      for (var i = 0; i < 2; i++) { await t.pump(const Duration(milliseconds: 400)); }
      for (var i = 0; i < 2; i++) { await t.tapAt(const Offset(60, 190)); await t.pump(const Duration(milliseconds: 50)); }
      expect((deck.engine!.position - was).inSeconds, inInclusiveRange(0, 2));
      await t.pump(const Duration(seconds: 1));
    });

    testWidgets('dragging the line shows where you land, then goes there', (t) async {
      await app(t, PlayerScreen(film()));
      final line = t.getRect(label('Position'));
      final g = await t.startGesture(line.centerLeft + const Offset(100, 4));
      await g.moveTo(line.center + const Offset(0, 4)); await t.pump();
      await g.moveTo(line.center + const Offset(1, 4)); await t.pump();
      expect(find.textContaining('1:14:4'), findsWidgets);
      expect(deck.engine!.position.inMinutes, 38);
      await g.up();
      await t.pump();
      expect(deck.engine!.position.inMinutes, 74);
    });

    testWidgets('another version opens at the same place, after the first is closed', (t) async {
      final l = await app(t, PlayerScreen(film()));
      deck.engine!.seek(const Duration(minutes: 50));
      await t.tap(label('Version'));
      await settle(t);
      await t.tap(find.byKey(const ValueKey('version c')));
      await settle(t);
      expect(Fake.log, ['open http://film-1/b', 'stop', 'open http://film-1/c']);
      expect(deck.playing!.from.inMinutes, 50);
      expect(deck.engine!.position.inMinutes, 50);
      expect(l.seen.last.$2.inMinutes, 50);
      expect(Fake.most, 1);
    });

    testWidgets('the next episode is offered in the last half minute and starts at the end', (t) async {
      final l = Full(), p = await episode(l, 3);
      await app(t, PlayerScreen(p), lib: l);
      expect(find.text('Next episode'), findsNothing);
      deck.engine!.seek(deck.engine!.length - const Duration(seconds: 12));
      await settle(t);
      expect(find.text('Next episode'), findsOneWidget);
      await t.pump(const Duration(seconds: 8));
      expect(deck.playing!.episode!.number, 3);
      for (var i = 0; i < 20; i++) { await t.pump(const Duration(milliseconds: 250)); }
      await settle(t);
      expect(deck.playing!.episode!.number, 4);
      expect(find.text('Next episode'), findsNothing);
      expect(l.seen.last.$2, l.seen.last.$3);
      expect(Fake.most, 1);
    });

    testWidgets('with known credits it starts after eight seconds of them', (t) async {
      final l = Full()..choose('credits:show-500', '100'), p = await episode(l, 3);
      await app(t, PlayerScreen(p), lib: l);
      deck.engine!.seek(deck.engine!.length - const Duration(seconds: 99));
      for (var i = 0; i < 24; i++) { await t.pump(const Duration(milliseconds: 250)); }
      expect((find.text('Next episode').evaluate().length, deck.playing!.episode!.number), (1, 3));
      for (var i = 0; i < 16; i++) { await t.pump(const Duration(milliseconds: 250)); }
      await settle(t);
      expect(deck.playing!.episode!.number, 4);
    });

    testWidgets('the next episode can be refused', (t) async {
      final l = Full(), p = await episode(l, 3);
      await app(t, PlayerScreen(p), lib: l);
      deck.engine!.seek(deck.engine!.length - const Duration(seconds: 25));
      await settle(t);
      await t.tap(label('Stay here'));
      await t.pump(const Duration(seconds: 12));
      await settle(t);
      expect(find.text('Next episode'), findsNothing);
      expect(deck.playing!.episode!.number, 3);
    });

    testWidgets('an intro that was marked once is skipped in every episode', (t) async {
      final l = Full();
      await app(t, PlayerScreen(await episode(l, 3)), lib: l);
      Future<void> mark(int second) async {
        deck.engine!.seek(Duration(seconds: second));
        await settle(t, 2);
        await t.tapAt(const Offset(420, 130)); await settle(t, 5);
        if (label('Settings').evaluate().isEmpty || controls(t, 'Waking') == 0) { await t.tapAt(const Offset(420, 130)); await settle(t, 5); }
        await t.tap(label('Settings')); await settle(t);
        await reach(t, find.text('Intro'));
        await t.tap(find.text('Intro')); await settle(t, 2);
        await t.binding.handlePopRoute(); await settle(t);
      }

      await mark(20); await mark(80);
      expect(l.choice('intro:show-500', ''), matches(r'^2\d-8\d$'));
      await t.pumpWidget(const SizedBox()); await settle(t);
      await app(t, PlayerScreen(await episode(l, 4), key: UniqueKey()), lib: l);
      deck.engine!.seek(const Duration(seconds: 30));
      await settle(t);
      await t.tap(find.text('Skip intro'));
      await settle(t);
      expect(deck.engine!.position.inSeconds, inInclusiveRange(80, 92));
      expect(find.text('Skip intro'), findsNothing);
    });

    testWidgets('it waits for an answer, and continues without one', (t) async {
      await app(t, PlayerScreen(film(), ask: true));
      expect((find.text('Continue from 38:12').evaluate().length, deck.engine!.playing), (1, false));
      await t.pump(const Duration(seconds: 7)); await settle(t);
      expect((find.text('Continue from 38:12').evaluate().length, deck.engine!.playing), (0, true));
      await t.pumpWidget(const SizedBox()); await settle(t);
      await app(t, PlayerScreen(film(), key: UniqueKey(), ask: true));
      await t.tap(find.text('From the start')); await settle(t, 2);
      expect((deck.engine!.playing, deck.engine!.position.inMinutes), (true, 0));
    });

    testWidgets('a version for one episode only does not change the show', (t) async {
      final l = Full(), shows = Demo.showsAll[0];
      await app(t, PlayerScreen(await episode(l, 3)), lib: l);
      l.choose('everyepisode', 'Off');
      await t.tap(label('Version')); await settle(t);
      await t.tap(find.byKey(ValueKey('version ${shows.versions.firstWhere((v) => v.name.contains('Full HD')).id}'))); await settle(t);
      expect(Fake.log.last, endsWith(shows.versions.firstWhere((v) => v.name.contains('Full HD')).id));
      await t.pump(const Duration(seconds: 11));
      expect(l.seen.last.$1.version?.id, isNot(shows.versions.firstWhere((v) => v.name.contains('Full HD')).id));
    });

    testWidgets('previous and next go through the channels of the group', (t) async {
      final l = Full(), all = await l.channels(group: Demo.all[2].group), i = all.indexWhere((c) => c.id == Demo.all[2].id);
      await app(t, PlayerScreen(Playing('http://x', title: 'Pitch One', live: true, channel: Demo.all[2])), lib: l);
      await t.tap(label('Next channel')); await settle(t);
      expect(deck.playing!.channel!.id, all[(i + 1) % all.length].id);
      await t.tap(label('Previous channel')); await settle(t);
      expect(deck.playing!.channel!.id, all[i].id);
    });

    /// A channel in the player, with so much kept of it.
    Future<Fake> channel(WidgetTester t, {Size size = computer, Duration kept = const Duration(minutes: 10)}) async {
      await app(t, const SizedBox(), size: size);
      final c = Demo.all.firstWhere((c) => c.name == 'Pitch One');
      Navigator.of(t.element(find.byType(SizedBox).first)).push(PageRouteBuilder<void>(pageBuilder: (_, _, _) => PlayerScreen(Playing('http://x/pitch', title: c.name, live: true, channel: c))));
      await settle(t);
      final e = deck.engine! as Fake..kept = kept;
      e.seek(e.position); await settle(t);
      return e;
    }

    testWidgets('a channel is wound back, and one press goes back to live', (t) async {
      final e = await channel(t);
      expect(label('Back to live'), findsNothing);
      for (var i = 0; i < 3; i++) { await t.sendKeyEvent(LogicalKeyboardKey.arrowLeft); await t.pump(const Duration(milliseconds: 50)); }
      expect(e.since, Duration.zero, reason: 'many presses are one jump');
      await t.pump(const Duration(milliseconds: 400));
      expect(e.since.inSeconds, 30);
      await t.pump(const Duration(seconds: 1));
      expect(find.text('-0:30', findRichText: true), findsOneWidget);
      await t.sendKeyEvent(LogicalKeyboardKey.arrowRight); await t.pump(const Duration(milliseconds: 1100));
      expect(e.since.inSeconds, 20);
      await t.tap(label('Back to live')); await t.pump(const Duration(milliseconds: 1100));
      expect(e.since, Duration.zero);
      expect(label('Back to live'), findsNothing);
      // The line: half an hour into the programme is further back than anything kept.
      final line = t.getRect(label('Position'));
      await t.tapAt(line.centerLeft + const Offset(5, 0)); await t.pump(const Duration(milliseconds: 1100));
      expect(e.since.inSeconds, 598);
      expect(find.text('-9:58', findRichText: true), findsWidgets);
      expect(Fake.open_, 1);
      await dark(t);
    });

    testWidgets('a channel that is not kept has no line to wind', (t) async {
      final e = await channel(t, kept: Duration.zero);
      expect(label('Position'), findsNothing);
      final log = Fake.log.length;
      await t.sendKeyEvent(LogicalKeyboardKey.arrowLeft); await t.pump(const Duration(seconds: 1));
      expect(find.text('This channel can’t be wound back'), findsOneWidget);
      expect((e.since, Fake.log.length), (Duration.zero, log));
      await dark(t);
    });

    testWidgets('page up and down, a number, and the channel before', (t) async {
      await channel(t);
      final all = await Full().channels(), group = all.where((c) => c.group == deck.playing!.channel!.group).toList();
      String on() => deck.playing!.channel!.name;
      final i = group.indexWhere((c) => c.name == 'Pitch One');
      await t.sendKeyEvent(LogicalKeyboardKey.pageDown); await settle(t);
      expect(on(), group[(i + 1) % group.length].name);
      await t.sendKeyEvent(LogicalKeyboardKey.pageUp); await settle(t);
      expect(on(), 'Pitch One');
      final other = all.firstWhere((c) => c.number > 0 && c.name != 'Pitch One');
      for (final d in '${other.number}'.split('')) { await t.sendKeyEvent(LogicalKeyboardKey(d.codeUnitAt(0)), character: d); await t.pump(); }
      await t.pump(const Duration(milliseconds: 100));
      expect(find.text('${other.number}  ${other.name}'), findsOneWidget);
      await t.pump(const Duration(milliseconds: 1400)); await settle(t);
      expect(on(), other.name);
      await t.sendKeyEvent(LogicalKeyboardKey.backspace); await settle(t);
      expect(on(), 'Pitch One');
      for (var i = 0; i < 4; i++) { await t.sendKeyEvent(LogicalKeyboardKey.digit9, character: '9'); await t.pump(); }
      await t.pump(const Duration(milliseconds: 1500)); await t.pump(const Duration(milliseconds: 300));
      expect(find.text('No channel 9999'), findsOneWidget);
      expect((on(), Fake.open_), ('Pitch One', 1));
      await dark(t);
    });

    testWidgets('recording from the player', (t) async {
      final asked = Asked(); plans = asked; addTearDown(() => plans = Plans());
      await channel(t);
      expect(label('Record'), findsNothing, reason: 'an iPhone, or somebody who may not');
      asked.may = true; asked.tell(); await t.pump();
      await t.tap(label('Record')); await t.pump();
      expect(asked.log.single, startsWith('record Pitch One Harbour City v Northgate'));
      expect(label('Record'), findsNothing);
      // The same channel comes through the recording now, and goes on.
      final p = deck.playing!;
      deck.play(Playing('http://127.0.0.1/tape', title: p.title, live: true, channel: p.channel)); await settle(t);
      expect(find.byType(PlayerScreen), findsOneWidget);
      await t.sendKeyEvent(LogicalKeyboardKey.space); await t.pump();
      expect(deck.engine!.playing, false);
      await t.tap(label('Stop recording')); await t.pump();
      expect((asked.log.last, label('Record').evaluate().length), ('cancel', 1));
      await dark(t);
    });

    testWidgets('the sleep timer stops it', (t) async {
      await app(t, const Shell(start: 2));
      Navigator.of(t.element(find.byType(Shell))).push(PageRouteBuilder<void>(pageBuilder: (_, _, _) => PlayerScreen(film())));
      await settle(t);
      await t.tap(label('Settings')); await settle(t);
      await t.tap(find.text('Sleep timer')); await settle(t);
      await t.tap(find.text('15 min')); await settle(t);
      expect(find.text('15 min'), findsOneWidget);
      await t.binding.handlePopRoute(); await settle(t);
      PlayerScreen.sleep(Duration.zero);
      await settle(t, 10);
      expect((find.byType(PlayerScreen).evaluate().length, Fake.open_), (0, 0));
      await dark(t);
    });

    testWidgets('the sleep timer closes a channel, and Live TV does not start it again', (t) async {
      await app(t, const Shell(start: 1));
      await settle(t, 6);
      for (var i = 0; i < 2 && find.byType(PlayerScreen).evaluate().isEmpty; i++) { await t.tap(find.byType(ChannelRow).hitTestable().first); await settle(t, 8); }
      expect(find.byType(PlayerScreen), findsOneWidget);
      PlayerScreen.sleep(Duration.zero);
      await settle(t, 12);
      expect((find.byType(PlayerScreen).evaluate().length, deck.playing, Fake.open_), (0, null, 0));
      await t.tap(find.byType(ChannelRow).hitTestable().first); await settle(t, 8);
      expect((deck.playing?.live, Fake.open_), (true, 1)); // a press brings it back
      await dark(t);
    });

    testWidgets('the name, the buttons and the line never lie over each other', (t) async {
      final l = Full(), p = await episode(l, 3);
      for (final scale in [1.0, 1.5]) {
        t.platformDispatcher.textScaleFactorTestValue = scale;
        for (final w in [320.0, 390.0, 600.0, 844.0, 1000.0, 1440.0, 2200.0]) {
          for (final h in [320.0, 390.0, 480.0, 560.0, 700.0, 900.0, 1300.0]) {
            await app(t, PlayerScreen(Playing('$w/$h/$scale', title: p.title, item: p.item, episode: p.episode), key: UniqueKey()), size: Size(w, h), lib: l);
            expect(t.takeException(), isNull, reason: '$w x $h, letters $scale');
            final names = find.byType(PlayerHead), head = names.evaluate().isEmpty ? Rect.zero : t.getRect(names), play = t.getRect(label('Pause')), line = t.getRect(label('Position')), back = t.getRect(label('Back'));
            if (head.height > 0) { expect((head.overlaps(play), head.overlaps(line), head.overlaps(back)), (false, false, false), reason: '$w x $h, letters $scale: $head $play $line $back'); }
            expect((play.overlaps(line), play.overlaps(back)), (false, false), reason: '$w x $h, letters $scale: $play $line');
          }
        }
      }
      t.platformDispatcher.clearTextScaleFactorTestValue();
    });

    testWidgets('names, volume and the mouse of a computer', (t) async {
      debugDefaultTargetPlatformOverride = TargetPlatform.linux;
      final full = <bool>[];
      Engine.fullScreen = (on) async => full.add(on);
      addTearDown(() => Engine.fullScreen = null);
      await app(t, PlayerScreen(film()), size: computer);
      final m = await t.createGesture(kind: PointerDeviceKind.mouse);
      await m.addPointer(location: const Offset(700, 200));
      Future<void> over(Offset to) async { await m.moveTo(to); await settle(t, 7); }
      Finder named(String s) => find.byWidgetPredicate((w) => w is Text && w.data == s);
      for (final n in ['Subtitles', 'Settings', 'Version']) { await over(t.getCenter(label(n))); expect(named(n), findsOneWidget, reason: n); }
      for (final n in ['Pause', 'Back 10 seconds', 'Forward 10 seconds', 'Back', 'Full screen']) { await over(t.getCenter(label(n))); expect(named(n), findsNothing, reason: n); }
      // The volume opens above its icon and stays while the pointer is on it.
      await over(t.getCenter(label('Audio')));
      final line = t.getRect(label('Volume'));
      expect(line.bottom, lessThan(t.getRect(label('Audio')).top + 1));
      await over(line.center);
      await m.down(line.center); await m.up(); await settle(t, 2);
      expect(deck.engine!.volume, closeTo(.5, .03));
      await over(const Offset(700, 200));
      expect(label('Volume'), findsNothing);
      // The time under the pointer.
      final p = t.getRect(label('Position'));
      await over(p.center);
      expect(find.text('1:14:30'), findsOneWidget);
      // The wheel, a click, a double click.
      await t.sendEventToBinding(const PointerScrollEvent(position: Offset(700, 200), scrollDelta: Offset(0, -20))); await t.pump();
      expect(deck.engine!.volume, closeTo(.55, .03));
      await over(const Offset(1000, 200));
      await m.down(const Offset(1000, 200)); await m.up(); await t.pump(const Duration(milliseconds: 400));
      expect((deck.engine!.playing, full.length), (false, 0));
      for (var i = 0; i < 2; i++) { await m.down(const Offset(1000, 200)); await m.up(); await t.pump(const Duration(milliseconds: 60)); }
      expect((deck.engine!.playing, full.join()), (false, 'true'));
      await settle(t, 12);
      debugDefaultTargetPlatformOverride = null;
    });

    testWidgets('subtitles from a file, and how they look', (t) async {
      final l = await app(t, PlayerScreen(film()));
      PlayerScreen.pickFile = () async => ('mine.srt', '1\n00:00:00,000 --> 02:00:00,000\nFrom my own file\n'.codeUnits);
      await t.tap(label('Subtitles')); await settle(t);
      await t.tap(find.text('From a file')); await settle(t);
      expect((deck.engine!.subtitle!.name, find.text('From my own file').evaluate().length), ('mine.srt', 1));
      await t.tap(label('Subtitles')); await settle(t);
      final more = label('Size, more');
      await reach(t, more); await t.tap(more); await settle(t);
      expect((Engine.look.value.size, l.choice('subtitles', '')), ('Large', 'Large'));
      final later = label('Timing, more');
      await reach(t, later); await t.tap(later); await t.tap(later); await settle(t);
      expect((deck.engine!.subtitleDelay.inMilliseconds, find.text('+0.2 s').evaluate().length), (200, 1));
      await t.binding.handlePopRoute(); await settle(t);
      PlayerScreen.pickFile = () async => ('bad.srt', 'nothing'.codeUnits);
      await t.tap(label('Subtitles')); await settle(t);
      await t.tap(find.text('From a file')); await settle(t);
      expect(find.text('There are no subtitles in this file.'), findsOneWidget);
      await t.pump(const Duration(seconds: 5));
    });

    testWidgets('back goes up one page of the panel, then closes it, then leaves', (t) async {
      await app(t, PlayerScreen(film()));
      await t.tap(label('Settings')); await settle(t);
      await reach(t, find.text('Speed')); await t.tap(find.text('Speed')); await settle(t);
      await t.tap(find.text('1.5×')); await settle(t);
      expect(deck.engine!.speed, 1.5);
      await t.binding.handlePopRoute(); await settle(t);
      await reach(t, find.text('Picture shape'));
      await t.binding.handlePopRoute(); await settle(t);
      expect(find.text('Picture shape'), findsNothing);
      expect(find.byType(PlayerScreen), findsOneWidget);
    });

    testWidgets('a story that comes late moves nothing', (t) async {
      final m = Demo.films[2], bare = Item(id: m.id, kind: m.kind, name: m.name, poster: m.poster), l = Late();
      await app(t, PlayerScreen(Playing('http://x', title: m.name, item: bare)), size: computer, lib: l);
      final was = t.getRect(find.text('Metropolis')), play = t.getRect(label('Pause'));
      expect(find.text(m.plot), findsNothing);
      l.come.complete(); await settle(t);
      expect((t.getRect(find.text('Metropolis')), t.getRect(label('Pause'))), (was, play));
      await t.tap(label('About')); await settle(t);
      expect(find.text(m.plot), findsOneWidget);
    });

    testWidgets('a connection lost at 95% counts as finished', (t) async {
      final l = await app(t, const Shell(start: 2));
      Navigator.of(t.element(find.byType(Shell))).push(PageRouteBuilder<void>(pageBuilder: (_, _, _) => PlayerScreen(film())));
      await settle(t);
      Fake.all.last.seek(deck.engine!.length * .95);
      Fake.all.last.fail('The connection was lost.');
      await settle(t);
      expect(find.text('Try again'), findsNothing);
      expect(find.byType(PlayerScreen), findsNothing);
      expect(l.seen.last.$2, l.seen.last.$3);
      expect(Fake.open_, 0);
    });

    testWidgets('a connection lost in the middle says so, and trying again keeps the place', (t) async {
      await app(t, PlayerScreen(film()));
      Fake.all.last.fail('The connection was lost.');
      await settle(t);
      expect(find.text('The connection was lost.'), findsOneWidget);
      expect(find.text('Try another version'), findsOneWidget);
      await t.tap(find.text('Try again'));
      await settle(t);
      expect(find.text('Try again'), findsNothing);
      expect(deck.playing!.from.inMinutes, 38);
      expect((Fake.log.length, Fake.most), (3, 1));
    });

    testWidgets('the place is told every ten seconds and on leaving', (t) async {
      final l = await app(t, const Shell(start: 2));
      Navigator.of(t.element(find.byType(Shell))).push(PageRouteBuilder<void>(pageBuilder: (_, _, _) => PlayerScreen(film())));
      await settle(t);
      expect(l.seen, isEmpty);
      await t.pump(const Duration(seconds: 10));
      expect(l.seen.length, 1);
      await t.pump(const Duration(seconds: 3));
      await t.binding.handlePopRoute();
      await settle(t);
      expect(Mini.one.playing, isNotNull);
      Mini.one.close(); await settle(t);
      expect(l.seen.length, greaterThan(1));
      expect(l.seen.last.$2.inSeconds, greaterThan(38 * 60 + 20));
      expect(Fake.open_, 0);
    });

    testWidgets('keys of a computer', (t) async {
      debugDefaultTargetPlatformOverride = TargetPlatform.linux;
      final full = <bool>[];
      Engine.fullScreen = (on) async => full.add(on);
      addTearDown(() => Engine.fullScreen = null);
      await app(t, PlayerScreen(film()), size: computer);
      final e = deck.engine!, was = e.position;
      Future<void> key(LogicalKeyboardKey k) async { await t.sendKeyEvent(k); await t.pump(); }
      await key(LogicalKeyboardKey.space);
      expect(e.playing, isFalse);
      await key(LogicalKeyboardKey.arrowRight);
      expect((e.position - was).inSeconds, 10);
      await key(LogicalKeyboardKey.arrowDown);
      expect(e.volume, .95);
      await key(LogicalKeyboardKey.keyM);
      expect(e.volume, 0);
      await key(LogicalKeyboardKey.keyM);
      expect(e.volume, .95);
      await t.sendKeyEvent(LogicalKeyboardKey.digit5, character: '5'); await t.pump(const Duration(milliseconds: 400));
      expect(e.position.inMinutes, e.length.inMinutes ~/ 2);
      await t.sendKeyEvent(LogicalKeyboardKey.period, character: '>'); await t.pump();
      expect(e.speed, 1.25);
      await key(LogicalKeyboardKey.keyC);
      expect(e.subtitle?.name, 'English');
      await key(LogicalKeyboardKey.keyF);
      await key(LogicalKeyboardKey.escape);
      expect(full, [true, false]);
      expect(find.byType(PlayerScreen), findsOneWidget);
      await t.pump(const Duration(seconds: 1));
      debugDefaultTargetPlatformOverride = null;
    });

    testWidgets('phones turn, hide their bars, and get them back', (t) async {
      final calls = <String>[];
      t.binding.defaultBinaryMessenger.setMockMethodCallHandler(SystemChannels.platform, (c) async { if (c.method.contains('Orientations') || c.method.contains('UIMode')) calls.add('${c.method.split('.').last} ${c.arguments}'); return null; });
      await app(t, const Shell(start: 2), size: phone);
      Navigator.of(t.element(find.byType(Shell))).push(PageRouteBuilder<void>(pageBuilder: (_, _, _) => PlayerScreen(film())));
      await settle(t);
      // It opens upright above its page; the button fills the screen, and back leads to the page, then to the small picture.
      expect(calls.join(), allOf(contains('edgeToEdge'), isNot(contains('landscape'))));
      await t.tap(label('Full screen')); await settle(t);
      expect(calls.sublist(1).join(), allOf(contains('landscapeLeft'), contains('immersiveSticky')));
      await t.binding.handlePopRoute(); await settle(t);
      expect(find.byType(PlayerScreen), findsOneWidget);
      await t.binding.handlePopRoute(); await settle(t);
      expect((find.byType(PlayerScreen).evaluate().length, Mini.one.playing != null, deck.engine!.playing), (0, true, true));
      expect(calls.last, contains('setPreferredOrientations []'));
      await t.tap(label('Stop')); await settle(t);
      expect((Mini.one.playing, deck.playing, Fake.open_), (null, null, 0));
      await dark(t);
    });

    Future<Full> opened(WidgetTester t, {Playing? what}) async {
      final l = await app(t, const Shell(start: 2), size: phone);
      Navigator.of(t.element(find.byType(Shell))).push(PageRouteBuilder<void>(pageBuilder: (_, _, _) => PlayerScreen(what ?? film())));
      await settle(t);
      return l;
    }

    testWidgets('pulled down it goes on small, and a press makes it large again at the same place', (t) async {
      await opened(t);
      final engine = deck.engine;
      await t.flingFrom(const Offset(200, 120), const Offset(0, 260), 1500); await settle(t);
      expect((find.byType(PlayerScreen).evaluate().length, identical(deck.engine, engine), engine!.playing), (0, true, true));
      await t.tapAt(t.getTopLeft(label('Open Metropolis')) + const Offset(24, 24)); await settle(t);
      expect((find.byType(PlayerScreen).evaluate().length, identical(deck.engine, engine), Mini.one.playing, Fake.open_), (1, true, null, 1));
      await t.flingFrom(const Offset(200, 120), const Offset(0, 260), 1500); await settle(t);
      // Something else plays: the small one goes, and never two at once.
      unawaited(Go.play(t.element(find.byType(Shell)), item: Demo.films[0], ask: false)); await settle(t, 6);
      expect((Mini.one.playing, deck.playing?.item?.id, Fake.open_), (null, Demo.films[0].id, 1));
      await dark(t);
    });

    testWidgets('the small one keeps the place', (t) async {
      final l = await opened(t);
      await t.binding.handlePopRoute(); await settle(t);
      final n = l.seen.length;
      await t.pump(const Duration(seconds: 21)); await settle(t);
      expect(l.seen.length, greaterThan(n));
      await t.tap(label('Stop')); await settle(t);
      await dark(t);
    });

    testWidgets('taps in a row add up, and a long press goes twice as fast', (t) async {
      await opened(t);
      final was = deck.engine!.position;
      for (var i = 0; i < 3; i++) { await t.tapAt(const Offset(340, 90)); await t.pump(const Duration(milliseconds: 60)); }
      expect(find.text('20 seconds'), findsOneWidget);
      await settle(t, 6);
      expect((deck.engine!.position - was).inSeconds, inInclusiveRange(19, 22)); await t.pump(const Duration(seconds: 2));
      final g = await t.startGesture(const Offset(40, 110)); await t.pump(const Duration(milliseconds: 700));
      expect((deck.engine!.speed, find.text('2×').evaluate().length), (2, 1));
      await g.up(); await settle(t);
      expect(deck.engine!.speed, 1);
      await t.pumpWidget(const SizedBox()); await dark(t);
    });

    testWidgets('a channel has the same page and the same buttons', (t) async {
      await opened(t, what: Playing('', title: 'Pitch One', live: true, channel: Demo.all[2]));
      for (final n in ['Pause', 'Previous channel', 'Next channel', 'Subtitles', 'Settings', 'Full screen', 'Back']) { expect(label(n), findsOneWidget, reason: n); }
      expect(find.text('LIVE'), findsOneWidget);
      await t.binding.handlePopRoute(); await settle(t);
      if (Mini.one.playing != null) { await t.tap(label('Stop')); await settle(t); }
      await dark(t);
    });
  });
}
