import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../look.dart';
import '../moving.dart';
import '../parts.dart';
import 'care_parts.dart';
import 'devices.dart' show homeOf;
import 'lib_parts.dart';
import 'moving_run.dart';
import 'moving_who.dart';
import 'services.dart';
import 'sign_in.dart' show Entry, Turning;

/// "Bring everything from": a whole household comes over from another server. Its address, and who its admin is; nothing is changed there.
class MovingScreen extends StatefulWidget {
  const MovingScreen({super.key});
  @override
  State<MovingScreen> createState() => _MovingState();
}

class _MovingState extends State<MovingScreen> {
  // Plex waits until its terms are read; the calls know it.
  static const _kinds = [('jellyfin', 'Jellyfin', Color(0xFF7A6BE0), 'jellyfin.local:8096'), ('emby', 'Emby', Color(0xFF52B54B), 'emby.local:8096')];
  late final m = Moving(homeOf(LibraryOf.read(context)));
  final address = TextEditingController(), name = TextEditingController(), password = TextEditingController();
  int kind = 0;
  OldServer? server;
  String wrong = '', no = '';
  bool looking = false, busy = false, hidden = true, begun = false;
  Timer? soon, asks;
  int asked = 0;

  /// What to type into an app that is signed in there.
  String code = '';

  @override
  void initState() { super.initState(); unawaited(_was()); }
  @override
  void dispose() { soon?.cancel(); asks?.cancel(); for (final c in [address, name, password]) { c.dispose(); } super.dispose(); }

  /// One that is on its way, or that ended while nobody looked, comes first.
  Future<void> _was() async {
    try {
      final s = await m.state();
      if (!mounted) return;
      if (s.on || s.done || s.why.isNotEmpty) { unawaited(Navigator.of(context).pushReplacement(MaterialPageRoute<void>(builder: (_) => const MovingRun()))); return; }
    } catch (e) { if (mounted) no = careWhy(e); }
    if (mounted) setState(() => begun = true);
  }

  void _typed(String s) {
    soon?.cancel(); asks?.cancel(); asked++;
    setState(() { server = null; wrong = ''; code = ''; looking = false; });
    if (s.trim().isNotEmpty) soon = Timer(const Duration(milliseconds: 800), _look);
  }

  Future<bool> _look() async {
    soon?.cancel();
    if (server != null) return true;
    if (address.text.trim().isEmpty) { setState(() => wrong = 'Where is it?'); return false; }
    final n = ++asked;
    setState(() { looking = true; wrong = ''; });
    try {
      final s = await m.look(address.text.trim());
      if (!mounted || n != asked) return false;
      final at = _kinds.indexWhere((k) => k.$1 == s.kind);
      setState(() { looking = false; if (at < 0) { wrong = 'This is ${s.called}. It cannot be brought over yet.'; } else { server = s; kind = at; } });
      return at >= 0;
    } catch (e) { if (mounted && n == asked) setState(() { looking = false; wrong = careWhy(e); }); return false; }
  }

  Future<void> _on() async {
    if (busy) return;
    setState(() { busy = true; no = ''; });
    try {
      if (await _look()) {
        if (name.text.trim().isEmpty) throw const _Say('Who is its admin?');
        await m.login(name.text.trim(), password.text);
        password.clear();
        if (mounted) await _in();
      }
    } on _Say catch (e) { no = e.words; } catch (e) { no = careWhy(e); }
    if (mounted) setState(() => busy = false);
  }

  Future<void> _in() async {
    asks?.cancel();
    final began = await Navigator.of(context).push(MaterialPageRoute<bool>(builder: (_) => const WhoScreen()));
    if (!mounted) return;
    if (began ?? false) { unawaited(Navigator.of(context).pushReplacement(MaterialPageRoute<void>(builder: (_) => const MovingRun()))); return; }
    setState(() => code = '');
  }

  /// Quick Connect: a code instead of a password.
  Future<void> _code() async {
    setState(() { busy = true; no = ''; });
    try {
      final c = await m.code();
      if (!mounted) return;
      setState(() => code = c);
      asks?.cancel();
      asks = Timer.periodic(const Duration(seconds: 2), (t) async {
        try { if (await m.coded() && mounted && t.isActive) { t.cancel(); await _in(); } }
        catch (e) { t.cancel(); if (mounted) setState(() { code = ''; no = careWhy(e); }); }
      });
    } catch (e) { no = careWhy(e); }
    if (mounted) setState(() => busy = false);
  }

  @override
  Widget build(BuildContext context) {
    final big = LibPage.big(context), s = server;
    if (!begun) return const LibPage('Bring everything from', [Padding(padding: EdgeInsets.only(top: 60), child: Center(child: Turning()))], glow: true);
    final found = looking ? const SizedBox(width: 44, height: 44, child: Center(child: Turning())) : s == null ? null : Padding(padding: const EdgeInsets.only(right: 14), child: Semantics(liveRegion: true, child: Row(mainAxisSize: MainAxisSize.min, spacing: 8, children: [const Dot(Health.good), Text('Found', style: type(14, 500, Hue.bright))])));
    return LibPage('Bring everything from', glow: true, most: 640, note: 'Nothing is changed or deleted there.',
      button: busy ? SizedBox(height: big ? 52 : 56, width: big ? 110 : null, child: const Center(child: Turning())) : primary('Go on', _on, height: big ? 52 : 56), [
        Tiles([for (final (_, n, c, _) in _kinds) (Container(width: 16, height: 16, decoration: BoxDecoration(shape: BoxShape.circle, color: c)), n)], (i) => setState(() => kind = i), chosen: kind, columns: big ? 3 : 2, high: 92),
        const SizedBox(height: 26),
        Entry('Address', address, keyboard: TextInputType.url, error: wrong.isEmpty ? null : wrong, button: found, enabled: !busy, onChanged: _typed),
        if (s == null && wrong.isEmpty) Padding(padding: const EdgeInsets.only(top: 8), child: Text('Such as ${_kinds[kind].$4}', style: type(14, 500, Hue.dim, 19))),
        if (s != null && s.name.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 8), child: Text('${s.called}, “${s.name}”', style: type(14, 500, Hue.soft, 19))),
        const SizedBox(height: 20),
        if (code.isEmpty) ...[
          Entry('Name of its admin', name, hints: const [], enabled: !busy, error: no.isEmpty ? null : no), const SizedBox(height: 20),
          Entry('Password', password, hidden: hidden, last: true, enabled: !busy, onDone: _on, button: Round(hidden ? 'eye' : 'eye_off', hidden ? 'Show the password' : 'Hide the password', () => setState(() => hidden = !hidden), color: careClear, inner: 20)),
          if (s?.code ?? false) Padding(padding: const EdgeInsets.only(top: 14), child: Align(alignment: Alignment.centerLeft, child: Pill('With a code instead', busy ? null : _code))),
        ] else MergeSemantics(child: Column(crossAxisAlignment: CrossAxisAlignment.start, spacing: 8, children: [
          Text(code, style: type(40, 700, careWhite, 50, 4)),
          Words('Type this into an app of ${s?.called ?? 'the server'} where its admin is signed in: Quick Connect, in the profile.'),
        ])),
      ]);
  }
}

class _Say implements Exception { const _Say(this.words); final String words; }
