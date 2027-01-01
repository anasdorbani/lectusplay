import 'dart:async';
import 'dart:math';
import 'dart:ui' as ui;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart' hide Step;

import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../portal.dart';
import '../start.dart' show Arriving;
import 'services.dart';

class SignInScreen extends StatefulWidget {
  const SignInScreen({super.key, this.first = false, this.only = false, this.service});

  /// Only the login of a TV service: playlists have their own page (add.dart).
  final bool only;

  /// Changes the login of this one instead of adding one.
  final int? service;

  /// Nothing to go back to: the app has no service yet.
  final bool first;
  @override
  State<SignInScreen> createState() => _SignInState();
}

class _SignInState extends State<SignInScreen> {
  final servers = [TextEditingController()], focus = [FocusNode()];
  final user = TextEditingController(), password = TextEditingController(), link = TextEditingController();
  /// Of the three ways in: an Xtream login, a playlist, or a Stalker portal, which knows a viewer by a MAC address.
  _Way way = _Way.login;
  bool get playlist => way == _Way.playlist;
  bool get portal => way == _Way.portal;

  /// A portal that also has a username shows the fields for it.
  bool named = false;
  bool shown = false;
  final mac = TextEditingController();
  final missing = <Object>{};
  List<Step> steps = const [];
  StreamSubscription<List<Step>>? sub;
  SignIn? _login;

  @override
  void initState() {
    super.initState();
    final l = widget.service == null ? null : LibraryOf.read(context).login(widget.service!);
    if (l == null) return;
    link.text = l.playlist; user.text = l.user; password.text = l.password;
    way = l.playlist.isNotEmpty ? _Way.playlist : isPortal(l.user, l.password) ? _Way.portal : _Way.login;
    if (portal) {
      final at = l.password.indexOf(':');
      named = at > 0;
      mac.text = l.user; user.text = named ? l.password.substring(0, at) : ''; password.text = named ? l.password.substring(at + 1) : '';
    }
    for (final (i, a) in l.addresses.indexed) { i == 0 ? servers[0].text = a : add(a); }
  }

  @override
  void dispose() {
    sub?.cancel();
    for (final c in [...servers, user, password, link, mac]) { c.dispose(); }
    for (final f in focus) { f.dispose(); }
    super.dispose();
  }

  void add([String text = '']) { servers.add(TextEditingController(text: text)); focus.add(FocusNode()); }

  void drop(int i) => setState(() {
    final c = servers.removeAt(i), f = focus.removeAt(i);
    WidgetsBinding.instance.addPostFrameCallback((_) { c.dispose(); f.dispose(); });
  });

  /// A pasted list of addresses becomes one field for each.
  void split(int i, String text) {
    final all = text.split(RegExp(r'[\s,;]+|(?<=.)(?=https?://)')).where((a) => a.isNotEmpty).toList(), first = all.isEmpty ? '' : all.first;
    if (first != text) servers[i].value = TextEditingValue(text: first, selection: TextSelection.collapsed(offset: first.length));
    setState(() {
      missing.remove('server');
      final had = {for (final s in servers) s.text};
      for (final a in all.skip(1)) {
        if (!had.add(a)) continue;
        final free = servers.where((s) => s.text.isEmpty).firstOrNull;
        free == null ? add(a) : free.text = a;
      }
    });
  }

