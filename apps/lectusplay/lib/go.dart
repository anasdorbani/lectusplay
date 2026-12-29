import 'package:material_ui/material_ui.dart';

import 'data.dart';
import 'parts.dart';
import 'browse.dart' show Ask;
import 'screens/add.dart';
import 'screens/devices.dart';
import 'screens/history.dart';
import 'screens/player.dart';
import 'screens/remote.dart';
import 'screens/search.dart';
import 'screens/services.dart';
import 'screens/settings.dart';
import 'screens/sign_in.dart';
import 'screens/title.dart';

/// Why something did not open. The library and the core answer in plain words; anything else is a fault of the app.
String whyNot(Object e) => switch (e) { String() => e, StateError() => e.message, _ => 'It could not be opened. Try again.' };

/// Every way from one screen to another, so that screens don't need to know each other.
abstract final class Go {
  static Future<void> _to(BuildContext context, Widget screen, {bool fade = false}) => Navigator.of(context, rootNavigator: true).push(fade
    ? PageRouteBuilder<void>(pageBuilder: (_, _, _) => screen, transitionDuration: const Duration(milliseconds: 220), transitionsBuilder: (_, a, _, child) => FadeTransition(opacity: a, child: child))
    : MaterialPageRoute<void>(builder: (_) => screen));
  static void back(BuildContext context) => Navigator.of(context).maybePop();
  static void title(BuildContext context, Item item) => _to(context, TitleScreen(item), fade: true);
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
  /// What was begun asks whether to continue, unless [ask] is false because the page asked already.
  static Future<void> play(BuildContext context, {Item? item, Episode? episode, Channel? channel, Version? version, bool fromStart = false, bool ask = true}) async {
    final Playing s;
    try {
      s = await LibraryOf.read(context).open(item: item, episode: episode, channel: channel, version: version, fromStart: fromStart);
    } catch (e) {
      if (context.mounted) say(context, whyNot(e));
      return;
    }
    if (context.mounted) await _to(context, PlayerScreen(s, ask: ask && s.from.inSeconds > 30), fade: true);
  }
}
