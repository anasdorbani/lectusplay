import 'dart:async';
import 'dart:math';

import 'package:material_ui/material_ui.dart';

import '../library_admin.dart';
import '../look.dart';
import '../parts.dart';
import 'care_parts.dart';
import 'lib_parts.dart';
import 'sign_in.dart' show Entry, Turning;

/// "Which movie is this?": the titles nobody is sure about, one by one. One press decides and the next comes. With [one] only that one, and true comes back when it was decided.
class NeedScreen extends StatefulWidget {
  const NeedScreen({super.key, this.one});
  final Unsure? one;
  @override
  State<NeedScreen> createState() => _NeedState();
}

class _NeedState extends State<NeedScreen> {
  List<Unsure>? all;
  int at = 0;
  Map<String, String> folders = const {};
  List<FoundTitle>? found;
  String wrong = '';
  bool busy = false;
  final words = TextEditingController();
  Timer? soon;
  int asked = 0;

  @override
  void initState() { super.initState(); unawaited(_begin()); }
  @override
  void dispose() { soon?.cancel(); words.dispose(); super.dispose(); }

  Future<void> _begin() async {
    setState(() => wrong = '');
    final a = adminOf(context);
    unawaited(a.now().then((n) { if (mounted) setState(() => folders = {for (final f in n.folders) f.id: f.name}); }, onError: (_) {}));
    try {
      final l = widget.one != null ? [widget.one!] : await a.unsure();
      if (!mounted) return;
      setState(() { all = l; at = 0; });
      _next();
    } catch (e) { if (mounted) setState(() => wrong = careWhy(e)); }
  }

  void _next() {
    if (at >= all!.length) { say(context, 'Every title is known now'); Navigator.pop(context); return; }
    words.text = all![at].called;
    unawaited(_look());
  }

  Future<void> _look() async {
    soon?.cancel();
    final n = ++asked, x = all![at], w = words.text.trim();
    if (w.isEmpty) return;
    setState(() { found = null; wrong = ''; });
    try {
      final l = await adminOf(context).look(x.id, w);
      if (mounted && n == asked) setState(() => found = l);
    } catch (e) { if (mounted && n == asked) setState(() { found = const []; wrong = careWhy(e); }); }
  }