  void start() {
    final addresses = [for (final s in servers) if (s.text.trim().isNotEmpty) s.text.trim()], box = macOf(mac.text);
    setState(() => missing
      ..clear()
      ..addAll(playlist ? [if (link.text.trim().isEmpty) 'link'] : portal ? [if (addresses.isEmpty) 'server', if (box == null) 'mac'] : [if (addresses.isEmpty) 'server', if (user.text.trim().isEmpty) 'user', if (password.text.isEmpty) 'password']));
    if (missing.isNotEmpty) return;
    FocusScope.of(context).unfocus();
    final login = playlist ? SignIn.playlist(link.text.trim())
      : portal ? SignIn.xtream(addresses, box!, named && user.text.trim().isNotEmpty ? '${user.text.trim()}:${password.text}' : '') : SignIn.xtream(addresses, user.text.trim(), password.text);
    steps = const [];
    _login = login;
    setState(() => sub = LibraryOf.read(context).signIn(login, service: widget.service).listen(_show,
      onError: (_) { sub?.cancel(); setState(() { sub = null; steps = [...steps.where((s) => s.done), broken]; }); },
      onDone: () {
        if (!mounted) return;
        setState(() => sub = null);
        if (steps.isEmpty || steps.any((s) => s.failed)) return;
        TextInput.finishAutofillContext();
        Navigator.of(context).popUntil((r) => r.isFirst);
      }));
  }

  /// The first lines may be under the edge of a low window.
  final _steps = GlobalKey();
  void _show(List<Step> l) {
    // HOOK start.dart: the first time, "Who are you?" goes on with what is loading.
    final lib = LibraryOf.read(context), login = _login!;
    if (widget.service == null && Arriving.take(sub!, l, again: () => lib.signIn(login), login: login)) { sub = null; return; }
    final more = l.length > steps.length;
    setState(() => steps = l);
    if (more) WidgetsBinding.instance.addPostFrameCallback((_) { if (_steps.currentContext case final c?) Scrollable.ensureVisible(c, alignmentPolicy: ScrollPositionAlignmentPolicy.keepVisibleAtEnd, duration: const Duration(milliseconds: 200)); });
  }

  void stop() { sub?.cancel(); setState(() { sub = null; steps = const []; }); }

