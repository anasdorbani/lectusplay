import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';

import 'auto_backup.dart';
import 'bells.dart';
import 'data.dart';
import 'demo.dart';
import 'demo_music.dart';
import 'engine.dart';
import 'engines/apple.dart';
import 'engines/keys.dart' if (dart.library.js_interop) 'engines/no_mpv.dart';
import 'engines/media3.dart';
import 'engines/media3_sound.dart';
import 'engines/mpv.dart' if (dart.library.js_interop) 'engines/no_mpv.dart';
import 'engines/mpv_sound.dart' if (dart.library.js_interop) 'engines/no_mpv.dart';
import 'faces.dart';
import 'go.dart';
import 'home.dart' show HomeHere;
import 'links.dart';
import 'listen.dart';
import 'look.dart';
import 'notices_system.dart' if (dart.library.js_interop) 'web/no_notices.dart';
import 'pick.dart';
import 'pictures.dart';
import 'real.dart';
import 'record.dart';
import 'releases.dart';
import 'rust/frb_generated.dart';
import 'screens/devices.dart' show HomeFront;
import 'screens/live_card.dart';
import 'screens/mini.dart';
import 'screens/music_bar.dart';
import 'screens/remote_now.dart' show ScreenBar;
import 'screens/settings.dart';
import 'screens/time_up.dart' show Guard;
import 'screens/watch_together.dart' show RoomFront;
import 'small.dart';
import 'start.dart';
import 'version.dart';
import 'watch.dart';
import 'text_size.dart';

/// With --dart-define=DEMO=true it shows sample titles, for designs.
Future<void> main(List<String> args) async {
  WidgetsFlutterBinding.ensureInitialized();
  if (!kIsWeb && Platform.isAndroid) unawaited(SystemChrome.setEnabledSystemUIMode(SystemUiMode.edgeToEdge)); // pages go down to the edge, as after the player
  Links.begin();
  args.forEach(Links.take); // Windows and Linux open a lectusplay:// link by starting the app with it
  await readVersion();
  await Faces.one.load();
  if (const bool.fromEnvironment('DEMO')) { final d = Demo(); demoMusic(d); return runApp(LectusPlay(library: d, start: true)); }
  Platform.isAndroid ? Media3Engine.start() : MpvEngine.start();
  AppleEngine.start();
  Platform.isAndroid ? Media3Sounder.start() : MpvSounder.start();
  startKeys();
  LicenseRegistry.addLicense(licences);
  await RustLib.init();
  await KeptPicture.begin(await getApplicationCacheDirectory());
  await HomeHere.one.begin((await getApplicationSupportDirectory()).path);
  final library = await Real.start(await getApplicationSupportDirectory(), releases: Releases(mine: version), outside: '');
  await library.takeAlong(await getApplicationSupportDirectory());
  plans = await Plans.start(library, await getApplicationSupportDirectory());
  listen(library);
  AutoBackup.one = AutoBackup(() => library.kept, library.keep, library.backup, (mark) async => (await Folders.open(mark))?.path);
  Theme8.one.begin(library.choice('theme', 'Purple'));
  unawaited(SystemNotices.start().whenComplete(() => Bells.one = Bells(library, plans)..begin()));
  Wrist.start(library, plans, open: LectusPlay.watch, front: () => WidgetsBinding.instance.lifecycleState == AppLifecycleState.resumed);
  runApp(LectusPlay(library: library, start: true));
  WidgetsBinding.instance.addPostFrameCallback((_) => keepFresh(library));
}

/// Now, each time the app comes back to the front, and every hour while it stays open: [Real.begin] knows what is due.
void keepFresh(Real library) {
  AppLifecycleListener(onResume: () { HomeHere.one.awake(); library.begin(); AutoBackup.one?.look(); });
  Timer.periodic(const Duration(hours: 1), (_) { library.begin(); AutoBackup.one?.look(); });
  library.begin();
  AutoBackup.one?.look();
}

