import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:material_ui/material_ui.dart';

import '../care.dart' show mayCare;
import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../strip.dart';
import '../version.dart';
import 'admin.dart';
import 'care_away.dart';
import 'care_home.dart';
import 'care_parts.dart' show Further, Over;
import 'devices.dart' show DevicesPane, homeOf, signOut;
import 'lib_folders.dart';
import 'people.dart';
import 'pin.dart';
import 'services.dart';
import 'settings_pages.dart';

/// The subjects: what they are called in code, their icon and their name.
const _parts = [
  ('library', 'film', 'Library'), ('services', 'server', 'TV services'), ('people', 'users', 'People'), ('devices', 'sync', 'Your devices'), ('away', 'globe', 'Away from home'), ('home', 'cpu', 'Home itself'),
  ('player', 'play', 'Player'), ('subtitles', 'subs', 'Subtitles'), ('channels', 'tv', 'Channels and guide'),
  ('look', 'palette', 'Look'), ('accounts', 'key', 'Connected accounts'),
  // Home keeps what a backup would, and a page cannot reach a TV.
  if (!kIsWeb) ...[('remote', 'remote', 'Phone remote'), ('backup', 'save', 'Backup')], ('about', 'info', 'About'), if (kIsWeb) ('out', 'unplug', 'Sign out'),
];

/// Only the admin has these. Others do not see that they exist.
const _admins = {'services', 'devices', 'people', ..._care};

/// What looks after LectusPlay Home: only there once this device has joined one.
const _care = {'library', 'away', 'home'};

/// What is left for somebody who may not change settings: what is their own.
const _own = {'me', 'subtitles', 'channels', 'look', 'about', 'out'};

List<(String, String, String)> _partsOf(Library lib) => [
  if (!lib.me.admin) ('me', 'user', 'Name and picture'),
  for (final p in _parts) if ((lib.me.admin || !_admins.contains(p.$1)) && (lib.maySet || _own.contains(p.$1)) && (mayCare(lib, homeOf(lib)) ? p.$1 != 'backup' : !_care.contains(p.$1))) p,
];

/// The two halves with their names; one alone needs none.
List<(String, List<(String, String, String)>)> _halves(List<(String, String, String)> parts) {
  final home = [for (final p in parts) if (_admins.contains(p.$1)) p], here = [for (final p in parts) if (!_admins.contains(p.$1)) p];
  return home.isEmpty ? [('', here)] : [('Your home', home), (kIsWeb ? 'This browser' : 'This device', here)];
}

Widget _pane(String id) => switch (id) {
  'library' => const LibraryPane(), 'devices' => const DevicesPane(), 'people' => const Padding(padding: EdgeInsets.symmetric(horizontal: 4), child: PeopleGrid()), 'away' => const AwayPane(), 'home' => const HomeItself(), 'player' => const PlayerPane(), 'subtitles' => const SubtitlesPane(), 'channels' => const ChannelsPane(),
  'look' => const LookPane(), 'accounts' => const AccountsPane(), 'backup' => const BackupPane(), 'about' => const AboutPane(), _ => const ServicesSeen(),
};

Widget? _button(BuildContext context, String id) => id == 'library' ? libraryButtons(context) : id == 'services' ? Round('plus', 'Add a service', () => Go.add(context)) : null;

/// The subjects at the left and the chosen one beside them; on phones and upright tablets the subjects alone, and each opens as a page of its own.
/// [page] is the one to begin with. One that somebody else opened by a link or a code asks for the admin's PIN first, when it is the admin's.
class SettingsScreen extends StatefulWidget {
  const SettingsScreen({super.key, this.page = ''});
  final String page;
  @override
  State<SettingsScreen> createState() => _SettingsState();
}

class _SettingsState extends State<SettingsScreen> {
  late String part = widget.page;
  late bool open;

  /// Pages one step further in, on a wide window.
  final further = <(String, Widget, Widget?)>[];

  @override
  void initState() {
    super.initState();
    final lib = LibraryOf.read(context);
    open = part.isEmpty || _partsOf(lib).any((p) => p.$1 == part);
    WidgetsBinding.instance.addPostFrameCallback((_) async {
      if (!mounted) return;
      if (!open) {
        final ok = LibraryOf.read(context).hasPin && await askPin(context);
        if (!mounted) return;
        if (!ok) return Go.back(context);
        setState(() => open = true);
      }
      if (widget.page.isNotEmpty && !_beside) {
        await Navigator.of(context).push(PageRouteBuilder<void>(pageBuilder: (_, _, _) => _Page(widget.page), transitionDuration: Duration.zero));
      }
    });
  }

