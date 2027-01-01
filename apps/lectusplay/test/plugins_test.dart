import 'package:flutter/widgets.dart' show Axis, Scrollable;
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/home_sync.dart';
import 'package:lectusplay/plug_rows.dart';
import 'package:lectusplay/screens/home.dart';
import 'package:lectusplay/screens/settings.dart';

import 'care_test.dart' show House, field, press, show, shut, tap;
import 'look.dart';

/// One whose library is asked by keys.
class Keyed extends House implements ByKey {
  Keyed({super.old, super.joined});
  final asked = <String>[];
  @override
  Future<List<Item>> byKeys(List<String> keys) async { asked.addAll(keys); return [for (final k in keys) ...Demo.films.where((f) => f.id == k.split(':').last)]; }
}

void main() {
  for (final (n, s) in const [('phone', phone), ('computer', computer)]) {
    Future<void> open(WidgetTester t) => tap(t, 'Plug-ins');
    testWidgets('one plug-in on $n', (t) async { await look(t, 'plug-one-$n', s, library: House(), home: const SettingsScreen(page: 'home'), then: () async { await open(t); await tap(t, 'Evening films'); }); await shut(t); });
    testWidgets('a paused one on $n', (t) async { await look(t, 'plug-paused-$n', s, library: House(), home: const SettingsScreen(page: 'home'), then: () async { await open(t); await tap(t, 'Lamps'); }); await shut(t); });
    testWidgets('a new one on $n', (t) async { await look(t, 'plug-new-$n', s, library: House(), home: const SettingsScreen(page: 'home'), then: () async { await open(t); await tap(t, 'Add a plug-in'); await tap(t, 'Ask it'); }); await shut(t); });
  }

  testWidgets('added, agreed, changed, removed', (t) async {
    final h = House();
    await show(t, const SettingsScreen(page: 'home'), h, size: computer);
    expect(find.text('The plug-in Lamps is paused'), findsOneWidget);
    await tap(t, find.text('Plug-ins')); await tap(t, 'Add a plug-in');
    h.home.wrong = const NoHome(code: 'plugin', words: 'It took longer than 5 seconds.');
    await t.enterText(field('Its address'), 'http://192.168.1.42:9000'); await tap(t, 'Ask it'); expect(find.text('It took longer than 5 seconds.'), findsOneWidget);
    await tap(t, 'Ask it'); expect(h.home.said.last, 'POST /v1/plugins {"url":"http://192.168.1.42:9000"}');
    // Only what it asks for, and no names unless somebody says so.
    expect([find.text('What may “Film notes” do?'), find.text('Know who it was')], everyElement(findsOneWidget)); expect(find.text('Hear what happens'), findsNothing);
    await tap(t, 'Put rows on Home'); await tap(t, 'Switch it on'); expect(h.home.said.last, 'PUT /v1/plugins/p3 {"may":["about"],"on":true}');
    expect(find.text('b7Qm2xVd9'), findsOneWidget); await tap(t, 'Done'); expect(find.text('b7Qm2xVd9'), findsNothing);
    // A paused one goes on again.
    await tap(t, 'Lamps'); await tap(t, 'Use it'); expect(h.home.said.last, 'PUT /v1/plugins/p2 {"on":true}'); await tap(t, 'Done');
    await tap(t, 'Evening films'); await tap(t, 'Know who it was'); expect(h.home.said.last, 'PUT /v1/plugins/p1 {"may":["events","people","rows"]}');
    await tap(t, 'Ask it again'); expect(find.text('It answers.'), findsOneWidget);
    await tap(t, 'New secret'); await tap(t, 'Make it'); expect(find.text('n4Tz8cKw1'), findsOneWidget); await tap(t, 'Done');
    await tap(t, 'Remove'); await tap(t, 'Remove'); expect(h.home.said.last, 'DELETE /v1/plugins/p1 {}'); expect(find.text('Evening films'), findsNothing);
    await tap(t, press('Back').last);
    await shut(t);
  });

  testWidgets('its rows on Home', (t) async {
    final h = Keyed(), ids = [for (final f in Demo.films.take(3)) f.id];
    Object? rows(Object? _) => {'rows': [{'id': 'p1-0', 'name': 'Short films tonight', 'from': 'Evening films', 'items': [for (final i in ids) {'id': i, 'kind': 1}]}, {'id': 'p1-1', 'name': 'Gone', 'from': 'x', 'items': [{'id': 'nothing', 'kind': 2}]}]};
    h.home.answers['GET /v1/rows'] = rows;
    final l = await t.runAsync(() => plugRows(h));
    expect([l!.single.name, l.single.from, l.single.items.length, h.asked.first, h.asked.last], ['Short films tonight', 'Evening films', 3, '77:1:${ids.first}', '77:2:nothing']);
    // An older Home, and none at all.
    expect([await t.runAsync(() => plugRows(Keyed(old: true))), await t.runAsync(() => plugRows(Keyed(joined: false)..home.answers['GET /v1/rows'] = rows))], [isEmpty, isEmpty]);
    await look(t, 'plug-rows-computer', computer, library: h, home: const HomeScreen(), then: () async {
      await t.scrollUntilVisible(find.text('Short films tonight'), 300, scrollable: find.byWidgetPredicate((w) => w is Scrollable && w.axis == Axis.vertical).first);
    });
    expect(find.text('Short films tonight'), findsOneWidget); expect(find.text('Gone'), findsNothing);
    await shut(t);
  });
}
