import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart' hide Fake;
import 'package:lectusplay/bells.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/notices.dart';
import 'package:lectusplay/record.dart';

/// A system that keeps what it is given, as the real one does also while the app is closed.
class Kept extends Notices {
  Kept({this.quietly = true});
  final bool quietly;
  final kept = <int, Ring>{}, did = <String>[];
  int asked = 0;
  @override
  bool get rings => true;
  @override
  bool get quiet => quietly;
  @override
  Future<bool> allow() async { asked++; return allowed = true; }
  @override
  Future<Map<int, String>> waiting() async => {for (final r in kept.values) r.id: r.payload};
  @override
  Future<void> ring(Ring r) async { kept[r.id] = r; did.add('ring ${r.title} ${clock(r.at)}'); }
  @override
  Future<void> hush(int id) async { did.add('hush ${kept.remove(id)?.title}'); }
}

class House extends Demo {
  House() : super(at: DateTime(2026, 12, 28, 20, 0));
  Duration passed = Duration.zero;
  List<Programme>? says;
  @override
  DateTime get now => super.now.add(passed);
  @override
  Future<List<Programme>> guide(Channel channel) async => says ?? await super.guide(channel);
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  const pitch = Channel(id: 'c3', name: 'Pitch One');
  final at = DateTime(2026, 12, 28, 21, 15);
  Programme match([DateTime? t]) => Programme('Lakeside v Eastferry', t ?? at, (t ?? at).add(const Duration(hours: 2)));

  test('the sides of a match', () {
    expect(sidesOf('Lakeside v Eastferry'), ('Lakeside', 'Eastferry'));
    expect(sidesOf('Cup, quarter-final: Harbour City vs. Northgate'), ('Harbour City', 'Northgate'));
    expect(sidesOf('The Far Tide'), isNull);
    final m = bellOf(Plan(id: 4, record: false, channel: pitch, title: 'Lakeside v Eastferry', start: at, stop: at));
    expect([m['one'], m['two'], m['channel'], m['on'], m['from']], ['LA', 'EA', 'c3', 'Pitch One', at.millisecondsSinceEpoch]);
    expect(m['oneColor'], matches(RegExp(r'^#[0-9a-f]{6}$')));
    expect(bellOf(Plan(id: 4, record: false, channel: pitch, title: 'News', start: at, stop: at)).keys, ['id', 'title', 'channel', 'on', 'from']);
  });

  test('ten minutes ahead, once, and taken back', () async {
    final lib = House(), plans = Plans(lib: lib), n = Kept(), b = Bells(lib, plans, notices: n);
    plans.remind(pitch, match(), true);
    await b.sync();
    expect(n.asked, 1, reason: 'the system asks when the first reminder is set, not at the start');
    expect(n.did, ['ring Lakeside v Eastferry 21:05']);
    expect(n.kept.values.single.words, 'At 21:15 on Pitch One');
    await b.sync();
    expect(n.did, hasLength(1), reason: 'nothing changed');
    plans.remind(pitch, match(), false);
    await b.sync();
    expect(n.kept, isEmpty);
    plans.dispose();
  });

  test('who was told before is not told again as it begins', () async {
    final lib = House(), plans = Plans(lib: lib), n = Kept(), b = Bells(lib, plans, notices: n);
    plans.remind(pitch, match(), true);
    await b.sync();
    n.kept.clear(); // it was shown
    lib.passed = const Duration(hours: 1, minutes: 6);
    await b.sync();
    expect(n.kept, isEmpty);
    // The same after the app was closed.
    final again = Plan.from(jsonDecode(jsonEncode(plans.all.single)) as Map<String, dynamic>), other = Plans(lib: lib)..all.add(again);
    await Bells(lib, other, notices: n).sync();
    expect(n.kept, isEmpty);
    plans.dispose(); other.dispose();
  });

  test('a late reminder comes as it begins; recordings have none', () async {
    final lib = House()..passed = const Duration(hours: 1, minutes: 10), plans = Plans(lib: lib), n = Kept();
    plans.remind(pitch, match(), true);
    plans.all.add(Plan(id: 9, record: true, channel: pitch, title: 'Recorded', start: at.add(const Duration(hours: 1)), stop: at.add(const Duration(hours: 2))));
    await Bells(lib, plans, notices: n).sync();
    expect(n.did, ['ring Lakeside v Eastferry 21:15']);
    plans.dispose();
  });

  test('it moves with the guide', () async {
    final lib = House(), plans = Plans(lib: lib), n = Kept(), b = Bells(lib, plans, notices: n);
    plans.remind(pitch, match(), true);
    await b.sync();
    lib.says = [match(at.add(const Duration(minutes: 45)))];
    await b.move();
    await b.sync();
    expect(plans.all.single.start, DateTime(2026, 12, 28, 22));
    expect(n.did, ['ring Lakeside v Eastferry 21:05', 'hush Lakeside v Eastferry', 'ring Lakeside v Eastferry 21:50']);
    expect(n.kept, hasLength(1));
    // Somebody set the new one already.
    plans.remind(pitch, match(), true);
    await b.move();
    expect(plans.all, hasLength(1));
    plans.dispose();
  });

  test('Android shows nothing over the open app', () async {
    final lib = House(), plans = Plans(lib: lib), n = Kept(quietly: false), b = Bells(lib, plans, notices: n);
    plans.remind(pitch, match(), true);
    await b.sync();
    expect(n.kept, hasLength(1));
    lib.passed = const Duration(hours: 1, minutes: 4, seconds: 45);
    await b.sync();
    expect(n.kept, isEmpty);
    b.front = false; // the phone was locked in that moment
    await b.sync();
    expect(n.kept, hasLength(1));
    b.dispose(); plans.dispose();
  });

  test('pressing one shows it in the app, also when that started the app', () {
    final n = Kept(), got = <String>[], p = Plan(id: 4, record: false, channel: pitch, title: 'Lakeside v Eastferry', start: at, stop: at);
    n.rung('bell ${jsonEncode(bellOf(p))}');
    n.bells(got.add);
    final back = Bells.planOf(got.single)!;
    expect([back.title, back.start, back.channel.id, back.channel.name], ['Lakeside v Eastferry', at, 'c3', 'Pitch One']);
    expect(Bells.planOf('a1b2'), isNull);
    expect(Bells.planOf('bell {'), isNull);
  });

  test('an older list of reminders is still read', () async {
    final d = Directory.systemTemp.createTempSync(), f = File('${d.path}/r.json')..writeAsStringSync(jsonEncode([
      {'id': 1, 'record': false, 'title': 'A v B', 'start': at.millisecondsSinceEpoch, 'stop': at.millisecondsSinceEpoch + 1, 'state': 'wait', 'file': '', 'bytes': 0, 'note': '', 'channel': 'c3', 'name': 'Pitch One'}]));
    final p = Plans(lib: House(), file: f);
    await p.read();
    expect(p.all.single.rings, 0);
    await p.settled();
    p.dispose(); d.deleteSync(recursive: true);
  });
}
