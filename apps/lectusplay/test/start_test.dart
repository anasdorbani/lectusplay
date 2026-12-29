import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/go.dart';
import 'package:lectusplay/main.dart';
import 'package:lectusplay/screens/player.dart';
import 'package:lectusplay/version.dart';

/// Nothing opens; [what] is why.
class Shut extends Demo {
  Object what = '';
  @override
  Future<Playing> open({Item? item, Episode? episode, Channel? channel, Version? version, bool fromStart = false}) async => throw what;
}

void main() {
  test('the version is the one in pubspec.yaml', () async {
    TestWidgetsFlutterBinding.ensureInitialized();
    await readVersion();
    expect(File('pubspec.yaml').readAsStringSync(), contains('version: $version+'));
    expect(version, matches(r'^\d+\.\d+\.\d+$'));
  });

  testWidgets('what cannot be opened says why, in one sentence', (t) async {
    final lib = Shut();
    late BuildContext here;
    await t.pumpWidget(LectusPlay(library: lib, home: Builder(builder: (c) { here = c; return const SizedBox.expand(); })));
    for (final (e, words) in [
      ('The service gives no address for it.', 'The service gives no address for it.'),
      (StateError('This title is no longer there.'), 'This title is no longer there.'),
      (const FormatException('at 12'), 'It could not be opened. Try again.'),
    ]) {
      lib.what = e;
      await Go.play(here, item: Demo.films.first);
      await t.pump(); await t.pump(const Duration(milliseconds: 300));
      expect(find.text(words), findsOneWidget); // and the one before is gone
      expect(find.byType(PlayerScreen), findsNothing);
    }
    await t.pump(const Duration(seconds: 4)); await t.pump(const Duration(milliseconds: 300)); await t.pump();
    expect(find.text('It could not be opened. Try again.'), findsNothing);
  });
}