  @override
  Widget build(BuildContext context) {
    final pad = MediaQuery.paddingOf(context), size = MediaQuery.sizeOf(context), big = Room.of(context).big, busy = sub != null;
    Widget gap(double h) => SizedBox(height: h);
    return Scaffold(body: Stack(fit: StackFit.expand, children: [
      const PurpleLight(),
      SingleChildScrollView(
        keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
        padding: EdgeInsets.fromLTRB(pad.left + 20, max(pad.top, big ? ((size.height - 720) / 2).clamp(12.0, 200.0) : 12.0), pad.right + 20, pad.bottom + 32),
        child: Center(child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 440), child: AutofillGroup(child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          ConstrainedBox(constraints: const BoxConstraints(minHeight: 44), child: Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, children: [
            Logo(height: widget.first ? 44 : 26),
            if (!widget.first) Round('remove', 'Close', () => Go.back(context)),
          ])),
          gap(46),
          Semantics(header: true, child: Text(widget.service == null ? 'Add your TV service' : 'Change login', style: type(34, 700, const Color(0xFFFFFFFF), 42, -.5))),
          gap(22),
          Container(height: 52, padding: const EdgeInsets.all(4), decoration: BoxDecoration(color: const Color(0x73000000), borderRadius: BorderRadius.circular(26)), child: Row(children: [_way('Xtream login', _Way.login, busy), if (!widget.only) _way('Playlist link', _Way.playlist, busy), _way('Stalker portal', _Way.portal, busy)])),
          gap(22),
          if (playlist)
            Entry('Playlist link', link, key: const ValueKey('link'), enabled: !busy, keyboard: TextInputType.url, hints: const [AutofillHints.url], error: missing.contains('link') ? 'Paste the link of your playlist' : null, last: true, onDone: start)
          else ...[
            for (final (i, s) in servers.indexed) ...[
              if (i > 0) gap(8),
              Entry(i == 0 ? portal ? 'Portal address' : 'Server address' : '${portal ? 'Portal' : 'Server'} address ${i + 1}', s, key: ObjectKey(s), focus: focus[i], named: i == 0, lines: true, enabled: !busy, keyboard: TextInputType.url, hints: const [AutofillHints.url], onChanged: (v) => split(i, v),
                error: i == 0 && missing.contains('server') ? portal ? 'Type the address of the portal' : 'Type the server address' : null,
                button: i == 0
                  ? Round('plus', 'Add another address', busy ? null : () { setState(add); WidgetsBinding.instance.addPostFrameCallback((_) => focus.last.requestFocus()); }, inner: 22, color: const Color(0x00000000))
                  : Round('remove', 'Remove this address', busy ? null : () => drop(i), inner: 20, color: const Color(0x00000000))),
            ],
            gap(22),
            if (portal) ...[
              Entry('MAC address', mac, key: const ValueKey('mac'), enabled: !busy, last: !named, onDone: named ? null : start, error: missing.contains('mac') ? 'Type the MAC address that your provider knows, such as 00:1A:79:12:34:56' : null),
              if (!named) Padding(padding: const EdgeInsets.only(top: 6), child: Align(alignment: Alignment.centerLeft, child: Press(label: 'It also has a username', onTap: busy ? null : () => setState(() => named = true), radius: 12, child: Padding(padding: const EdgeInsets.symmetric(vertical: 12), child: Text('It also has a username', style: type(15, 600, Hue.lilac)))))),
              if (named) gap(22),
            ],
            if (!portal || named) ...[
            Entry('Username', user, key: const ValueKey('user'), enabled: !busy, hints: const [AutofillHints.username], error: missing.contains('user') ? 'Type your username' : null),
            gap(22),
            Entry('Password', password, key: const ValueKey('password'), enabled: !busy, hidden: !shown, keyboard: shown ? TextInputType.visiblePassword : TextInputType.text, hints: const [AutofillHints.password], error: missing.contains('password') ? 'Type your password' : null, last: true, onDone: start,
              button: Round(shown ? 'eye_off' : 'eye', shown ? 'Hide the password' : 'Show the password', () => setState(() => shown = !shown), inner: 22, color: const Color(0x00000000))),
            ],
          ],
          gap(28),
          busy ? primary('Stop', stop, icon: 'stop') : primary('Sign in', start),
          gap(26),
          Steps(steps, key: _steps),
        ])))),
      ),
    ]));
  }

  Widget _way(String name, _Way to, bool busy) => Expanded(child: Press(label: name, onTap: busy ? null : () => setState(() { way = to; missing.clear(); steps = const []; }), chosen: way == to, radius: 22, child: AnimatedContainer(
    duration: const Duration(milliseconds: 180), curve: Curves.easeOut, alignment: Alignment.center, padding: const EdgeInsets.symmetric(horizontal: 8), decoration: BoxDecoration(color: way == to ? const Color(0xFFFFFFFF) : const Color(0x00FFFFFF), borderRadius: BorderRadius.circular(22)),
    child: FittedBox(fit: BoxFit.scaleDown, child: Text(name, style: type(16, 600, way == to ? Hue.ink : const Color(0xFFFFFFFF)))))));
}

enum _Way { login, playlist, portal }

const broken = Step('That did not work', failed: true, note: 'Look at your connection, then try again.');

/// The purple light behind the top of a screen.
class PurpleLight extends StatelessWidget {
  const PurpleLight({super.key});
  @override
  Widget build(BuildContext context) => RepaintBoundary(child: LayoutBuilder(builder: (_, b) => ClipRect(child: Stack(children: [
    Positioned(left: b.maxWidth * -.4, top: b.maxHeight * -.28, width: b.maxWidth * 1.8, height: b.maxHeight * .6, child: ImageFiltered(
      imageFilter: ui.ImageFilter.blur(sigmaX: 90, sigmaY: 90, tileMode: TileMode.decal),
      child: DecoratedBox(decoration: BoxDecoration(color: Hue.tile.withValues(alpha: .75), borderRadius: BorderRadius.all(Radius.elliptical(b.maxWidth * .9, b.maxHeight * .3)))))),
  ]))));
}

/// A field with its name above it and what is missing under it.
class Entry extends StatefulWidget {
  const Entry(this.name, this.text, {super.key, this.focus, this.button, this.error, this.hints = const [], this.keyboard = TextInputType.text, this.hidden = false, this.named = true, this.last = false, this.lines = false, this.enabled = true, this.onChanged, this.onDone});
  final String name;
  final TextEditingController text;
  final FocusNode? focus;
  final Widget? button;
  final String? error;
  final List<String> hints;
  final TextInputType keyboard;

