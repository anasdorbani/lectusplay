import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../care.dart';
import '../data.dart';
import '../home_sync.dart';
import '../look.dart';
import '../parts.dart';
import 'care_parts.dart';
import 'services.dart';
import 'sign_in.dart' show Entry, Turning;

String copyWhy(Copy c) => c.newer ? 'From a newer LectusPlay Home' : !c.good ? 'Damaged' : switch (c.why) {
  'week' => 'By itself', 'update' => c.version.isEmpty ? 'Before an update' : 'Before the update from ${c.version}', 'back' => 'Before another one was put back', 'brought' => 'From a file', _ => 'Made by hand' };

/// Copies of everything that cannot be made again: making one, putting one back, taking one along, bringing one in.
class CopiesPane extends StatefulWidget {
  const CopiesPane({super.key});
  @override
  State<CopiesPane> createState() => _CopiesState();
}

class _CopiesState extends State<CopiesPane> {
  /// Home puts one back and starts anew.
  bool turning = false;

  /// How far a file is on its way, null when none is.
  double? coming;

  Future<void> _back(Copy c, CareNow now) async {
    final lib = LibraryOf.read(context), day = c.made == null ? 'this copy' : inside(dayWords(c.made!, lib.now));
    if (!await askFirst(context, 'Back to $day?', 'Lists, people and what was seen will be as they were then. A copy of today is made first, so you can come back.', 'Put it back') || !mounted) return;
    setState(() => turning = true);
    final began = DateTime.now();
    var words = 'LectusPlay Home did not come back yet. Look at it in a minute.';
    try {
      final before = (await now.care.copies()).back;
      await now.care.putBack(c);
      // It starts anew within itself, and says then how it went.
      while (mounted && DateTime.now().difference(began).inSeconds < 90) {
        await Future<void>.delayed(const Duration(seconds: 1));
        try {
          if ((await now.care.copies()).back case final b? when b != before) { final ok = b.$2; words = ok ? 'Everything is back as it was $day.' : 'It could not be put back. Everything is as it was before.'; break; }
        } on NoHome { /* in a moment */ }
      }
      unawaited(now.care.home.sync().catchError((_) {}));
    } catch (e) { words = careWhy(e); }
    if (!mounted) return;
    setState(() => turning = false);
    say(context, words);
    await now.again();
  }

  Future<void> _take(Copy c, CareNow now) => typed(context, 'Take a copy along', [('A password for the file, 8 characters or more', '', true), ('The same once more', '', true)], (l) async {
    if (l[0].length < 8) return 'At least 8 characters.';
    if (l[0] != l[1]) return 'They are not the same.';
    final ok = await _try(() => now.care.take(c, l[0]));
    return ok;
  }, button: 'Save the file', words: 'It is locked with this password. Without it nobody can open the file, so write it down.');

  static Future<String?> _try(Future<Object?> Function() f) async { try { await f(); return null; } catch (e) { return careWhy(e); } }

  Future<void> _bring(CareNow now) async {
    final CareFile? f;
    try { f = await CareFiles.open(); } catch (_) { if (mounted) say(context, 'The file could not be read.'); return; }
    if (f == null || !mounted) return;
    setState(() => coming = 0);
    String? at;
    try { at = await now.care.bring(f, (p) { if (mounted) setState(() => coming = p); }); } catch (e) { if (mounted) say(context, careWhy(e)); }
    if (!mounted) return;
    setState(() => coming = null);
    if (at == null) return;
    var done = false;
    await typed(context, 'Bring a copy in', [('Its password', '', true)], (l) async {
      final no = await _try(() => now.care.bringEnd(at!, l[0]));
      done = no == null;
      return no;
    }, button: 'Open it', words: 'Leave this empty when the file has none.');
    if (!done || !mounted) return;
    say(context, 'The copy is in the list now. Nothing has changed yet.');
    await now.again();
  }

  Future<void> _folder(Copies s, CareNow now) async {
    await typed(context, 'Kept in', [('A folder on the computer of LectusPlay Home', s.folder, false)], (l) => _try(() => now.care.setCopies(folder: l[0])),
      words: 'Best on another disk. In Docker the folder has to be given to the container first.', gone: s.folder.isEmpty ? '' : 'Use the usual place');
    await now.again();
  }

