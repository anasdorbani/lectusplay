import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart' hide Fake;
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/record.dart';
import 'package:lectusplay/tv_link.dart';
import 'package:lectusplay/watch.dart';

void main() {
  final t = TestWidgetsFlutterBinding.ensureInitialized(), m = t.defaultBinaryMessenger;
  final sent = <MethodCall>[];
  late Demo lib;
  late Plans plans;
  late FakeTv tv;
  Wrist? w;
  final opened = <String>[];
  Wrist make({bool front = true}) => w = Wrist(lib, plans, tv: tv, every: const Duration(days: 1), front: () => front, open: ({item, episode, channel}) async => opened.add(channel?.name ?? item!.name));
  Map<String, dynamic> last() => jsonDecode(sent.lastWhere((c) => c.method == 'state').arguments as String) as Map<String, dynamic>;
  Map<String, dynamic>? link() => (sent.lastWhere((c) => c.method == 'link').arguments as Map?)?.cast<String, dynamic>();
  Future<Map<String, dynamic>> ask(Map<String, Object> what) async {
    final r = await m.handlePlatformMessage('lectusplay/watch', const StandardMethodCodec().encodeMethodCall(MethodCall('do', jsonEncode(what))), null);
    return jsonDecode(const StandardMethodCodec().decodeEnvelope(r!) as String) as Map<String, dynamic>;
  }
  Map<String, dynamic>? chosen(Map<String, dynamic> s) => (s['devices'] as List).cast<Map<String, dynamic>>().where((d) => d['chosen'] == true).singleOrNull;

  void done() { w?.dispose(); w = null; deck.close(); plans.dispose(); }
  // Everything ends inside the test: no clock may be left running.
  void check(String what, Future<void> Function(WidgetTester t) body) => testWidgets(what, (t) async { try { await body(t); } finally { done(); } await t.pump(const Duration(seconds: 1)); });

  setUp(() async {
    sent.clear(); opened.clear();
    lib = Demo(at: DateTime(2026, 12, 28, 20, 59));
    plans = Plans(lib: lib);
    tv = FakeTv(state: {'page': 'Player', 'now': {'title': 'Northlight', 'sub': '', 'live': false, 'paused': false, 'pos': 2400, 'len': 5280}});
    m.setMockMethodCallHandler(Wrist.channel, (c) async { sent.add(c); return null; });
  });
  tearDown(() { m.setMockMethodCallHandler(Wrist.channel, null); });

  check('the state is as docs/watch.md says', (t) async {
    final c = (await lib.channels(group: 'Favourites')).first;
    plans.remind(c, Programme('Lakeside v Eastferry', DateTime(2026, 12, 28, 22), DateTime(2026, 12, 29)), true);
    make().begin();
    await t.pump(const Duration(seconds: 2));
    final s = last();
    expect([s['v'], s['ready']], [1, true]);
    expect(chosen(s)!['id'], 'phone');
    final on = (s['on'] as List).cast<Map<String, dynamic>>();
    expect(on.length, inInclusiveRange(1, 20));
    expect(on.first['id'], c.id);
    final shows = (on.first['shows'] as List).cast<Map<String, dynamic>>(), now = lib.now.millisecondsSinceEpoch;
    expect(shows.first['from'], lessThanOrEqualTo(now));
    expect(shows.every((p) => (p['to'] as int) > now && (p['from'] as int) < now + const Duration(hours: 12).inMilliseconds), isTrue);
    final b = (s['bells'] as List).single as Map<String, dynamic>;
    expect([b['title'], b['one'], b['two'], b['channel']], ['Lakeside v Eastferry', 'LA', 'EA', c.id]);
    expect(s.containsKey('now'), isFalse);
    expect(jsonEncode(s).length, lessThan(60000), reason: 'a message to a watch takes 65 KB');
  });

  check('the way to the TV goes to the safe of the phone, and is forgotten again', (t) async {
    make().begin();
    await tv.connect('192.168.1.20', '1234');
    await t.pump(const Duration(seconds: 2));
    expect(link(), {'host': '192.168.1.20', 'port': 8090, 'pass': 'p', 'name': 'Your TV'});
    final s = last();
    expect(chosen(s), {'id': 'tv', 'name': 'Your TV', 'kind': 'tv', 'sub': 'Northlight', 'there': true, 'chosen': true});
    expect([s['now']['title'], s['now']['at'], s['now']['length']], ['Northlight', 2400, 5280]);
    expect(sent.where((c) => c.method == 'state').every((c) => !'${c.arguments}'.contains('192.168')), isTrue, reason: 'neither address nor pass go to the watch');
    final n = sent.where((c) => c.method == 'link').length;
    await tv.look();
    await t.pump(const Duration(seconds: 2));
    expect(sent.where((c) => c.method == 'link').length, n, reason: 'only when it is another one');
    tv.forget();
    await t.pump(const Duration(seconds: 2));
    expect(sent.lastWhere((c) => c.method == 'link').arguments, isNull);
    expect(chosen(last())!['id'], 'phone');
  });

  check('a start of the app takes nothing away', (t) async {
    lib..choose('watchTv', 'yes')..choose('watchOn', 'tv');
    make().begin();
    await t.pump(const Duration(seconds: 2));
    expect(sent.where((c) => c.method == 'link'), isEmpty);
    expect(chosen(last())!['id'], 'tv');
    Wrist.one = w;
    expect(Wrist.keeps(lib), isTrue);
    w!.forget();
    await t.pump(const Duration(seconds: 2));
    expect(sent.lastWhere((c) => c.method == 'link').arguments, isNull);
    expect(Wrist.keeps(lib), isFalse);
    Wrist.one = null;
  });

  check('a live channel: the programme is the large one', (t) async {
    final c = (await lib.channels(group: 'Favourites')).first, p = (await lib.guide(c)).firstWhere((p) => p.on(lib.now));
    tv.state = {'now': {'title': c.name, 'sub': '${p.name}, until ${clock(p.end)}', 'live': true, 'paused': false, 'pos': 9, 'len': 0}};
    make().begin();
    await tv.connect('192.168.1.20', '1234');
    await t.pump(const Duration(seconds: 2));
    final n = last()['now'] as Map;
    expect([n['title'], n['sub'], n['live']], [p.name, c.name, true]);
    expect([n['at'], n['length']], [lib.now.difference(p.start).inSeconds, p.end.difference(p.start).inSeconds]);
  });

  check('at most once a second, and nothing when nothing is new', (t) async {
    make().begin();
    await t.pump(const Duration(seconds: 2));
    final n = sent.length;
    lib.stirred();
    await t.pump(const Duration(seconds: 2));
    expect(sent.length, n);
  });

  check('the phone itself', (t) async {
    make().begin();
    expect((await ask({'do': 'pause'}))['said'], 'Nothing is playing.');
    final engine = StillEngine();
    Engine.make = () => engine;
    deck.play(Playing('http://127.0.0.1/a.mp4', title: 'Northlight'));
    await t.pump(const Duration(seconds: 1));
    final was = engine.playing, r = await t.runAsync(() => ask({'do': 'pause'}));
    expect(r!['ok'], isTrue);
    expect(engine.playing, !was);
    expect(((r['state'] as Map)['now'] as Map)['title'], 'Northlight');
  });

  check('a channel on the phone, only when somebody looks at it', (t) async {
    final c = (await lib.channels(group: 'Favourites')).first;
    make(front: false).begin();
    await t.pump(const Duration(seconds: 2));
    expect((await ask({'do': 'watch', 'id': c.id}))['ok'], isFalse);
    w!.dispose();
    make().begin();
    await t.pump(const Duration(seconds: 2));
    expect((await ask({'do': 'watch', 'id': c.id}))['ok'], isTrue);
    expect(opened, [c.name]);
    expect((await ask({'do': 'watch', 'id': 'gone'}))['ok'], isFalse);
  });

  check('another device, and nonsense', (t) async {
    lib.choose('watchTv', 'yes');
    make().begin();
    expect(chosen((await ask({'do': 'device', 'id': 'phone'}))['state'] as Map<String, dynamic>)!['id'], 'phone');
    expect(chosen((await ask({'do': 'device', 'id': 'tv'}))['state'] as Map<String, dynamic>)!['id'], 'tv');
    expect((await ask({'do': 'device', 'id': 'gone'}))['ok'], isFalse);
    expect((await ask({'do': 'louder'}))['said'], 'Connect your phone to the TV again.');
    expect((await ask({'what': 'x'}))['ok'], isFalse);
  });
}

extension on Demo { void stirred() => choose('nothing', '${DateTime.now().microsecondsSinceEpoch}'); }
