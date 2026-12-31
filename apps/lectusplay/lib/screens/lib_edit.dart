import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../care.dart' show mayCare;
import '../data.dart';
import '../library_admin.dart';
import '../look.dart';
import '../parts.dart';
import 'care_guests.dart' show sharedOf;
import 'care_parts.dart';
import 'devices.dart' show homeOf;
import 'lib_need.dart';
import 'lib_parts.dart';
import 'lib_picture.dart';
import 'lib_same.dart';
import 'sign_in.dart' show Entry, Turning;

/// The number a title has in the library of Home, for whoever may change it there; else null.
String? changedAt(Library lib, Item item) => mayCare(lib, homeOf(lib)) ? sharedOf(lib, item) : null;

/// "Change": what a title is called and what is said of it. What somebody wrote here is never overwritten, and has a way back. True comes back when something changed.
class ChangeScreen extends StatefulWidget {
  const ChangeScreen(this.item, this.id, {super.key});
  final Item item;
  final String id;
  @override
  State<ChangeScreen> createState() => _ChangeState();
}

class _ChangeState extends State<ChangeScreen> {
  static const _fields = ['name', 'year', 'about', 'genres', 'age'];
  final text = {for (final f in _fields) f: TextEditingController()};
  late String id = widget.id;
  Known? known;
  String wrong = '', yearWrong = '';
  bool busy = false, changed = false;

  @override
  void initState() { super.initState(); unawaited(_load()); }
  @override
  void dispose() { for (final c in text.values) { c.dispose(); } super.dispose(); }

  /// What was typed and not saved yet stays when it is asked again.
  Future<void> _load() async {
    setState(() => wrong = '');
    try {
      final k = await adminOf(context).item(id);
      if (!mounted) return;
      for (final f in _fields) { if (known == null || text[f]!.text == known!.text(f)) text[f]!.text = k.text(f); }
      setState(() => known = k);
    } catch (e) { if (mounted) setState(() => wrong = careWhy(e)); }
  }

  Map<String, Object?> _new() {
    final k = known!, o = <String, Object?>{};
    for (final f in _fields) {
      final s = text[f]!.text.trim();
      if (s == k.text(f)) continue;
      o[f] = s.isEmpty ? null : switch (f) { 'year' => int.tryParse(s) ?? 0, 'genres' => [for (final g in s.split(',')) if (g.trim().isNotEmpty) g.trim()], _ => s };
    }
    return o;
  }

  Future<void> _save() async {
    if (known == null || busy) return;
    final o = _new(), year = o['year'] as int?;
    if (year != null && (year < 1870 || year > 2100)) { setState(() => yearWrong = 'This is no year.'); return; }
    if (o.isEmpty) { Navigator.pop(context, changed); return; }
    setState(() { busy = true; yearWrong = ''; });
    final ok = await doing(context, adminOf(context).say(id, o), done: 'Saved');
    if (!mounted) return;
    setState(() => busy = false);
    if (ok) Navigator.pop(context, true);
  }

  /// As it was before somebody changed it.
  Future<void> _back(String field) async {
    if (busy) return;
    setState(() => busy = true);
    if (await doing(context, adminOf(context).say(id, {field: null})) && mounted) { text[field]!.text = known!.text(field); changed = true; await _load(); }
    if (mounted) setState(() => busy = false);
  }

  Future<void> _other(Widget page) async {
    final did = await Navigator.of(context, rootNavigator: true).push(MaterialPageRoute<bool>(builder: (_) => page));
    if (did != true || !mounted) return;
    changed = true;
    // Another title now: nothing that was typed counts.
    if (page is NeedScreen) known = null;
    await _load();
  }

  Future<void> _same(Future<bool> did) async { if (await did && mounted) Navigator.pop(context, true); }

