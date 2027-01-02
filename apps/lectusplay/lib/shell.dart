import 'package:material_ui/material_ui.dart';

import 'data.dart';
import 'look.dart';
import 'parts.dart';
import 'screens/devices.dart' show homeOf;
import 'screens/home.dart';
import 'screens/library.dart';
import 'screens/matches.dart' show LiveFront;
import 'screens/music_bar.dart' show OverBar;
import 'screens/no_tv.dart';
import 'screens/add.dart';
import 'screens/update.dart';
import 'screens/yours.dart';
import 'start.dart' show Who;
import 'strip.dart';
import 'tapes.dart';
import 'yours.dart';

const tabs = [('home', 'Home'), ('tv', 'Live'), ('film', 'Movies'), ('shows', 'Shows'), ('heart', 'My list')];

/// A screen that needs the room of the bar for itself, such as a search with the keyboard open, sets this.
final barsAway = ValueNotifier(false);

/// How much of the bar is gone while a picture grows over the whole window: 0 to 1.
final barsGone = ValueNotifier(0.0);

/// The five main places, with the bar that fits: floating at the bottom on phones and upright tablets, the slim menu of the TV at the left everywhere else.
class Shell extends StatefulWidget {
  const Shell({super.key, this.start = 0});
  final int start;
  static _ShellState? _here;

  /// Goes to one of the main places from anywhere, closing what is open over them.
  static void to(BuildContext context, int place) {
    Navigator.of(context, rootNavigator: true).popUntil((r) => r.isFirst);
    _here?.go(place);
  }

  @override
  State<Shell> createState() => _ShellState();
}

class _ShellState extends State<Shell> {
  late int at = widget.start;
  late final seen = {at};
  final scopes = [for (var i = 0; i < 5; i++) FocusScopeNode()];
  @override
  void initState() { super.initState(); Shell._here = this; }
  @override
  void didChangeDependencies() { super.didChangeDependencies(); final lib = LibraryOf.of(context); final home = homeOf(lib); yours.look(lib, home); tapes.look(lib, home); }
  @override
  void dispose() { if (identical(Shell._here, this)) Shell._here = null; for (final s in scopes) { s.dispose(); } super.dispose(); }

