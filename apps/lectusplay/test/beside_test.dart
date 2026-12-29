import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/engines/steady.dart';

import 'clean_up.dart';

/// A player without a player: only what [Steady] does by itself, with one track of words in the file.
class Dry extends Steady {
  Dry({this.inside = const [], this.marks = const []});
  final List<Track> inside;
  final List<Chapter> marks;
  void starts() => pictured();
  @override
  Future<void> load(Duration from) async {}
  @override
  Future<void> unload() async {}
  @override
  void run(bool on) {}
  @override
  void jump(Duration to) {}
  @override
  void loudness(double v) {}
  @override
  void pace(double v) {}
  @override
  List<Track> get sounds => const [];
  @override
  List<Track> get subtitles => [...inside, ...added];
  @override
  Track? get sound => null;
  @override
  Track? get subtitle => addedNow;
  @override
  void chooseSound(Track track) {}
  @override
  void chooseSubtitle(Track? track) => choseAdded(track);
  @override
  List<Chapter> get chapters => chaptersOr(marks);
  @override
  Size? get size => null;
  @override
  double get frames => 0;
  @override
  String get pictureCodec => '';
  @override
  String get soundCodec => '';
  @override
  int get bits => 0;
  @override
  Widget view({BoxFit? fit}) => addedWords();
}

const words = '1\n00:00:00,000 --> 00:59:00,000\nBonjour\n';
Future<void> until(bool Function() ok) async { for (var i = 0; i < 200 && !ok(); i++) { await Future<void>.delayed(const Duration(milliseconds: 20)); } expect(ok(), true); }

void main() {
  tearDown(() => Steady.subtitleLanguage = '');

  testWidgets('a file beside the film is read when it is chosen, and said', (t) async {
    final dir = Directory.systemTemp.createTempSync('beside'), f = File('${dir.path}/a.fr.srt')..writeAsStringSync(words), e = Dry(inside: const [Track('1', 'English')]);
    addTearDown(() => cleanUp(dir));
    e.beside(Extras(subtitles: [BesideOf(f.path, language: 'fr'), const BesideOf('/nowhere/b.srt', language: 'de', name: 'Signs')], chapters: const [(0, 'Start'), (60000, 'The chase')]), const {});
    await t.runAsync(() => e.open('http://127.0.0.1/a.mkv', Duration.zero));
    e.starts();
    expect([for (final s in e.subtitles) s.name], ['English', 'French', 'German, Signs']);
    expect([for (final c in e.chapters) c.name], ['Start', 'The chase']);
    e.chooseSubtitle(e.subtitles[1]);
    await t.pumpWidget(Directionality(textDirection: TextDirection.ltr, child: ListenableBuilder(listenable: e, builder: (_, _) => e.view())));
    for (var i = 0; i < 20 && find.text('Bonjour').evaluate().isEmpty; i++) { await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 20))); await t.pump(const Duration(milliseconds: 60)); }
    expect(find.text('Bonjour'), findsOneWidget);
    expect((e.subtitle!.name, Steady.subtitleLanguage), ('French', 'fr'));
    // One that can't be read is off again.
    e.chooseSubtitle(e.subtitles[2]);
    for (var i = 0; i < 20 && e.subtitle != null; i++) { await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 20))); await t.pump(); }
    expect(e.subtitle, isNull);
    // The chapters of the file itself come first.
    expect(Dry(marks: const [Chapter(Duration.zero, 'Own')]).chapters.single.name, 'Own');
    await t.pumpWidget(const SizedBox());
    await t.runAsync(e.stop); e.dispose(); await t.pump(const Duration(seconds: 1));
  });

  test('the language chosen last is taken, and the key goes to its own server only', () async {
    HttpOverrides.global = null; // the tests of widgets answer everything with 400
    final own = await HttpServer.bind('127.0.0.1', 0), strange = await HttpServer.bind('127.0.0.1', 0), keys = <String, String?>{};
    for (final (n, s) in [('own', own), ('strange', strange)]) { s.listen((q) { keys[n] = q.headers.value('Authorization'); q.response..write(words)..close(); }); }
    final e = Dry()..beside(Extras(subtitles: [BesideOf('http://127.0.0.1:${strange.port}/a', language: 'de'), BesideOf('http://127.0.0.1:${own.port}/b', language: 'fre')]), const {'Authorization': 'secret'});
    Steady.subtitleLanguage = 'fr';
    await e.open('http://127.0.0.1:${own.port}/a.mkv', Duration.zero);
    e.starts();
    await until(() => keys.containsKey('own'));
    expect(e.subtitle!.name, 'French');
    e.chooseSubtitle(e.subtitles.first);
    await until(() => keys.containsKey('strange'));
    expect(keys, {'own': 'secret', 'strange': null});
    // The next film has none of them.
    e.beside(null, const {});
    expect([e.subtitles, e.subtitle, e.chapters], [isEmpty, isNull, isEmpty]);
    await e.stop(); e.dispose(); await own.close(force: true); await strange.close(force: true);
  });
}
