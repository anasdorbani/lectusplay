import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'data.dart';
import 'parts.dart';
import 'browse.dart' show Ask;
import 'home_sync.dart' show NoHome;
import 'screens/add.dart';
import 'screens/collection.dart';
import 'screens/devices.dart';
import 'screens/episode.dart';
import 'screens/history.dart';
import 'screens/music_bar.dart' show OverBar;
import 'screens/person.dart';
import 'screens/player.dart';
import 'screens/player_line.dart' show Waiting;
import 'screens/remote.dart';
import 'screens/search.dart';
import 'screens/mini.dart';
import 'screens/season.dart';
import 'screens/services.dart';
import 'screens/settings.dart';
import 'screens/sign_in.dart';
import 'screens/title.dart';

/// Why something did not open. The library and the core answer in plain words; anything else is a fault of the app.
String whyNot(Object e) => switch (e) { String() => e, StateError() => e.message, NoHome() when e.words.isNotEmpty => e.words, _ => 'It could not be opened. Try again.' };

/// Every way from one screen to another, so that screens don't need to know each other.
abstract final class Go {
  static Future<void> _to(BuildContext context, Widget screen, {bool fade = false}) => Navigator.of(context, rootNavigator: true).push(fade
    ? PageRouteBuilder<void>(pageBuilder: (_, _, _) => OverBar(screen), transitionDuration: const Duration(milliseconds: 220), transitionsBuilder: (_, a, _, child) => FadeTransition(opacity: a, child: child))
    : MaterialPageRoute<void>(builder: (_) => OverBar(screen)));
  static void back(BuildContext context) => Navigator.of(context).maybePop();
  static void title(BuildContext context, Item item) => _to(context, TitleScreen(item), fade: true);
  static Future<void> season(BuildContext context, Item show, int number, {Version? version}) => _to(context, SeasonScreen(show, number, version: version), fade: true);
  static Future<void> episode(BuildContext context, Item show, Episode e, {Version? version}) => _to(context, EpisodeScreen(show, e, version: version), fade: true);
  static void collection(BuildContext context, Together set) => _to(context, CollectionScreen(set), fade: true);
  /// Something that comes with a title: a trailer, how it was made.
  static Future<void> extra(BuildContext context, Item item, Extra x) async {
    final Playing s;
    final mine = ++_plays;
    try { s = await during(context, LibraryOf.read(context).playExtra(item, x)); } catch (e) { if (context.mounted && mine == _plays) say(context, whyNot(e)); return; }
    if (context.mounted && mine == _plays) await _to(context, PlayerScreen(s), fade: true);
  }
  static Future<void> person(BuildContext context, Role r, Item item) => _to(context, PersonScreen(r, item), fade: true);
  /// With [ask] the filter is set already and everything that fits is there; with [filter] its panel is open.
  static void search(BuildContext context, {String section = '', Ask? ask, bool filter = false}) => _to(context, SearchScreen(section: section, ask: ask, filter: filter), fade: true);
  static void history(BuildContext context) => _to(context, const HistoryScreen(), fade: true);
  /// Everything that can be added, as six choices; [to] opens one of its forms.
  static void add(BuildContext context) => _to(context, const AddScreen(), fade: true);
  static Future<void> to(BuildContext context, Widget form) => _to(context, form);
  static Future<void> link(BuildContext context, Link link) async {
    final Playing s;
    try { s = await LibraryOf.read(context).openLink(link); } catch (e) { if (context.mounted) say(context, whyNot(e)); return; }
    if (context.mounted) await _to(context, PlayerScreen(s, ask: s.from.inSeconds > 30), fade: true);
  }
  static void services(BuildContext context) => _to(context, const ServicesScreen());
  static void devices(BuildContext context) => _to(context, const DevicesScreen());
  static void settings(BuildContext context) => _to(context, const SettingsScreen());
  static void signIn(BuildContext context, {int? service}) => _to(context, SignInScreen(service: service));
  static void remote(BuildContext context) => _to(context, const RemoteScreen());
  static int _plays = 0;

  /// The turning sign over the page while [what] takes longer than a moment.
  static Future<T> during<T>(BuildContext context, Future<T> what) async {
    final over = Overlay.maybeOf(context, rootOverlay: true);
    OverlayEntry? sign;
    final late = Timer(const Duration(milliseconds: 300), () {
      if (!context.mounted || over == null || !over.mounted) return;
      over.insert(sign = OverlayEntry(builder: (_) => const IgnorePointer(child: Center(child: Waiting(true, size: 56)))));
    });
    try { return await what; } finally { late.cancel(); sign?..remove()..dispose(); }
  }

  /// What was begun asks whether to continue, unless [ask] is false because the page asked already.
  static Future<void> play(BuildContext context, {Item? item, Episode? episode, Channel? channel, Version? version, bool fromStart = false, bool ask = true}) async {
    final Playing s;
    final mine = ++_plays;
    Mini.one.tell();
    try {
      s = await during(context, LibraryOf.read(context).open(item: item, episode: episode, channel: channel, version: version, fromStart: fromStart));
    } catch (e) {
      if (context.mounted && mine == _plays) say(context, whyNot(e));
      return;
    }
    // Pressed twice, or something else meanwhile: only the last one opens.
    if (context.mounted && mine == _plays) await _to(context, PlayerScreen(s, ask: ask && s.from.inSeconds > 30), fade: true);
  }
}