  @override
  Widget build(BuildContext context) {
    final k = known, big = LibPage.big(context), show = widget.item.kind == Kind.show;
    if (k == null) return LibPage('Change', [wrong.isEmpty ? const Padding(padding: EdgeInsets.only(top: 60), child: Center(child: Turning())) : Column(crossAxisAlignment: CrossAxisAlignment.start, spacing: 16, children: [Words(wrong), Pill('Try again', _load)])]);
    Widget field(String f, String name, {TextInputType keys = TextInputType.text, String error = ''}) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Entry(name, text[f]!, lines: f == 'about', keyboard: f == 'about' ? TextInputType.multiline : keys, error: error.isEmpty ? null : error, enabled: !busy, onChanged: (_) => setState(() {})),
      if (k.byHand(f)) Align(alignment: Alignment.centerLeft, child: Press(label: 'Changed by you. As it was', space: 6, onTap: () => _back(f), child: Padding(padding: const EdgeInsets.only(top: 8, bottom: 2), child: Row(mainAxisSize: MainAxisSize.min, spacing: 8, children: [Flexible(child: Text('Changed by you', style: type(13, 500, Hue.soft, 18))), const Ic('back', size: 16)])))),
    ]);
    final small = [field('name', 'Name'), field('year', 'Year', keys: TextInputType.number, error: yearWrong)], kinds = [Expanded(flex: big ? 3 : 2, child: field('genres', 'Kind')), SizedBox(width: big ? 18 : 12), Expanded(child: field('age', 'From age'))];
    final poster = PicturesOf((context, of) => Press(label: 'Another picture', radius: 14, onTap: () => _other(PictureScreen(id)), child: ClipRRect(borderRadius: BorderRadius.circular(14), child: AspectRatio(aspectRatio: 2 / 3, child: Stack(fit: StackFit.expand, children: [
      Pic(of(k.picture), width: 260, other: Container(color: const Color(0xFF221B2E), alignment: Alignment.center, padding: const EdgeInsets.all(12), child: Text(k.text('name'), textAlign: TextAlign.center, style: type(17, 600)))),
      Positioned(right: 10, bottom: 10, child: Container(width: 44, height: 44, alignment: Alignment.center, decoration: const BoxDecoration(color: Hue.shade, shape: BoxShape.circle), child: const Ic('pencil', size: 20))),
    ])))));
    final rest = [
      field('about', 'Story'), SizedBox(height: big ? 20 : 18), Row(crossAxisAlignment: CrossAxisAlignment.start, children: kinds), SizedBox(height: big ? 22 : 18),
      On('search', show ? 'Not the right show?' : 'Not the right movie?', () => _other(NeedScreen(one: Unsure({...k.raw, 'file': k.files.firstOrNull?.way ?? ''})))),
      On('join', 'Join with another title', () => _same(joinWith(context, widget.item, id))),
      if (!show && k.files.length > 1) On('part', 'Take apart', () => _same(takeApart(context, k)), value: '${k.files.length} files')
      else if (k.raw['joined'] == true) Two(const Ic('part', color: Hue.soft), 'Take apart', 'Several shows were joined to this one', onTap: () async { if (await doing(context, adminOf(context).part(id), done: 'They stand alone again') && context.mounted) Navigator.pop(context, true); }),
    ];
    final save = MergeSemantics(child: MainButton('Save', _save, icon: null, height: big ? 46 : 44, size: 16, busy: busy));
    return PopScope(canPop: !changed, onPopInvokedWithResult: (done, _) { if (!done) Navigator.pop(context, true); }, child: LibPage('Change', right: [save], most: 1000, head: big, big
      ? [Row(crossAxisAlignment: CrossAxisAlignment.start, children: [SizedBox(width: 240, child: poster), const SizedBox(width: 48), Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Row(crossAxisAlignment: CrossAxisAlignment.start, children: [Expanded(flex: 3, child: small[0]), const SizedBox(width: 18), Expanded(child: small[1])]), const SizedBox(height: 20), ...rest]))])]
      : [const SizedBox(height: 14), Row(crossAxisAlignment: CrossAxisAlignment.start, children: [SizedBox(width: 116, child: poster), const SizedBox(width: 16), Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: 14, children: small))]), const SizedBox(height: 18), ...rest]));
  }
}

/// Opens it, and what was changed is asked anew.
Future<bool> changeTitle(BuildContext context, Item item, String id) async => await Navigator.of(context, rootNavigator: true).push(MaterialPageRoute<bool>(builder: (_) => ChangeScreen(item, id))) ?? false;
