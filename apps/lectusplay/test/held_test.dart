import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/main.dart';
import 'package:lectusplay/screens/rows.dart';

import 'look.dart';

/// What comes in late does not move what one looks at, not even for one picture.
void main() {
  late StateSetter change;
  var rows = <(String, double)>[];
  Future<void> open(WidgetTester t, List<(String, double)> first) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.linux;
    t.view.physicalSize = computer; t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    rows = first;
    await t.pumpWidget(LectusPlay(library: Demo(at: DateTime(2026, 12, 28, 20, 59)), home: Scaffold(body: StatefulBuilder(builder: (_, set) {
      change = set;
      return Strands([for (final (name, high) in rows) Strand.block(name, id: name, block: (_) => SizedBox(height: high))], left: 20, right: 20, gap: 10, between: 20, above: const SizedBox(height: 600));
    }))));
    await t.pump(const Duration(milliseconds: 300));
  }
  double y(WidgetTester t, String name) => t.getTopLeft(find.text(name)).dy;
  ScrollPosition at(WidgetTester t) => t.state<ScrollableState>(find.byType(Scrollable).first).position;
  void end() => debugDefaultTargetPlatformOverride = null;
  const some = [('one', 300.0), ('two', 300.0), ('three', 300.0), ('four', 300.0), ('five', 1200.0)];

  for (final (what, late) in const [('one row', [('new', 260.0)]), ('many rows', [('a', 700.0), ('b', 900.0), ('c', 800.0), ('d', 500.0)])]) {
    testWidgets('$what above', (t) async {
      await open(t, some);
      at(t).jumpTo(1300); await t.pump();
      final was = y(t, 'three');
      change(() => rows = [some[0], ...late, ...some.skip(1)]);
      await t.pump(); // the very next picture
      expect(y(t, 'three'), closeTo(was, 1));
      await t.pump(const Duration(milliseconds: 500));
      expect(y(t, 'three'), closeTo(was, 1));
      // And everything above is there.
      at(t).jumpTo(0); await t.pump();
      expect(y(t, 'one'), closeTo(600, 40));
      end();
    });
  }
  testWidgets('a row above that grows, or goes', (t) async {
    await open(t, some);
    at(t).jumpTo(1300); await t.pump();
    final was = y(t, 'three');
    change(() => rows = [('one', 520), ...some.skip(1)]); await t.pump();
    expect(y(t, 'three'), closeTo(was, 1));
    change(() => rows = some.sublist(1)); await t.pump();
    expect(y(t, 'three'), closeTo(was, 1));
    end();
  });
  testWidgets('at the top the page stays at the top', (t) async {
    await open(t, some);
    change(() => rows = [('new', 260), ...some]); await t.pump();
    expect(at(t).pixels, 0);
    expect(y(t, 'new'), closeTo(600, 40));
    end();
  });
}
