import 'dart:async';
import 'dart:math';

import 'package:file_picker/file_picker.dart';
import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../library_admin.dart';
import '../look.dart';
import '../parts.dart';
import 'care_parts.dart';
import 'lib_parts.dart';
import 'sign_in.dart' show Turning;

/// The pictures a title can have: the poster, the wide one and its drawn name. A press chooses; one of your own is brought from this device.
class PictureScreen extends StatefulWidget {
  const PictureScreen(this.id, {super.key});
  final String id;

  /// A picture of this device: its bytes, or null. Tests put something else in its place.
  static Future<Uint8List?> Function() open = () async => (await FilePicker.pickFile(type: FileType.image))?.readAsBytes();
  @override
  State<PictureScreen> createState() => _PictureState();
}

class _PictureState extends State<PictureScreen> {
  static const _tabs = [('poster', 'Poster'), ('backdrop', 'Wide picture'), ('logo', 'Logo')];
  int tab = 0;
  final got = <String, List<LibPicture>>{};
  String wrong = '';
  bool busy = false, changed = false;

  @override
  void initState() { super.initState(); unawaited(_load()); }

  Future<void> _load() async {
    final kind = _tabs[tab].$1;
    setState(() => wrong = '');
    try { final l = await adminOf(context).pictures(widget.id, kind); if (mounted) setState(() => got[kind] = l); }
    catch (e) { if (mounted && kind == _tabs[tab].$1) setState(() => wrong = careWhy(e)); }
  }

  Future<void> _use(Future<void> Function(LibraryAdmin a) what) async {
    if (busy) return;
    setState(() => busy = true);
    if (await doing(context, what(adminOf(context)))) { changed = true; if (mounted) await _load(); }
    if (mounted) setState(() => busy = false);
  }

  Future<void> _own() async {
    final Uint8List? b;
    try { b = await PictureScreen.open(); } catch (_) { if (mounted) say(context, 'This picture cannot be read.'); return; }
    if (b == null || !mounted) return;
    if (b.length > 20 << 20) return say(context, 'This picture is too large. 20 MB are the most.');
    await _use((a) => a.bring(widget.id, _tabs[tab].$1, b!));
  }

  @override
  Widget build(BuildContext context) {
    final big = LibPage.big(context), kind = _tabs[tab].$1, l = got[kind], shape = switch (kind) { 'poster' => 2 / 3, 'backdrop' => 16 / 9, _ => 2.0 }, credit = l?.where((p) => p.chosen && p.credit.isNotEmpty).firstOrNull?.credit;
    final tabs = Wrap(spacing: big ? 34 : 22, runSpacing: 6, children: [for (final (i, (_, name)) in _tabs.indexed) Semantics(selected: i == tab, child: Press(label: name, space: 6, onTap: () { if (i == tab) return; setState(() => tab = i); unawaited(_load()); }, child: Text(name, style: type(big ? 34 : 24, 700, i == tab ? careWhite : const Color(0x73FFFFFF), big ? 44 : 32, -.4))))]);
    return PopScope(canPop: !changed, onPopInvokedWithResult: (done, _) { if (!done) Navigator.pop(context, true); }, child: LibPage('Pictures', head: false, most: 1220, [
      Padding(padding: EdgeInsets.only(top: big ? 24 : 14, bottom: big ? 28 : 20), child: tabs),
      if (wrong.isNotEmpty) Column(crossAxisAlignment: CrossAxisAlignment.start, spacing: 16, children: [Words(wrong), Pill('Try again', _load)])
      else if (l == null) const Padding(padding: EdgeInsets.only(top: 60), child: Center(child: Turning()))
      else PicturesOf((context, of) => LayoutBuilder(builder: (_, box) {
        final gap = big ? 20.0 : 14.0, cols = max(kind == 'poster' ? 2 : 1, box.maxWidth ~/ (kind == 'poster' ? (big ? 186 : 150) : big ? 320 : 280)), w = ((box.maxWidth - gap * (cols - 1)) / cols).floorToDouble();
        Widget cell(Widget child, String label, bool? on, VoidCallback? tap) => Press(label: label, chosen: on, radius: 14, onTap: tap, child: Container(width: w, height: w / shape, foregroundDecoration: on != true ? null : BoxDecoration(borderRadius: BorderRadius.circular(14), border: Border.all(color: careWhite, width: 3)), child: ClipRRect(borderRadius: BorderRadius.circular(14), child: child)));
        return Wrap(spacing: gap, runSpacing: gap, children: [
          for (final (i, p) in l.indexed) cell(ColoredBox(color: const Color(0x12FFFFFF), child: Padding(padding: EdgeInsets.all(kind == 'logo' ? 18 : 0), child: Pic(of(p.show), width: w, clear: kind == 'logo', wait: const Pulse(radius: 0), other: const Center(child: Ic('image', color: Hue.dim))))), 'Picture ${i + 1}${p.chosen ? ', chosen' : ''}', p.chosen, p.chosen || busy ? null : () => _use((a) => a.choose(widget.id, kind, p))),
          cell(Container(color: const Color(0x12FFFFFF), alignment: Alignment.center, child: Column(mainAxisSize: MainAxisSize.min, spacing: 10, children: [busy ? const Turning() : const Ic('plus', size: 28), Text('Your own', style: type(16, 600))])), 'Your own', null, busy ? null : _own),
        ]);
      })),
      if (credit != null) Padding(padding: const EdgeInsets.only(top: 22), child: Text(credit, style: type(13, 500, Hue.dim, 18))),
    ]));
  }
}
