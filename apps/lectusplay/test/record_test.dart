@TestOn('linux')
@Timeout(Duration(seconds: 90))
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/services.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show ExternalLibrary;
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/live_data.dart';
import 'package:lectusplay/real.dart';
import 'package:lectusplay/record.dart';
import 'package:lectusplay/rust/frb_generated.dart';

import 'clean_up.dart';

// The recorder against the pretend service of tests/fake_tv.py, whose login "one" refuses a second connection.
late final int port;
String get good => 'http://127.0.0.1:$port';
Future<Map<String, dynamic>> tell(String path) async {
  final c = HttpClient();
  try { return jsonDecode(await (await (await c.getUrl(Uri.parse('$good/test/$path'))).close()).transform(utf8.decoder).join()) as Map<String, dynamic>; } finally { c.close(force: true); }
}
Future<int> refused() async => ((await tell('log'))['log'] as List).where((l) => '$l'.contains('REFUSED')).length;
Future<void> until(FutureOr<bool> Function() ok, [String what = '']) async {
  final end = DateTime.now().add(const Duration(seconds: 25));
  while (!await ok()) { if (DateTime.now().isAfter(end)) fail('waited too long: $what'); await Future<void>.delayed(const Duration(milliseconds: 20)); }
}

/// Really fetches what it is given, as a player does.
class Reader extends StillEngine {
  static final got = <String, int>{};
  HttpClient? _http;
  @override
  Future<void> open(String url, Duration from, {bool live = false, String poster = '', Duration about = Duration.zero, Map<String, String> headers = const {}}) async {
    await super.open(url, from, live: live, about: about);
    final h = _http = HttpClient();
    try { await for (final b in await (await h.getUrl(Uri.parse(url))).close()) { got[url] = (got[url] ?? 0) + b.length; } } catch (_) {}
  }
  @override
  Future<void> stop() async { _http?.close(force: true); await super.stop(); await Future<void>.delayed(const Duration(milliseconds: 150)); }
}

/// One channel at an address, and a clock that can be moved.
class One extends Demo implements LiveLibrary {
  String url = '';
  Duration late = Duration.zero;
  int asked = 0, most = 0;
  @override
  DateTime get now => DateTime.now().add(late);
  @override
  int screens(String id) => most;
  @override
  Future<List<LiveGroup>> smaller(String group) async => const [];
  @override
  Future<List<LiveGroup>> categories() async => const [];
  @override
  Future<List<Channel>> inside(LiveGroup group) async => const [];
  @override
  Future<List<Channel>> recent() async => const [];
  @override
  Future<Playing> open({Item? item, Episode? episode, Channel? channel, Version? version, bool fromStart = false}) async {
    if (plans.instead(channel?.id ?? item!.id, channel: channel) case final p?) return p;
    asked++;
    return Playing(url, title: '', live: channel != null, channel: channel, item: item);
  }
}

final _dirs = <Directory>[];
Directory folder() { final d = Directory.systemTemp.createTempSync('lectusplay-record'); _dirs.add(d); return d; }
const pitch = Channel(id: '1:0:a', name: 'Pitch One'), northline = Channel(id: '1:0:b', name: 'Northline');

/// The clocks in these packets.
List<int> clocks(Uint8List b) => [for (var p = 0; p + 188 <= b.length; p += 188) if (b[p] == 0x47 && b[p + 3] & 0x20 != 0 && b[p + 4] >= 7 && b[p + 5] & 0x10 != 0) b[p + 6] << 25 | b[p + 7] << 17 | b[p + 8] << 9 | b[p + 9] << 1 | b[p + 10] >> 7];
Uint8List packet(int clock) => Uint8List(188)..setAll(0, [0x47, 0, 0x20, 0x20, 183, 0x10, clock >> 25 & 255, clock >> 17 & 255, clock >> 9 & 255, clock >> 1 & 255, (clock & 1) << 7]);

