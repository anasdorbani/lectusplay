import 'dart:convert' show utf8;
import 'dart:io' show Directory;

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart' show rootBundle;
import 'package:material_ui/material_ui.dart';

import 'care.dart' show CareFiles;
import 'demo.dart';
import 'demo_music.dart';
import 'engines/web.dart';
import 'engines/web_keys.dart';
import 'engines/web_sound.dart';
import 'faces.dart';
import 'home_sync.dart';
import 'listen.dart';
import 'look.dart';
import 'main.dart' show LectusPlay, keepFresh;
import 'outside.dart';
import 'people.dart' show adminElsewhere;
import 'real.dart';
import 'record.dart';
import 'rust/frb_generated.dart';
import 'screens/login.dart' show LoginPage;
import 'subtitles.dart' show fetched;
import 'start.dart' show Start;
import 'version.dart';
import 'web/far.dart';

/// The app in a browser, as LectusPlay Home gives it (apps/home/src/watch). The same screens and the same library; Home stands in for the core, and the browser plays.
Future<void> main() async {
  try { await _open(); } catch (e, s) { debugPrint('$e\n$s'); runApp(const _NoAnswer()); }
}

Future<void> _open() async {
  WidgetsFlutterBinding.ensureInitialized();
  await readVersion();
  await Faces.one.load();
  WebEngine.start();
  WebSounder.start();
  startKeys();
  Outside.open = openTab;
  CareFiles.save = loadFile;
  CareFiles.put = putBytes;
  if (const bool.fromEnvironment('DEMO')) { final d = Demo(); demoMusic(d); return runApp(LectusPlay(library: d, start: true)); }
  fetched = fetchBytes;
  LicenseRegistry.addLicense(_licences);
  final me = await FarApi.look(), far = FarApi(me); final mine = Kept.read();
  RustLib.initMock(api: far);
  // Somebody who is not the admin has only what is theirs.
  adminElsewhere = me.inside && !me.admin;
  if (me.who.isNotEmpty) {
    if (!me.admin || mine['who'] == null) mine['who'] = me.who;
    mine['people'] = <dynamic>[<String, dynamic>{'id': me.who, 'name': 'Me', 'kids': false}];
  }
  if (!me.inside && me.fresh) { HomeSync.freshAt = me.name; mine['choices'] = <String, dynamic>{...?mine['choices'] as Map?, 'start': 'account'}; }
  final off = {...?mine.remove('off') as List?};
  final library = await Real.start(Directory('/'), outside: me.inside ? '' : null, mine: mine);
  far..who = (() => library.kept['people'] == null ? null : library.me.id)..bring = library.home.sync;
  if (me.inside) {
    try { await library.home.sync(); } on NoHome { /* it comes as soon as Home answers */ }
    for (final s in library.services) { if (off.contains(s.id) && s.on) library.use(s.id, false); }
  }
  plans = Plans(lib: library);
  listen(library);
  Theme8.one.begin(library.choice('theme', 'Purple'));
  Start.opened = Kept.seen('opened');
  final Widget? first = me.inside || me.fresh ? null : LoginPage(found: [FoundHome(address: Uri.base.authority, id: me.id, name: me.name, new_: false, logins: me.logins)]);
  runApp(LectusPlay(library: library, home: first, start: true));
  if (!me.inside) return;
  final entered = Kept.seen('entered', forget: true);
  WidgetsBinding.instance.addPostFrameCallback((_) {
    // They have just typed their password: no PIN on top of it.
    if (entered && me.who.isNotEmpty) { Start.enter(library, me.who); Start.release(); }
    keepFresh(library);
  });
}

/// The font, and the players that apps/pack/web.sh puts beside the app.
Stream<LicenseEntry> _licences() async* {
  yield LicenseEntryWithLineBreaks(['Schibsted Grotesk'], await rootBundle.loadString('assets/fonts/OFL.txt'));
  yield LicenseEntryWithLineBreaks(['Literata'], await rootBundle.loadString('assets/read/OFL.txt'));
  for (final s in utf8.decode(await fetchBytes('players.txt')).split('\n----\n')) { final t = s.trim(), end = t.indexOf('\n'); yield LicenseEntryWithLineBreaks([t.substring(0, end)], t.substring(end).trim()); }
}

class _NoAnswer extends StatelessWidget {
  const _NoAnswer();
  @override
  Widget build(BuildContext context) => MaterialApp(debugShowCheckedModeBanner: false, theme: ThemeData(brightness: Brightness.dark, scaffoldBackgroundColor: const Color(0xFF000000), fontFamily: 'Schibsted'),
    home: Scaffold(body: Center(child: Text('LectusPlay Home does not answer. Load this page again.', textAlign: TextAlign.center, style: type(20, 600)))));
}