  void go(int i) {
    setState(() { at = i; seen.add(i); });
    WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted && (ModalRoute.of(context)?.isCurrent ?? true)) scopes[i].requestFocus(); });
  }

  @override
  Widget build(BuildContext context) => OverBar(ListenableBuilder(listenable: Listenable.merge([LibraryOf.of(context).downs, yours]), builder: (context, _) => _shell(context)));

  Widget _shell(BuildContext context) {
    final lib = LibraryOf.of(context), room = Room.of(context);
    if (lib.services.isEmpty) return const AddScreen(first: true);
    final places = IndexedStack(index: at, sizing: StackFit.expand, children: [
      for (var i = 0; i < 5; i++) FocusScope(node: scopes[i], autofocus: i == widget.start, canRequestFocus: i == at, child: !seen.contains(i) ? const SizedBox.shrink() : TickerMode(enabled: i == at, child: ExcludeFocus(excluding: i != at, child: switch (i) {
        0 => const HomeScreen(), 1 => hasTv(lib) ? const LiveFront() : const NoTv(), 2 => const LibraryScreen(kind: Kind.movie), 3 => const LibraryScreen(kind: Kind.show), _ => const YoursScreen(),
      }))),
    ]);
    Widget faded(Widget bar) => ValueListenableBuilder(valueListenable: barsGone, builder: (_, gone, bar) => IgnorePointer(ignoring: gone > .5, child: Opacity(opacity: 1 - gone, child: bar)), child: bar);
    return Scaffold(body: Stack(fit: StackFit.expand, children: [
      Beside(here: tabs[at].$1, pushed: false, scope: scopes[at], bar: faded, child: places),
      if (room == Room.phone && room.aside(MediaQuery.sizeOf(context))) faded(_slim(context))
      else if (!room.aside(MediaQuery.sizeOf(context))) faded(ValueListenableBuilder(valueListenable: barsAway, child: _bottom(context, room), builder: (_, away, bar) => IgnorePointer(ignoring: away, child: ExcludeSemantics(excluding: away, child: AnimatedOpacity(opacity: away ? 0 : 1, duration: const Duration(milliseconds: 160), child: bar))))),
      if (lib.fresh != null) const UpdateNotice(),
    ]));
  }

  Widget _tab(int i, {required double width, required double height, double icon = 22, double text = 11}) {
    final (n, name) = tabs[i];
    final l = n == 'heart' ? yours.name : name;
    final on = i == at, c = on ? const Color(0xFFFFFFFF) : inks(LibraryOf.of(context).downs, n);
    return Press(label: l, chosen: on, onTap: () => go(i), radius: height * .4, child: SizedBox(width: width, height: height, child: AnimatedContainer( // the colour glides, the width is always that of the bar
      duration: const Duration(milliseconds: 200), curve: Curves.easeOut, decoration: BoxDecoration(color: on ? Hue.here : const Color(0x007C3AED), borderRadius: BorderRadius.circular(height * .4)),
      child: FittedBox(fit: BoxFit.scaleDown, child: Column(mainAxisSize: MainAxisSize.min, children: [Ic(n, size: icon, color: c), const SizedBox(height: 3), Text(l, maxLines: 1, style: type(text, 600, c))])))));
  }

  Widget _bottom(BuildContext context, Room room) {
    final low = MediaQuery.viewPaddingOf(context).bottom; // the small bar of music stands above this one
    return Align(alignment: Alignment.bottomCenter, child: Container(
      padding: EdgeInsets.fromLTRB(14, 40, 14, low > 0 ? low : 16), alignment: Alignment.bottomCenter, height: 104 + (low > 0 ? low : 16),
      decoration: const BoxDecoration(gradient: LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter, colors: [Color(0x00000000), Color(0xFF000000)], stops: [0, .75])),
      child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 460), child: Container(
        height: 64, padding: const EdgeInsets.all(5), decoration: BoxDecoration(color: const Color(0xF01C1626), borderRadius: BorderRadius.circular(32)),
        child: LayoutBuilder(builder: (_, b) => Row(children: [for (var i = 0; i < 5; i++) _tab(i, width: b.maxWidth / 5, height: 54)]))))));
  }

  /// A phone on its side is too low for a bar at the bottom.
  Widget _slim(BuildContext context) => Align(alignment: Alignment.centerLeft, child: Padding(padding: EdgeInsets.only(left: MediaQuery.paddingOf(context).left), child: SizedBox(width: 64, child: Column(mainAxisAlignment: MainAxisAlignment.center, spacing: 8, children: [
    for (final (i, (icon, name)) in tabs.indexed) Press(label: icon == 'heart' ? yours.name : name, chosen: i == at, onTap: () => go(i), radius: 16, child: AnimatedContainer(
      duration: const Duration(milliseconds: 200), curve: Curves.easeOut, width: 48, height: 48, alignment: Alignment.center, decoration: BoxDecoration(color: i == at ? Hue.here : const Color(0x007C3AED), borderRadius: BorderRadius.circular(16)), child: Ic(icon, size: 22, color: i == at ? const Color(0xFFFFFFFF) : inks(LibraryOf.of(context).downs, icon)))),
    const Who(beside: true), // HOOK start.dart
  ]))));
}

/// Places that have nothing without a connection step back.
Color inks(Downs d, String place) => d.alone && const {'search', 'tv', 'film', 'shows', 'phone'}.contains(place) ? const Color(0xFF4B4457) : Hue.dim;

/// Space a main screen leaves for the bar: left on wide windows, bottom on the others.
EdgeInsets barSpace(BuildContext context) => switch (Room.of(context)) {
  Room.phone when Room.phone.aside(MediaQuery.sizeOf(context)) => EdgeInsets.only(left: 72 + MediaQuery.paddingOf(context).left, bottom: 16 + MediaQuery.paddingOf(context).bottom),
  Room.phone || Room.upright => EdgeInsets.only(bottom: 104 + MediaQuery.paddingOf(context).bottom),
  Room.wide => EdgeInsets.only(left: 100 + MediaQuery.paddingOf(context).left),
  Room.desk => const EdgeInsets.only(left: 104),
};