  bool get _beside => Room.of(context).aside(MediaQuery.sizeOf(context)) && Room.of(context) != Room.phone;

  void _go(String id) {
    if (id == 'remote') return Go.remote(context);
    if (id == 'out') { signOut(context); return; }
    if (id == 'me') { Go.to(context, PersonEdit(LibraryOf.read(context).me)); return; }
    if (_beside) { setState(() { part = id; further.clear(); }); } else { Go.to(context, _Page(id)); }
  }

  @override
  Widget build(BuildContext context) {
    if (!open) return const Scaffold(body: SizedBox.expand());
    final lib = LibraryOf.of(context);
    final parts = _partsOf(lib);
    if (_beside) return PopScope(canPop: further.isEmpty, onPopInvokedWithResult: (done, _) { if (!done && further.isNotEmpty) setState(further.removeLast); }, child: Scaffold(body: Beside(here: 'gear', child: _wide(parts))));
    String now(String id) => switch (id) {
      'services' => lib.services.where((s) => s.on).map((s) => s.name).join(', '), 'people' || 'me' => lib.me.name, 'subtitles' => lib.choice('subtitles', 'Medium'), 'look' => Theme8.one.name, 'about' => version, _ => '',
    };
    return Plain('Settings', children: [Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Column(spacing: 4, children: [
      for (final (i, (over, l)) in _halves(parts).indexed) ...[if (over.isNotEmpty) Over(over, above: i == 0 ? 0 : 22), for (final (id, icon, name) in l) Line(icon, name, value: now(id), onTap: () => _go(id))]]))]);
  }

  Widget _wide(List<(String, String, String)> parts) {
    // The admin's own begin with the services, the others with the first that has a page here.
    final part = this.part.isNotEmpty && _parts.any((p) => p.$1 == this.part) ? this.part : parts.firstWhere((p) => p.$1 != 'me').$1, deep = further.lastOrNull;
    final desk = Room.of(context) == Room.desk, pad = MediaQuery.paddingOf(context), name = deep?.$1 ?? _parts.firstWhere((p) => p.$1 == part).$3, button = deep == null ? _button(context, part) : deep.$3;
    Widget title(String s) => Semantics(header: true, child: Text(s, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(34, 700, const Color(0xFFFFFFFF), 46, -.5)));
    return Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
      SizedBox(width: pad.left + (desk ? 410 : 366), child: SingleChildScrollView(padding: EdgeInsets.fromLTRB(pad.left + 90, pad.top + 40, 0, pad.bottom + 28), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Padding(padding: const EdgeInsets.only(left: 14, bottom: 24), child: title('Settings')),
        for (final (i, (over, l)) in _halves(parts).indexed) ...[if (over.isNotEmpty) Padding(padding: const EdgeInsets.only(left: 18), child: Over(over, above: i == 0 ? 0 : 18)), for (final (id, icon, name) in l) Padding(padding: const EdgeInsets.only(bottom: 2), child: Press(label: name, chosen: id == part, radius: 16, onTap: () => _go(id), child: AnimatedContainer(
          duration: const Duration(milliseconds: 140), height: 52, padding: const EdgeInsets.symmetric(horizontal: 18), decoration: BoxDecoration(color: id == part ? Hue.here : const Color(0x00000000), borderRadius: BorderRadius.circular(16)),
          child: Row(children: [Ic(icon, size: 22, color: id == part ? const Color(0xFFFFFFFF) : Hue.soft), const SizedBox(width: 16), Expanded(child: Text(name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(17, 600)))]))))],
      ]))),
      SizedBox(width: desk ? 70 : 34),
      Expanded(child: SingleChildScrollView(key: ValueKey('$part ${further.length} ${deep?.$1}'), padding: EdgeInsets.fromLTRB(0, pad.top + 40, pad.right + 28, pad.bottom + 40), child: Align(alignment: Alignment.topLeft, child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 760), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        SizedBox(height: 46, child: Row(children: [const SizedBox(width: 20), if (deep != null) ...[Round('left', 'Back', () => setState(further.removeLast)), const SizedBox(width: 18)], Expanded(child: title(name)), if (button != null) ...[button, const SizedBox(width: 20)]])), const SizedBox(height: 28),
        Further(open: (title, page, button) => setState(() => further.add((title, page, button))), shut: () { if (further.isNotEmpty) setState(further.removeLast); }, child: deep?.$2 ?? _pane(part)),
      ]))))),
    ]);
  }
}

/// One subject on a phone.
class _Page extends StatelessWidget {
  const _Page(this.id);
  final String id;
  @override
  Widget build(BuildContext context) => Plain(_parts.firstWhere((p) => p.$1 == id).$3, button: _button(context, id), children: [_pane(id)]);
}