  Future<void> _done(Future<void> what, String said) async {
    if (busy) return;
    setState(() => busy = true);
    final ok = await doing(context, what, done: said);
    if (!mounted) return;
    setState(() => busy = false);
    if (!ok) return;
    if (widget.one != null) { Navigator.pop(context, true); return; }
    all!.removeAt(at);
    // Those that were put off stay for another day.
    all!.isEmpty || at < all!.length ? _next() : Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) {
    final l = all, x = l == null || at >= l.length ? null : l[at], big = LibPage.big(context), size = MediaQuery.sizeOf(context), many = (l?.length ?? 0) > 1 && widget.one == null;
    final none = x == null ? null : () => _done(adminOf(context).none(x.id), 'It keeps the name of its file');
    final right = [
      if (many) ExcludeSemantics(child: Row(spacing: 7, children: [for (var i = 0; i < min(l!.length, 7); i++) AnimatedContainer(duration: const Duration(milliseconds: 200), width: i == min(at, 6) ? 20 : 7, height: 7, decoration: BoxDecoration(color: i == min(at, 6) ? careWhite : const Color(0x4DFFFFFF), borderRadius: BorderRadius.circular(4)))])),
      if (many && at + 1 < l!.length) Pill('Later', () { at++; _next(); }) else if (widget.one == null && x != null) Pill('Later', () => Navigator.pop(context)),
    ];
    if (x == null) return LibPage('Which one is it?', right: right, [wrong.isEmpty ? const Padding(padding: EdgeInsets.only(top: 60), child: Center(child: Turning())) : Inside([Words(wrong), const SizedBox(height: 16), Align(alignment: Alignment.centerLeft, child: Pill('Try again', _begin))])]);
    final search = Entry('Name, and the year if you know it', words, named: false, last: true, button: const Padding(padding: EdgeInsets.only(right: 14), child: Ic('search', size: 22, color: Hue.soft)), onDone: _look, onChanged: (_) { soon?.cancel(); soon = Timer(const Duration(milliseconds: 700), _look); });
    final about = [if (many) '${at + 1} of ${l!.length}', if (folders[x.folder] case final f?) 'in $f'].join(', ');
    final wide = big && size.width >= 900;
    return PicturesOf((context, of) {
      final still = ClipRRect(borderRadius: BorderRadius.circular(14), child: AspectRatio(aspectRatio: 16 / 9, child: Pic(of(x.picture), width: 440, other: const ColoredBox(color: Color(0x12FFFFFF), child: Center(child: Ic('film', size: 34, color: Hue.dim))))));
      final file = Column(crossAxisAlignment: CrossAxisAlignment.start, spacing: 3, children: [Text(x.file.isEmpty ? x.name : x.file, maxLines: 3, overflow: TextOverflow.ellipsis, style: type(16, 600, careWhite, 21)), if (about.isNotEmpty) Text(about[0].toUpperCase() + about.substring(1), style: type(14, 500, Hue.soft, 19))]);
      final nothing = Padding(padding: const EdgeInsets.only(top: 20), child: Semantics(liveRegion: true, child: Words(wrong.isNotEmpty ? wrong : 'Nothing is called “${words.text.trim()}”. Try another name, as it stands on the cover or in its own language.')));
      final posters = found == null ? const Padding(padding: EdgeInsets.only(top: 60), child: Center(child: Turning())) : found!.isEmpty ? nothing : LayoutBuilder(builder: (_, box) {
        final cols = max(2, box.maxWidth ~/ (wide ? 180 : 160)), gap = wide ? 20.0 : 16.0, w = ((box.maxWidth - gap * (cols - 1)) / cols).floorToDouble();
        return Wrap(spacing: gap, runSpacing: 24, children: [for (final f in found!.take(12)) SizedBox(width: w, child: _One(f, of(f.picture), w, busy ? null : () => _done(adminOf(context).itIs(x.id, f), 'It is ${f.name}${f.year > 0 ? ', ${f.year}' : ''}')))]);
      });
      final no = Pill('None of these', busy ? null : none);
      return LibPage(x.kind == 'show' ? 'Which show is this?' : x.kind == 'movie' ? 'Which movie is this?' : 'Which one is it?', right: right, most: 1220,
        button: wide ? null : Press(label: 'None of these', radius: 28, onTap: busy ? null : none, child: Container(height: 56, alignment: Alignment.center, constraints: BoxConstraints(maxWidth: big ? 320 : double.infinity), decoration: BoxDecoration(color: const Color(0xFF2A2435), borderRadius: BorderRadius.circular(28)), child: Text('None of these', style: type(17, 600)))),
        wide ? [Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          SizedBox(width: min(440, size.width * .3), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [still, const SizedBox(height: 16), file, const SizedBox(height: 26), search, const SizedBox(height: 16), no])),
          const SizedBox(width: 60), Expanded(child: posters)])]
        : [Row(children: [SizedBox(width: 132, child: still), const SizedBox(width: 14), Expanded(child: file)]), const SizedBox(height: 20), search, const SizedBox(height: 20), posters]);
    });
  }
}

/// One of those it could be.
class _One extends StatelessWidget {
  const _One(this.title, this.picture, this.width, this.onTap);
  final FoundTitle title;
  final String picture;
  final double width;
  final VoidCallback? onTap;
  @override
  Widget build(BuildContext context) => Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
    Press(label: [title.name, if (title.year > 0) '${title.year}', if (title.about.isNotEmpty) title.about].join('. '), radius: 12, onTap: onTap, lift: true, child: ClipRRect(borderRadius: BorderRadius.circular(12), child: SizedBox(width: width, height: width * 1.5, child: Pic(picture, width: width, wait: const Pulse(radius: 0), other: ColoredBox(color: const Color(0xFF221B2E), child: Center(child: Padding(padding: const EdgeInsets.all(12), child: Text(title.name, textAlign: TextAlign.center, maxLines: 4, overflow: TextOverflow.ellipsis, style: type(16, 600))))))))),
    const SizedBox(height: 10),
    ExcludeSemantics(child: Text(title.name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(16, 600, careWhite, 21))),
    if (title.year > 0) ExcludeSemantics(child: Text('${title.year}', style: type(14, 500, Hue.soft, 19))),
  ]);
}
