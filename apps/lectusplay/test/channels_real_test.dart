@TestOn('linux')
@Timeout(Duration(seconds: 90))
library;

import 'dart:convert';
import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show ExternalLibrary;
import 'package:flutter_test/flutter_test.dart';
import 'package:lectusplay/backup.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/real.dart';
import 'package:lectusplay/rust/frb_generated.dart';

import 'clean_up.dart';
import 'home_test.dart' as home show root;
import 'home_test.dart' show Server;

// Hidden channels, own groups, names, guides and times with the real library and core, and between two devices through a real Home. The service is tests/fake_tv.py.
late final Process tv;
late final int port;
final _dirs = <Directory>[];
Directory folder() { final d = Directory.systemTemp.createTempSync('lectusplay-chan'); _dirs.add(d); return d; }

Future<Real> device({String user = 'test', Directory? dir}) async {
  final l = await Real.start(dir ?? folder());
  if (user.isNotEmpty) expect((await l.signIn(SignIn.xtream(['http://127.0.0.1:$port'], user, 'x')).toList()).last.any((s) => s.failed), false);
  return l;
}
Future<Channel> channel(Library l, String name) async => (await l.channels()).firstWhere((c) => c.name == name);
Future<List<String>> names(Library l, [String? group]) async => [for (final c in await l.channels(group: group)) c.name];
Future<void> both(Real a, Real b) async { await a.home.sync(); await b.home.sync(); await a.home.sync(); }