  /// [lines] lets a long or many-lined paste through, so that it can be split.
  final bool hidden, named, last, lines, enabled;
  final ValueChanged<String>? onChanged;
  final VoidCallback? onDone;
  @override
  State<Entry> createState() => _EntryState();
}

class _EntryState extends State<Entry> {
  bool here = false;
  @override
  Widget build(BuildContext context) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    if (widget.named) ...[ExcludeSemantics(child: Text(widget.name, style: type(14, 600, Hue.soft, 18))), const SizedBox(height: 8)],
    Focus(canRequestFocus: false, skipTraversal: true, onFocusChange: (v) => setState(() => here = v), child: Container(
      constraints: const BoxConstraints(minHeight: 56), padding: const EdgeInsets.fromLTRB(20, 0, 6, 0),
      decoration: BoxDecoration(color: Hue.field, borderRadius: BorderRadius.circular(16)),
      foregroundDecoration: BoxDecoration(borderRadius: BorderRadius.circular(16), border: Border.all(width: 2, color: widget.error != null ? Hue.bad : here ? Hue.lilac : const Color(0x00000000))),
      child: Row(children: [
        Expanded(child: Semantics(label: widget.name, child: TextField(
          controller: widget.text, focusNode: widget.focus, enabled: widget.enabled, obscureText: widget.hidden, autocorrect: false, enableSuggestions: false, textCapitalization: TextCapitalization.none, smartDashesType: SmartDashesType.disabled, smartQuotesType: SmartQuotesType.disabled,
          keyboardType: widget.keyboard, autofillHints: widget.hints, maxLines: widget.lines ? null : 1, textInputAction: widget.last ? TextInputAction.go : TextInputAction.next,
          style: type(17), decoration: const InputDecoration.collapsed(hintText: null).copyWith(contentPadding: const EdgeInsets.symmetric(vertical: 16)), onChanged: widget.onChanged, onSubmitted: (_) => widget.onDone?.call()))),
        ?widget.button,
      ]))),
    if (widget.error != null) Padding(padding: const EdgeInsets.only(top: 8), child: Semantics(liveRegion: true, child: Text(widget.error!, style: type(14, 600, Hue.bad, 18)))),
  ]);
}

/// What was done, what is going on, and what went wrong.
class Steps extends StatelessWidget {
  const Steps(this.steps, {super.key});
  final List<Step> steps;
  @override
  Widget build(BuildContext context) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: 14, children: [
    for (final s in steps) MergeSemantics(child: Row(crossAxisAlignment: s.failed ? CrossAxisAlignment.start : CrossAxisAlignment.center, children: [
      s.done ? const Ic('check', size: 22, color: Hue.good) : s.failed ? const Ic('alert', size: 22, color: Hue.bad) : const Turning(),
      const SizedBox(width: 14),
      if (s.failed) Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, spacing: 3, children: [Text(s.name, style: type(16, 600, Hue.bad)), if (s.note.isNotEmpty) Text(s.note, style: type(15, 500, Hue.bright))]))
      else ...[Expanded(child: Text(s.name, style: type(16, 600))), if (s.note.isNotEmpty) Padding(padding: const EdgeInsets.only(left: 12), child: Text(s.note, style: type(14, 500, Hue.dim)))],
    ])),
  ]);
}

class Turning extends StatefulWidget {
  const Turning({super.key});
  @override
  State<Turning> createState() => _TurningState();
}

class _TurningState extends State<Turning> with SingleTickerProviderStateMixin {
  late final turn = AnimationController(vsync: this, duration: const Duration(milliseconds: 1100))..repeat();
  @override
  void dispose() { turn.dispose(); super.dispose(); }
  @override
  Widget build(BuildContext context) => RotationTransition(turns: turn, child: const Ic('reload', size: 22, color: Hue.lilac));
}