/// What Flutter does not find by itself: the font and the player. The first line of a file names what it is about.
Stream<LicenseEntry> licences() async* {
  yield LicenseEntryWithLineBreaks(['Schibsted Grotesk'], await rootBundle.loadString('assets/fonts/OFL.txt'));
  yield LicenseEntryWithLineBreaks(['Literata'], await rootBundle.loadString('assets/read/OFL.txt'));
  final s = await rootBundle.loadString('assets/licences/${Platform.isAndroid ? 'media3' : 'mpv'}.txt'), end = s.indexOf('\n');
  yield LicenseEntryWithLineBreaks(s.substring(0, end).split(', '), s.substring(end).trim());
}

class LectusPlay extends StatelessWidget {
  const LectusPlay({super.key, required this.library, this.home, this.start = false});
  static var _pages = GlobalKey<NavigatorState>();

  /// For a watch: the player opens on top of Home, as after a reminder.
  static Future<void> watch({Item? item, Episode? episode, Channel? channel}) async {
    final n = _pages.currentState;
    if (n == null || !Start.inside) return;
    n.popUntil((r) => r.isFirst);
    if (n.overlay case final o?) await Go.play(o.context, item: item, episode: episode, channel: channel, ask: false);
  }

  /// Escape goes back, wherever a page has no better use for it.
  static KeyEventResult _back(FocusNode _, KeyEvent k) {
    final n = _pages.currentState;
    if (k is! KeyDownEvent || k.logicalKey != LogicalKeyboardKey.escape || n == null || !n.canPop()) return KeyEventResult.ignored;
    n.maybePop();
    return KeyEventResult.handled;
  }

  final Library library;
  final Widget? home;

  /// Asks who is there first, and welcomes who is new. Tests of other pages leave it out and begin with Home.
  final bool start;
  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: Theme8.one, builder: (context, _) {
    final other = Theme8.one.built != Theme8.one.name;
    if (other) {
      // Everything is built anew in the other colour, and the page where it was chosen is on top again.
      Theme8.one.built = Theme8.one.name;
      _pages = GlobalKey();
      WidgetsBinding.instance.addPostFrameCallback((_) => _pages.currentState?.push(PageRouteBuilder<void>(pageBuilder: (_, _, _) => const SettingsScreen(page: 'look'), transitionDuration: Duration.zero)));
    }
    return KeyedSubtree(key: ValueKey(Theme8.one.built), child: _app(other || Theme8.one.changed));
  });

  Widget _app(bool again) => LibraryOf(notifier: library, child: MaterialApp(
    title: 'LectusPlay', debugShowCheckedModeBanner: false, color: Hue.tile,
    theme: ThemeData(brightness: Brightness.dark, scaffoldBackgroundColor: const Color(0xFF000000), fontFamily: 'Schibsted', colorScheme: const ColorScheme.dark(primary: Hue.purple, surface: Color(0xFF000000)), splashFactory: NoSplash.splashFactory,
      textSelectionTheme: const TextSelectionThemeData(cursorColor: Hue.lilac, selectionColor: Hue.here, selectionHandleColor: Hue.lilac)),
    navigatorKey: _pages, navigatorObservers: [BarRoutes()],
    builder: (_, page) => TextSize(child: ListenableBuilder(listenable: deck, child: Focus(canRequestFocus: false, skipTraversal: true, onKeyEvent: _back, child: page!), builder: (_, page) => Stack(fit: StackFit.expand, children: [
      StaysLarge(child: page!),
      MusicBar(_pages),
      MiniPlayer(_pages),
      LiveCard(_pages),
      Guard(_pages),
      ScreenBar(_pages),
      RoomFront(_pages),
      HomeFront(_pages),
      // The small window of a computer or a phone, over other apps, has room for the picture only.
      if (deck.engine case final e? when e.floating) if (SmallWindow.on.value) SmallFace(e) else ColoredBox(color: const Color(0xFF000000), child: e.view(fit: BoxFit.contain)),
    ]))),
    home: home ?? Start(quiet: !start, again: again),
  ));
}