void main() {
  setUpAll(() async {
    var d = Directory(Platform.environment['LECTUSPLAY_ROOT'] ?? Directory.current.path);
    while (!File('${d.path}/tests/fake_tv.py').existsSync()) { d = d.parent; }
    final root = d.path;
    home.root = Directory(root);
    await RustLib.init(externalLibrary: ExternalLibrary.open(Platform.environment['LECTUSPLAY_BRIDGE'] ?? '$root/apps/lectusplay/rust/target/release/liblectusplay_bridge.so'));
    final s = await ServerSocket.bind('127.0.0.1', 0);
    port = s.port;
    await s.close();
    tv = await Process.start('python3', ['$root/tests/fake_tv.py'], environment: {'PORT': '$port'});
    tv.stderr.drain<void>().ignore();
    await tv.stdout.transform(utf8.decoder).firstWhere((l) => l.contains('ready'));
  });
  tearDownAll(() { tv.kill(ProcessSignal.sigkill); for (final d in _dirs) { cleanUp(d); } });

  test('a hidden channel is nowhere, for this person only, and comes back', () async {
    final d = folder(), l = await device(dir: d), jazz = await channel(l, 'Quiet Jazz'), all = await names(l), kid = l.savePerson(const Person(id: '', name: 'Mia'))!;
    l.save(jazz.id, true);
    await l.open(channel: jazz);
    expect([await names(l, 'Favourites'), l.hiddenCount, (await l.recent()).single.name], [['Quiet Jazz'], 0, 'Quiet Jazz']);
    final turn = l.channelTurn;
    await l.hide([jazz.id], true);
    expect([l.channelTurn > turn, l.hiddenCount], [true, 1]);
    expect(await names(l), [for (final n in all) if (n != 'Quiet Jazz') n]);
    expect([(await l.find('jazz')).channels, await names(l, 'Favourites'), await l.recent(), await l.programmes('jazz')], everyElement(isEmpty));
    expect([for (final c in l.onNow) c.name], isNot(contains('Quiet Jazz')));
    expect([for (final c in (await l.hidden()).channels) c.name], ['Quiet Jazz']);
    // Somebody else sees it, and it is still hidden after a start.
    l.become(kid.id);
    expect([(await names(l)).contains('Quiet Jazz'), l.hiddenCount], [true, 0]);
    l.become('0');
    expect((await names(l)).contains('Quiet Jazz'), false);
    await l.settled();
    final again = await Real.start(d);
    expect([(await names(again)).contains('Quiet Jazz'), again.hiddenCount], [false, 1]);
    await again.hide([jazz.id], false);
    expect([await names(again), await names(again, 'Favourites')], [all, ['Quiet Jazz']]);
  });

  test('a whole category goes, and comes back', () async {
    final l = await device(), all = await names(l); final g = (await l.categories()).firstWhere((g) => g.name.contains('Sport'));
    final inside = [for (final c in await l.inside(g)) c.name];
    expect(inside, isNotEmpty);
    await l.hideGroup(g.name, true);
    expect(await names(l), [for (final n in all) if (!inside.contains(n)) n]);
    expect([for (final x in await l.categories()) x.name], isNot(contains(g.name)));
    final h = await l.hidden();
    expect([h.channels, h.groups.single.name, h.groups.single.count], [isEmpty, g.name, greaterThanOrEqualTo(inside.length)]);
    await l.hideGroup(h.groups.single.code, false);
    expect(await names(l), all);
  });

  test('groups of one’s own, in their order', () async {
    final l = await device(), a = await channel(l, 'Quiet Jazz'), b = await channel(l, 'Harbour News'), c = await channel(l, 'Atlas Docs');
    final one = await l.putGroup(null, 'Mornings', [a.id, b.id, c.id]), two = await l.putGroup(null, 'Late', []);
    expect([for (final g in l.ownGroups) (g.name, g.count)], [('Mornings', 3), ('Late', 0)]);
    expect([for (final x in await l.ownChannels(one)) x.name], ['Quiet Jazz', 'Harbour News', 'Atlas Docs']);
    // Two at once: neither is lost.
    await Future.wait([l.putGroup(one, 'Mornings', [c.id, a.id, b.id]), l.putGroup(two, 'Night', [a.id])]);
    await l.orderGroups([two, one]);
    expect([for (final g in l.ownGroups) (g.name, g.count)], [('Night', 1), ('Mornings', 3)]);
    expect([for (final x in await l.ownChannels(one)) x.name], ['Atlas Docs', 'Quiet Jazz', 'Harbour News']);
    // A hidden one is not shown there, and is in its group again afterwards.
    await l.hide([a.id], true);
    expect([for (final x in await l.ownChannels(one)) x.name], ['Atlas Docs', 'Harbour News']);
    await l.putGroup(one, 'Mornings', [for (final x in await l.ownChannels(one)) x.id]);
    await l.hide([a.id], false);
    expect({for (final x in await l.ownChannels(one)) x.name}, {'Atlas Docs', 'Quiet Jazz', 'Harbour News'});
    await l.removeGroup(two);
    expect([for (final g in l.ownGroups) g.name], ['Mornings']);
  });

  test('another name, guide and time', () async {
    final l = await device(), c = await channel(l, 'Quiet Jazz'), was = await l.guide(c);
    await l.say(c.id, name: 'Dinner music');
    expect([(await names(l)).contains('Dinner music'), (await l.find('dinner mus')).channels.single.id, (await l.said(c.id))!.name], [true, c.id, 'Dinner music']);
    expect((await l.said(c.id))!.called, contains('Quiet Jazz'));
    await l.say(c.id, name: 'Dinner music', shift: 60);
    expect((await l.guide(c)).firstWhere((p) => p.start == was[5].start.add(const Duration(hours: 1))).name, was[5].name);
    // The likeliest first, what each says now, and one found by its name.
    final some = await l.guidesFor(c.id, ''), far = await l.guidesFor(c.id, 'atl', far: true);
    expect([some.first.id, far.single.id], ['jazz', 'atlas']);
    await l.readGuides(c.id, ['atlas']);
    expect((await l.guideSays(c.id, 'atlas')).map((p) => p.name), contains('Salt'));
    await l.say(c.id, guide: 'atlas');
    expect([(await names(l)).contains('Quiet Jazz'), (await l.guide(c)).any((p) => p.name == 'Salt')], [true, true]);
    await l.say(c.id, guide: '');
    expect(await l.guide(c), isEmpty);
    expect([for (final s in await l.allSaid()) (s.channel.name, s.guide)], [('Quiet Jazz', '')]);
    await l.say(c.id);
    expect([(await l.guide(c)).length, await l.allSaid()], [was.length, isEmpty]);
  });

  test('the newest episode first, for each person', () async {
    final l = await device(), s = (await l.find("keeper's log")).shows.first, kid = l.savePerson(const Person(id: '', name: 'Mia'))!;
    expect(l.newestFirst(s), false);
    await l.showNewestFirst(s, true);
    expect(l.newestFirst(s), true);
    l.become(kid.id);
    expect(l.newestFirst(s), false);
    l.become('0');
    await l.showNewestFirst(s, false);
    expect(l.newestFirst(s), false);
  });

  test('all of it goes to the other device, and what one takes back goes there too', () async {
    final s = await Server.start(), a = await device(), b = await device(user: '');
    addTearDown(s.off);
    await a.home.join(s.at);
    await b.home.join(s.at, code: (await a.home.code()).digits);
    await both(a, b);
    await b.settled();
    // Its list comes from the service, which this device only knows since a moment.
    for (var i = 0; i < 200 && (await names(b)).isEmpty; i++) { await Future<void>.delayed(const Duration(milliseconds: 50)); }
    expect((await names(b)), await names(a));
    final jazz = await channel(a, 'Quiet Jazz'), news = await channel(a, 'Harbour News'), show = (await a.find("keeper's log")).shows.first;
    await a.hide([jazz.id], true);
    await a.putGroup(null, 'Mornings', [news.id]);
    await a.say(news.id, name: 'The harbour', shift: 30);
    await a.showNewestFirst(show, true);
    await both(a, b);
    expect([b.hiddenCount, for (final g in b.ownGroups) (g.name, g.count)], [1, ('Mornings', 1)]);
    final l = await names(b);
    expect([l.contains('Quiet Jazz'), l.contains('The harbour'), l.contains('Harbour News')], [false, true, false]);
    expect(b.newestFirst((await b.find("keeper's log")).shows.first), true);
    // Back from the other side.
    await b.hide([(await b.hidden()).channels.single.id], false);
    await b.removeGroup(b.ownGroups.single.id);
    await b.say((await channel(b, 'The harbour')).id);
    await both(b, a);
    expect([a.hiddenCount, a.ownGroups, await a.allSaid()], [0, isEmpty, isEmpty]);
    expect((await names(a)).contains('Harbour News'), true);
    // A backup has all of it.
    await a.hide([jazz.id], true);
    expect((readBackup(a.backup())['channels'] as Map).keys, contains(startsWith('hide|0|')));
  });
}