  Future<void> _one(Copy c, CareNow now) async {
    final lib = LibraryOf.read(context);
    final what = await panel<int>(context, c.made == null ? 'A copy' : whenWords(c.made!, lib.now), (p) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Words('${copyWhy(c)}. ${bytesWords(c.bytes)}.'), const SizedBox(height: 10),
      if (c.good) Line('restart', 'Put it back', onTap: () => Navigator.pop(p, 0)),
      if (c.good) Line('download', 'Take it along', onTap: () => Navigator.pop(p, 1)),
      Line('trash', 'Throw it away', onTap: () => Navigator.pop(p, 2)),
    ]));
    if (!mounted) return;
    if (what == 0) return _back(c, now);
    if (what == 1) return _take(c, now);
    if (what == 2 && await askFirst(context, 'Throw this copy away?', 'It cannot be brought back.', 'Throw it away')) await now.does((care) => care.throwAway(c));
  }

  @override
  Widget build(BuildContext context) => CarePane<Copies>(ask: (c) => c.copies(), build: (context, s, now) {
    final lib = LibraryOf.of(context), last = s.last, best = s.all.where((c) => c.good).firstOrNull;
    if (turning) return const Inside([SizedBox(height: 40), Center(child: Turning()), SizedBox(height: 22), Text('LectusPlay Home puts it back and starts again. This takes a moment.', textAlign: TextAlign.center)]);
    return Inside([
      Words(last == null ? 'There is no copy yet.' : 'The last copy is from ${inside(whenWords(last, lib.now))}.', big: true),
      const SizedBox(height: 8),
      const Words('People, lists, what was seen, and every change you made. The movies themselves are not in it.'),
      if (s.problem.isNotEmpty || !s.there) Padding(padding: const EdgeInsets.only(top: 14), child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
        const Ic('alert', color: Hue.wait), const SizedBox(width: 12), Expanded(child: Text(s.there ? 'The last one by itself could not be made: ${s.problem}' : 'The folder ${s.at} cannot be found.', style: type(16, 500, Hue.wait, 22)))])),
      const SizedBox(height: 22),
      Row(children: [
        Flexible(child: primaryBusy('Make a copy now', now.busy, () => now.does((c) => c.copy(), done: 'A copy was made.'))),
        if (best != null) ...[const SizedBox(width: 12), Round('download', 'Take a copy along', () => _take(best, now), size: 56, inner: 22)],
      ]),
      const SizedBox(height: 20),
      Line('clock', 'By itself, every Sunday', said: 'By itself, every Sunday, ${s.weekly ? 'on' : 'off'}', end: Toggle(s.weekly), onTap: now.busy ? null : () => now.does((c) => c.setCopies(weekly: !s.weekly))),
      On('folder', 'Kept in', () => _folder(s, now), value: s.folder.isEmpty ? 'The usual place' : s.folder.split(RegExp(r'[/\\]')).lastWhere((x) => x.isNotEmpty, orElse: () => s.folder)),
      if (coming case final p?) Padding(padding: const EdgeInsets.symmetric(vertical: 19), child: Semantics(label: 'The copy is on its way', child: Far(p, height: 6, color: Hue.purple)))
      else On('open', 'Bring one from a file', () => _bring(now)),
      if (s.all.isNotEmpty) const Over('Copies'),
      for (final c in s.all) Two(Ic(c.good ? 'sync' : 'alert', color: c.good ? Hue.soft : Hue.wait), c.made == null ? 'A copy' : whenWords(c.made!, lib.now), copyWhy(c), bad: !c.good, onTap: () => _one(c, now), button: c.good ? Pill('Put back', () => _back(c, now)) : null),
      if (s.words.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 18), child: Words(s.words, dim: true)),
    ]);
  });
}

/// The main button of a page, with a turning sign while it works.
Widget primaryBusy(String text, bool busy, VoidCallback onTap, {String? icon = 'plus'}) => MergeSemantics(child: MainButton(text, busy ? null : onTap, icon: icon, busy: busy, height: 56));

/// One [Entry] with its own text, for the sheets here.
class Field extends StatefulWidget {
  const Field(this.name, this.start, this.said, {super.key, this.keyboard = TextInputType.text, this.error, this.hidden = false});
  final String name, start;
  final String? error;
  final bool hidden;
  final TextInputType keyboard;
  final ValueChanged<String> said;
  @override
  State<Field> createState() => _FieldState();
}

class _FieldState extends State<Field> {
  late final text = TextEditingController(text: widget.start);
  @override
  void dispose() { text.dispose(); super.dispose(); }
  @override
  Widget build(BuildContext context) => Entry(widget.name, text, keyboard: widget.keyboard, error: widget.error, hidden: widget.hidden, onChanged: widget.said);
}