Future<double> seconds(String file) async => double.parse('${(await Process.run('ffprobe', ['-v', 'error', '-show_entries', 'format=duration', '-of', 'csv=p=0', file])).stdout}'.trim());

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async {
    HttpOverrides.global = null;
    var d = Directory(Platform.environment['LECTUSPLAY_ROOT'] ?? Directory.current.path);
    while (!File('${d.path}/tests/fake_tv.py').existsSync()) { d = d.parent; }
    await RustLib.init(externalLibrary: ExternalLibrary.open(Platform.environment['LECTUSPLAY_BRIDGE'] ?? '${d.path}/apps/lectusplay/rust/target/release/liblectusplay_bridge.so'));
    final s = await ServerSocket.bind('127.0.0.1', 0); port = s.port; await s.close();
    final tv = await Process.start('python3', ['${d.path}/tests/fake_tv.py'], environment: {'PORT': '$port'});
    addTearDown(tv.kill);
    unawaited(tv.stderr.drain<void>());
    await tv.stdout.transform(utf8.decoder).firstWhere((l) => l.contains('ready'));
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger.setMockMethodCallHandler(const MethodChannel('x'), null);
  });
  setUp(() { deck = Deck(); Engine.make = Reader.new; Reader.got.clear(); });
  tearDown(() async { deck.close(); await deck.quiet(); plans.dispose(); plans = Plans(); });
  tearDownAll(() { for (final d in _dirs) { cleanUp(d); } });

  test('two connections become one file with one clock', () {
    final c = OneClock(), out = BytesBuilder();
    for (final start in [5000000, 100, 9000000]) {
      c.join();
      final all = [for (var i = 0; i < 12; i++) ...packet(start + i * 3600)];
      for (var i = 0; i < all.length; i += 500) { out.add(c.add(all.sublist(i, (i + 500).clamp(0, all.length)))); }   // pieces of any size
    }
    final l = clocks(out.toBytes());
    expect(l.length, greaterThan(30));
    expect([for (var i = 1; i < l.length; i++) l[i] - l[i - 1]], everyElement(inInclusiveRange(1, 7200)));
    // Going on with a file that is there.
    final end = out.toBytes(), d = OneClock()..after(end)..join();
    expect(clocks(d.add([for (var i = 0; i < 4; i++) ...packet(777 + i * 3600)])).first, l.last + 3600);
    // Something else than a transport stream stays as it is.
    expect(OneClock().add(List.filled(600, 7)), List.filled(600, 7));
  });

  test('who watches the channel goes on watching it through the recording, with one connection', () async {
    final to = folder(), l = await Real.start(folder());
    await l.signIn(SignIn.xtream([good], 'one', 'x')).drain<void>();
    plans = Plans(lib: l, file: File('${folder().path}/recordings.json'), folder: to);
    final all = await l.channels(), c = all.firstWhere((c) => c.name == 'Harbour News'), other = all.firstWhere((c) => c.name == 'Northline');
    expect(l.screens(c.id), 1);
    final direct = await l.open(channel: c);
    deck.play(direct);
    await until(() => (Reader.got[direct.url] ?? 0) > 100000, 'the picture');
    unawaited(plans.record(c, Programme('Evening news: the end/start?', l.now.subtract(const Duration(minutes: 5)), l.now.add(const Duration(minutes: 5)))));
    await until(() => plans.recording(c) != null && plans.recording(c)!.bytes > 110000, 'the recording');
    final through = deck.playing!;
    expect([through.live, through.channel, through.url], [true, c, startsWith('http://127.0.0.1:')]);
    expect(through.url, isNot(contains('/live/')));
    await until(() => (Reader.got[through.url] ?? 0) > 110000, 'the picture through the recording');
    // Anything else would be one screen too many, and says so. The channel itself opens as the recording.
    await expectLater(l.open(channel: other), throwsA(isA<StateError>().having((e) => e.message, 'words', contains('Harbour News is being recorded'))));
    await expectLater(l.open(item: (await l.items(Kind.movie)).first), throwsStateError);
    expect((await l.open(channel: c)).url, through.url);
    // The line is cut: it goes on in the same file.
    final before = plans.recording(c)!.bytes;
    plans.running.single.cut();
    await until(() => plans.recording(c)!.bytes > before + 60000, 'going on');
    final p = plans.recording(c)!;
    await plans.cancel(p);
    await until(() => plans.recording(c) == null && deck.playing?.url == direct.url, 'the channel itself again');
    await until(() => (Reader.got[direct.url] ?? 0) > 100000, 'the picture');
    expect([p.state, p.note], ['done', '']);
    expect(p.file, matches(RegExp(r'/Evening news the end start , Harbour News, \d{4}-\d\d-\d\d \d\d\.\d\d\.ts$')));
    expect(await File(p.file).length(), p.bytes);
    expect(await seconds(p.file), inInclusiveRange(4, 40));
    expect(await refused(), 0);
    expect((await l.recent()).map((c) => c.name), ['Harbour News']);
    await plans.settled();
    final again = Plans(lib: l, file: plans.file, folder: to);
    await again.read();
    expect([again.all.single.title, again.all.single.state], [p.title, 'done']);
    await again.delete(again.all.single);
    expect(File(p.file).existsSync(), false);
    again.dispose();
  });

  test('a list of short files becomes one file', () async {
    final l = One()..url = '$good/hls/v.m3u8';
    plans = Plans(lib: l, folder: folder());
    unawaited(plans.record(pitch));
    await until(() => (plans.recording(pitch)?.bytes ?? 0) > 1500000, 'three pieces');
    final p = plans.recording(pitch)!;
    await plans.cancel(p);
    await until(() => !p.running);
    expect(await seconds(p.file), inInclusiveRange(6, 22));
    expect(p.title, 'Pitch One');
  });

  test('a channel without a picture, a full disk', () async {
    final l = One()..url = '$good/live/test/x/105.ts';
    plans = Plans(lib: l, folder: folder());
    unawaited(plans.record(pitch, Programme('Rowing', l.now, l.now.add(const Duration(hours: 1)))));
    await until(() => l.asked > 1, 'a second try');
    final p = plans.all.single;
    await plans.cancel(p);
    await until(() => !p.coming);
    expect([p.state, p.file, plans.folder!.listSync()], ['failed', '', isEmpty]);
    plans.dispose();
    plans = Plans(lib: l..url = '$good/live/test/x/101.ts', folder: folder(), free: (_) async => 1000);
    await plans.record(northline);
    expect([plans.all.single.state, plans.all.single.note], ['failed', 'The disk is full']);
  });

  test('later: a word before it needs the only screen, then it begins; what was missed says so', () async {
    final l = One()..url = '$good/live/test/x/101.ts', start = DateTime.now().add(const Duration(hours: 1)), rowing = Programme('Rowing', start, start.add(const Duration(hours: 1)));
    plans = Plans(lib: l, folder: folder());
    plans.remind(northline, rowing, true);
    await plans.record(pitch, rowing);
    expect([plans.reminded(northline, rowing), plans.planned(pitch, rowing), plans.planned(northline, rowing), plans.running], [true, true, false, isEmpty]);
    expect(plans.all.last.stop, rowing.end.add(Plans.extra));
    deck.play(Playing('$good/live/test/x/102.ts', title: 'Other', live: true, channel: const Channel(id: '1:0:c', name: 'Other')));
    l.late = const Duration(minutes: 59, seconds: 10);
    plans.look();
    expect(plans.word.value?.channel.name, 'Pitch One');
    plans.word.value = null;
    plans.look();
    expect(plans.word.value, null); // once
    l.late = const Duration(minutes: 60);
    plans.look();
    expect(plans.word.value?.channel.name, anyOf('Northline', 'Pitch One'));
    expect(plans.reminded(northline, rowing), false);
    await until(() => (plans.recording(pitch)?.bytes ?? 0) > 100000, 'the recording');
    expect(deck.playing, null); // it made room
    // One screen, so a second one can't be recorded at the same time; with two it can.
    await plans.record(northline);
    expect(plans.all.last.note, 'Another recording had your only screen');
    l.most = 2;
    unawaited(plans.record(northline));
    await until(() => (plans.recording(northline)?.bytes ?? 0) > 100000, 'the second');
    for (final p in [...plans.all]) { await plans.cancel(p); }
    final late = Programme('Sailing', l.now.add(const Duration(hours: 2)), l.now.add(const Duration(hours: 3)));
    await plans.record(pitch, late);
    l.late = const Duration(hours: 9);
    plans.look();
    expect([plans.all.last.state, plans.all.last.note], ['failed', 'LectusPlay was not open']);
  });

  test('live TV of the real library: smaller groups, categories, what was watched last', () async {
    final l = await Real.start(folder());
    await l.signIn(SignIn.xtream([good], 'clubs', 'x')).drain<void>();
    final s = await l.smaller('Sports'), all = await l.channels(group: 'Sports');
    expect(s.map((g) => g.name), contains('Harbour Sports'));
    expect(s.last.name, 'Other');
    expect(s.fold(0, (a, g) => a + g.count), all.length);
    final h = await l.inside(s.firstWhere((g) => g.name == 'Harbour Sports'));
    expect(h.length, s.firstWhere((g) => g.name == 'Harbour Sports').count);
    expect(h.first.name, contains('1'));
    final c = await l.categories();
    expect(c.length, greaterThan(4));
    expect((await l.inside(c.first)).length, c.first.count);
    expect(l.screens(all.first.id), 4);
    for (final i in [0, 1, 0]) { await l.open(channel: all[i]); }
    expect((await l.recent()).map((c) => c.id), [all[0].id, all[1].id]);
    expect((await l.guide((await l.channels()).firstWhere((c) => c.name == 'Harbour News'))).last.end.difference(DateTime.now()).inHours, greaterThan(40));
  });
}
