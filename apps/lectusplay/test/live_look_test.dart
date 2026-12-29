import 'package:flutter/gestures.dart' show kSecondaryButton;
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart' hide Fake;
import 'package:lectusplay/record.dart';
import 'package:lectusplay/screens/multi.dart';
import 'package:lectusplay/screens/recordings.dart';
import 'package:lectusplay/shell.dart';

import 'look.dart';
import 'watch_test.dart' show Fake, Full, label;

// Pictures of what live_wide_test.dart and record_test.dart try, apart: what they load must not have been asked for by an ordinary test before.
void main() {
  setUp(() { Fake.clear(); plans = Plans(); });
  testWidgets('a language in the search, Desk', (t) => look(t, 'DeskSearchFrench', computer, library: Full(), home: const Shell(start: 1), then: () async { await t.tap(label('French, 2 channels')); await t.pump(const Duration(milliseconds: 400)); await t.tap(label('Search channels and programmes')); await t.pump(const Duration(milliseconds: 400)); await t.enterText(find.byType(EditableText), 'a'); await t.pump(const Duration(milliseconds: 400)); }));
  Plan plan(int id, String title, int channel, String state, {bool record = true, int hour = 21, int bytes = 0, String note = '', int at = 0}) =>
    Plan(id: id, record: record, channel: Full().samples[channel], title: title, start: DateTime(2026, 12, 28, hour), stop: DateTime(2026, 12, 28, hour + 1), state: state, bytes: bytes, file: bytes > 0 ? '/x/$id.ts' : '', note: note, at: at);
  for (final (n, s) in [('Tab', tablet), ('Desk', computer), ('Small', const Size(1280, 720)), ('Large', const Size(1920, 1080))]) {
    Future<void> press(WidgetTester t, String name) async { await t.tap(label(name)); await t.pump(const Duration(milliseconds: 400)); }
    testWidgets('groups, $n', (t) => look(t, '${n}Groups', s, library: Full(), home: const Shell(start: 1), then: () async { await press(t, 'All channels, choose a group'); await press(t, 'Sports'); }));
    testWidgets('programmes, $n', (t) => look(t, '${n}Programmes', s, library: Full(), home: const Shell(start: 1), then: () async { await press(t, 'Guide'); await t.pump(const Duration(milliseconds: 400)); }));
    testWidgets('one channel in the time grid is chosen, $n', (t) => look(t, '${n}Later', s, library: Full(), home: const Shell(start: 1), then: () async { await press(t, 'Guide'); await t.sendKeyEvent(LogicalKeyboardKey.arrowRight); await t.pump(const Duration(milliseconds: 400)); }));
  }
  for (final (n, s) in [('Phone', phone), ('Tab', tablet), ('Upright', upright), ('Desk', computer)]) {
    testWidgets('options, $n', (t) => look(t, '${n}Options', s, library: Full(), home: const Shell(start: 1), then: () => s == phone || s == upright ? t.longPress(label(RegExp('^Northline, ')).first) : t.tap(label(RegExp('^Pitch One, (?!full)')).first, buttons: kSecondaryButton)));
    testWidgets('recordings, $n', (t) async {
      plans = Plans(lib: Full(), folder: null)..all.addAll([plan(1, 'Harbour City v Northgate', 2, 'now', bytes: 1200000000), plan(2, 'Evening news', 0, 'wait', hour: 22), plan(3, 'The General', 4, 'wait', record: false, hour: 22), plan(4, 'Rowing', 2, 'done', hour: 14, bytes: 3400000000, at: 1200), plan(5, 'Table tennis', 3, 'failed', hour: 12, note: 'LectusPlay was not open')]);
      await look(t, '${n}Recordings', s, library: Full(), home: const RecordingsScreen());
      plans = Plans();
    });
    testWidgets('no recordings, $n', (t) => look(t, '${n}NoRecordings', s, library: Full(), home: const RecordingsScreen()));
    testWidgets('several, $n', (t) => look(t, '${n}Several', s, library: Full(), home: MultiScreen(Full().samples[2])));
    testWidgets('card, $n', (t) async {
      await look(t, '${n}Card', s, library: Full(), home: const Shell(start: 1), then: () async => plans.word.value = plan(3, 'The General', 4, 'wait', record: false));
      plans.word.value = null;
      await t.pump(const Duration(seconds: 1));
    });
  }
}
