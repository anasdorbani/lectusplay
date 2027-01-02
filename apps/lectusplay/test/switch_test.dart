import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart' hide Fake;
import 'package:lectusplay/data.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/live_data.dart';
import 'package:lectusplay/record.dart';
import 'package:lectusplay/screens/live_guide.dart';
import 'package:lectusplay/screens/matches.dart';
import 'package:lectusplay/shell.dart';

import 'look.dart';
import 'watch_test.dart' show Fake, Full, label, settle;

/// Two services with channels, groups and matches of their own; the first one is on.
class Two extends Full {
  Two({this.sport = true});
  /// The second one has matches too.
  final bool sport;
  static const first = [Channel(id: '1:1', name: 'Harbour News', number: 1, group: 'News'), Channel(id: '1:2', name: 'Pitch One', number: 2, group: 'Sports')];
  static const second = [Channel(id: '2:1', name: 'Valley News', number: 1, group: 'News'), Channel(id: '2:2', name: 'Arena Nine', number: 2, group: 'Arena')];
  int get here => services.firstWhere((s) => s.on).id;
  @override
  List<Channel> get samples => here == 1 ? first : second;
  @override
  List<Channel> get onNow => samples;
  @override
  List<String> groups(String section) => section == 'live' ? ['Favourites', 'All channels', for (final c in samples) c.group] : super.groups(section);
  @override
  Future<List<Channel>> channels({String? group}) async => [for (final c in samples) if (group == null || group == 'All channels' || c.group == group) c];
  @override
  Future<List<Game>> matches() async => here == 2 && !sport ? const [] : [Game(here == 1 ? 'Harbour City' : 'Redmoor', here == 1 ? 'Northgate' : 'Calder', sport: 'Football', start: now.subtract(const Duration(minutes: 20)), stop: now.add(const Duration(hours: 1)),
    on: [Airing(samples[1], Programme('Football', now.subtract(const Duration(minutes: 20)), now.add(const Duration(hours: 1))))])];
  void change() { use(2, true); use(1, false); }
}

Iterable<String> names(WidgetTester t) => t.widgetList<ChannelRow>(find.byType(ChannelRow)).map((r) => r.channel.name);
Future<void> tab(WidgetTester t, String name) async { await t.tap(label(name).first); await settle(t, 6); }

void main() {
  setUp(() { Fake.clear(); plans = Plans(); });
  tearDown(() => plans = Plans());

  testWidgets('the channels of the other service are there at once', (t) async {
    final lib = Two();
    await look(t, 'SwitchLive', phone, library: lib, home: const Shell(start: 1));
    expect(names(t), ['Harbour News', 'Pitch One']);
    expect(deck.playing?.channel?.id, '1:1');
    lib.change();
    await settle(t, 6);
    expect(names(t), ['Valley News', 'Arena Nine']);
    expect(deck.playing?.channel?.id, '2:1', reason: 'nothing plays from a service that is switched off');
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('also when Live TV was left open behind another page', (t) async {
    final lib = Two();
    await look(t, 'SwitchBehind', phone, library: lib, home: const Shell(start: 1));
    await tab(t, 'Movies');
    lib.change();
    await settle(t, 6);
    expect(deck.playing, isNull, reason: 'no sound from behind');
    await tab(t, 'Live');
    expect(names(t), ['Valley News', 'Arena Nine']);
    expect(deck.playing?.channel?.id, '2:1');
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('a group that only the other one had gives way to all channels', (t) async {
    final lib = Two();
    await look(t, 'SwitchGroup', computer, library: lib, home: const Shell(start: 1), then: () async {
      await t.tap(label('All channels, choose a group')); await settle(t, 4);
      await t.tap(label(RegExp('^Sports')).first); await settle(t, 4);
    });
    expect(label('Sports, choose a group'), findsOneWidget);
    lib.change();
    await settle(t, 6);
    expect(label('All channels, choose a group'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('live events are those of the other service', (t) async {
    final lib = Two()..choose('livefirst', 'true');
    await look(t, 'SwitchEvents', phone, library: lib, home: const Shell(start: 1));
    expect(label(RegExp('^Harbour City v Northgate')), findsWidgets);
    lib.change();
    await settle(t, 6);
    expect(label(RegExp('^Redmoor v Calder')), findsWidgets);
    expect(label(RegExp('^Harbour City v Northgate')), findsNothing);
    await t.pumpWidget(const SizedBox());
    plans.dispose();
  });

  testWidgets('without events there, its channels', (t) async {
    final lib = Two(sport: false)..choose('livefirst', 'true');
    await look(t, 'SwitchNone', phone, library: lib, home: const Shell(start: 1));
    expect(find.byType(MatchesScreen), findsOneWidget);
    lib.change();
    await settle(t, 8);
    expect(find.byType(MatchesScreen), findsNothing);
    expect(names(t), ['Valley News', 'Arena Nine']);
    await t.pumpWidget(const SizedBox());
    plans.dispose();
  });
}
