import 'dart:async';
import 'dart:math';

import 'package:material_ui/material_ui.dart' hide Step;

import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../limits.dart' show Limits;
import '../people.dart' show People;
import '../setup.dart';
import '../shares.dart';
import 'admin.dart' show ServicesSeen;
import 'devices.dart' show homeOf;
import 'kinds.dart'; // sources agent: what each kind shows
import 'sign_in.dart';

class ServicesScreen extends StatelessWidget {
  const ServicesScreen({super.key});
  @override
  Widget build(BuildContext context) => Plain('TV services', button: Round('plus', 'Add a service', () => Go.add(context)), children: const [ServicesSeen()]);
}

/// Every service with all that can be done to it, without a title, to stand inside Settings.
class ServicesPane extends StatelessWidget {
  const ServicesPane({super.key, this.only});

  /// Just this one, on a page of its own (screens/admin.dart).
  final int? only;

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context);
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      ListenableBuilder(listenable: Updates.one, builder: (context, _) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        for (final (i, s) in lib.services.where((s) => only == null || s.id == only).indexed) ...[
          if (i > 0) const Rule(26, 22),
          Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: _service(context, lib, s)),
        ],
      ])),
      if (lib.services.isNotEmpty && only == null) const Rule(28, 14),
      if (only == null) Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Line('timer', 'Update by itself', value: lib.choice('often', 'Every day'), onTap: () async {
        final v = await pick(context, 'Update by itself', const ['Every 6 hours', 'Every 12 hours', 'Every day', 'Every week', 'Off'], lib.choice('often', 'Every day'));
        if (v != null) lib.choose('often', v);
      })),
    ]);
  }

  Widget _service(BuildContext context, Library lib, Service s) {
    final steps = Updates.one.steps[s.id], busy = Updates.one.busy(s.id), more = lib as Setup, own = more.guideLink(s.id), change = s.change(context);
    Widget fact(String icon, int n) => Row(mainAxisSize: MainAxisSize.min, children: [Ic(icon, size: 18, color: Hue.soft), const SizedBox(width: 6), Text(thousands(n), style: type(14, 600, Hue.soft, 18))]);
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: 6, children: [
      ConstrainedBox(constraints: const BoxConstraints(minHeight: 48), child: Row(children: [
        Expanded(child: Semantics(header: true, child: Text(s.name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(22, 700, s.on ? const Color(0xFFFFFFFF) : Hue.soft)))),
        const SizedBox(width: 12),
        Press(label: 'Use ${s.name}, ${s.on ? 'on' : 'off'}', radius: 22, onTap: () => lib.use(s.id, !s.on), child: Padding(padding: const EdgeInsets.symmetric(vertical: 6), child: Toggle(s.on))),
      ])),
      KindLine(s),
      if (!s.on) Text(s.off, style: type(15, 500, Hue.dim))
      else ...[
        Padding(padding: const EdgeInsets.only(bottom: 8), child: MergeSemantics(child: Wrap(spacing: 18, runSpacing: 6, children: [
          if (s.channels > 0) fact('tv', s.channels), if (s.movies > 0) fact('film', s.movies), if (s.shows > 0) fact('shows', s.shows)]))),
        if (s.kind != 'link') Column(children: [Line('reload', 'Update now', value: busy || s.updated == null ? '' : ago(lib.now.difference(s.updated!)), onTap: busy ? null : () => Updates.one.start(lib, s.id),
          button: busy ? Transform.translate(offset: const Offset(14, 0), child: Row(mainAxisSize: MainAxisSize.min, children: [
            Round('restart', 'Start again', () => Updates.one.start(lib, s.id), color: const Color(0x00000000)), Round('stop', 'Stop the update', () => Updates.one.stop(s.id), color: const Color(0x00000000))])) : null),
        AnimatedSize(duration: const Duration(milliseconds: 220), curve: Curves.easeOut, alignment: Alignment.topCenter, child: steps == null ? const SizedBox(width: double.infinity) : Padding(padding: const EdgeInsets.fromLTRB(40, 2, 0, 12), child: Steps(steps)))]),
        if (s.hasAddresses) Line('server', 'Addresses', said: 'Addresses', onTap: () => _addresses(context, s), end: ExcludeSemantics(child: Row(mainAxisSize: MainAxisSize.min, spacing: 6, children: [for (final a in s.addresses.take(6)) Dot(a.health)]))),
        if (s.subscribed) Line('calendar', 'Guide link', value: own.isEmpty ? 'From the service' : 'Own', onTap: () => _guide(context, more, s, own)),
        if (s.subscribed) Line('check_list', 'Languages and categories', onTap: () => Go.to(context, SortsScreen(s))),
        if (lib case final Limits l when lib is Shares && Shares.can(homeOf(lib), s)) ...[
          if ((lib as Shares).shares(l.sidOf(s.id)) case final on) Line('users', 'One stream for everyone', said: 'One stream for everyone, ${on ? 'on' : 'off'}', end: Toggle(on), onTap: () => (lib as Shares).share(l.sidOf(s.id), !on)),
          Padding(padding: const EdgeInsets.fromLTRB(40, 0, 0, 10), child: Text('Whoever watches the same channel shares it through your Home. Only if your service allows it.', style: type(14, 500, Hue.dim, 20))),
        ],
        Line('tag', 'Name', value: s.name, onTap: () => typed(context, 'Name', [('Name', s.name, false)], (l) async { more.rename(s.id, l.first); return null; })),
        if (change case (final icon, final name, final go)) Line(icon, name, onTap: go),
        Line('trash', 'Remove', onTap: () async {
          if (await sure(context, 'Remove ${s.name}?', s.gone, 'Remove')) { Updates.one.stop(s.id); lib.remove(s.id); }
        }),
      ],
    ]);
  }

  static Future<void> _guide(BuildContext context, Setup lib, Service s, String own) => typed(context, 'Guide link', [('XMLTV address', own, false)], (l) => lib.useGuide(s.id, l.first.trim()), keyboard: TextInputType.url,
    gone: own.isEmpty ? '' : 'Use the one from the service');

  void _addresses(BuildContext context, Service s) {
    final asked = LibraryOf.read(context).addresses(s.id);
    panel<void>(context, 'Addresses', (_) => FutureBuilder(future: asked, builder: (c, now) {
      final lib = LibraryOf.of(c), more = lib as Setup, all = now.data ?? s.addresses, used = more.addressNow(s.id), fast = more.fastest(s.id);
      return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        for (final a in all) Line(null, a.url.replaceFirst(RegExp('^https?://'), ''), lead: Dot(now.hasData ? a.health : Health.wait), chosen: a.url == used, onTap: all.length < 2 ? null : () => more.useAddress(s.id, a.url),
          value: !now.hasData ? 'Checking' : switch (a.health) { Health.good => a.ms == null ? 'Works' : '${a.ms} ms', Health.wait => 'Checking', Health.bad => 'Not working', Health.unknown => '' },
          end: a.url == used && all.length > 1 ? const Ic('check', size: 22, color: Hue.lilac) : null),
        if (all.length > 1) ...[const Rule(8, 8), Line('speed', 'Use the fastest', said: 'Use the fastest, ${fast ? 'on' : 'off'}', end: Toggle(fast), onTap: () => more.useFastest(s.id, !fast))],
      ]);
    }));
  }
}

/// What a service has, by language and by kind of channel, to leave out what nobody here watches. Single categories open below.
class SortsScreen extends StatefulWidget {
  const SortsScreen(this.service, {super.key});
  final Service service;
  @override
  State<SortsScreen> createState() => _SortsState();
}

class _SortsState extends State<SortsScreen> {
  List<Sort>? all;
  final find = TextEditingController();
  String words = '';
  bool single = false;
  int kind = 0;
  static const _none = 'Other';

  @override
  void initState() {
    super.initState();
    (LibraryOf.read(context) as Setup).sorts(widget.service.id).then((l) { if (mounted) setState(() { all = l; kind = l.any((s) => s.kind == 0) ? 0 : l.firstOrNull?.kind ?? 0; }); }, onError: (_) { if (mounted) setState(() => all = const []); });
  }

  @override
  void dispose() { find.dispose(); super.dispose(); }

  /// The languages, or the kinds of channels, with the largest first.
  static List<(String, List<Sort>)> _by(Iterable<Sort> l, Iterable<String> Function(Sort) of) {
    final m = <String, List<Sort>>{};
    for (final s in l) { for (final k in of(s)) { (m[k] ??= []).add(s); } }
    int n(List<Sort> l) => l.fold(0, (a, s) => a + s.count);
    return [for (final e in m.entries) (e.key, e.value)]..sort((a, b) => a.$1 == _none ? 1 : b.$1 == _none ? -1 : n(b.$2).compareTo(n(a.$2)));
  }

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context) as Setup, out = lib.leftOut, l = [for (final s in all ?? const <Sort>[]) if (!s.adult || (LibraryOf.of(context) as People).adult) s];
    final pad = MediaQuery.paddingOf(context), any = l.any((s) => out.contains(s.key));
    Widget row(String name, List<Sort> of) {
      final on = of.any((s) => !out.contains(s.key));
      return Line(null, name, value: thousands(of.fold(0, (a, s) => a + s.count)), said: '$name, ${on ? 'on' : 'off'}', end: Toggle(on), onTap: () => lib.leaveOut({for (final s in of) s.key: on}));
    }
    Widget head(String s) => Padding(padding: const EdgeInsets.only(top: 18, bottom: 4), child: Semantics(header: true, child: Text(s, style: type(20, 700))));
    final kinds = {for (final s in l) s.kind}.toList()..sort(), seen = [for (final s in l) if (s.kind == kind && s.name.toLowerCase().contains(words)) s];
    final top = <Widget>[
      Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, children: [Round('left', 'Back', () => Go.back(context)), if (any) Pill('Keep everything', () => lib.leaveOut({for (final s in l) s.key: false}))]),
      Padding(padding: const EdgeInsets.fromLTRB(0, 14, 0, 4), child: Semantics(header: true, child: Text('What do you watch?', style: type(34, 700, const Color(0xFFFFFFFF), 42, -.5)))),
      if (all == null) const Padding(padding: EdgeInsets.only(top: 40), child: Center(child: Turning()))
      else if (l.isEmpty) Padding(padding: const EdgeInsets.only(top: 12), child: Text('This service has no categories.', style: type(16, 500, Hue.soft)))
      else ...[
        head('Languages'),
        for (final (n, of) in _by(l, (s) => [s.language.isEmpty ? _none : s.language])) row(n, of),
        if (_by(l.where((s) => s.kind == 0), (s) => s.groups) case final g when g.isNotEmpty) ...[head('Channels'), for (final (n, of) in g) row(n, of)],
        const Rule(16, 8),
        Line('check_list', 'Single categories', end: AnimatedRotation(turns: single ? .5 : 0, duration: const Duration(milliseconds: 180), child: const Ic('down', size: 22, color: Hue.soft)), onTap: () => setState(() => single = !single)),
        if (single) ...[
          const SizedBox(height: 8),
          if (kinds.length > 1) Wrap(spacing: 8, runSpacing: 8, children: [for (final k in kinds) Pill(const ['Channels', 'Movies', 'Shows'][k], () => setState(() => kind = k), on: k == kind)]),
          const SizedBox(height: 14),
          Entry('Search', find, named: false, button: const Padding(padding: EdgeInsets.only(right: 12), child: Ic('search', size: 22, color: Hue.soft)), onChanged: (v) => setState(() => words = v.trim().toLowerCase())),
          const SizedBox(height: 8),
        ],
      ],
    ];
    return Scaffold(body: LayoutBuilder(builder: (context, box) {
      final side = max(20.0 + max(pad.left, pad.right), (box.maxWidth - 640) / 2 + 20);
      return CustomScrollView(slivers: [
        SliverPadding(padding: EdgeInsets.fromLTRB(side, max(pad.top, Room.of(context).big ? 34 : 12), side, 0), sliver: SliverList.list(children: top)),
        // There can be thousands.
        SliverPadding(padding: EdgeInsets.fromLTRB(side, 0, side, pad.bottom + 32), sliver: SliverList.builder(itemCount: single ? seen.length : 0, itemBuilder: (_, i) => row(seen[i].name, [seen[i]]))),
      ]);
    }));
  }
}

/// Updates go on when the screen is left.
class Updates extends ChangeNotifier {
  static final one = Updates();
  final steps = <int, List<Step>>{};
  final _subs = <int, StreamSubscription<List<Step>>>{};
  bool busy(int id) => _subs.containsKey(id);

  void start(Library lib, int id) {
    _subs[id]?.cancel();
    steps[id] = const [];
    _subs[id] = lib.update(id).listen((l) { steps[id] = l; notifyListeners(); }, onError: (_) { steps[id] = [...?steps[id]?.where((s) => s.done), broken]; _end(id); }, onDone: () => _end(id));
    notifyListeners();
  }

  void _end(int id) {
    _subs.remove(id)?.cancel();
    notifyListeners();
    if (steps[id]?.any((s) => s.failed) ?? false) return;
    Timer(const Duration(seconds: 3), () { if (!busy(id)) { steps.remove(id); notifyListeners(); } });
  }

  void stop(int id) { _subs.remove(id)?.cancel(); steps.remove(id); notifyListeners(); }
}

// ---- parts that Services, Settings and Remote share

String thousands(int n) => '$n'.replaceAllMapped(RegExp(r'(\d)(?=(\d{3})+$)'), (m) => '${m[1]},');
String ago(Duration d) => d.inMinutes < 1 ? 'Just now' : d.inHours < 1 ? '${d.inMinutes} min ago' : d.inDays < 1 ? '${d.inHours} h ago' : d.inDays == 1 ? 'Yesterday' : '${d.inDays} days ago';

/// A plain screen: back, a title, and rows in a column of at most 640.
class Plain extends StatelessWidget {
  const Plain(this.title, {super.key, this.button, required this.children});
  final String title;
  final Widget? button;
  final List<Widget> children;
  @override
  Widget build(BuildContext context) {
    final pad = MediaQuery.paddingOf(context);
    return Scaffold(body: SingleChildScrollView(
      padding: EdgeInsets.fromLTRB(pad.left, max(pad.top, Room.of(context).big ? 34 : 12), pad.right, pad.bottom + 32),
      child: Center(child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 640), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, children: [Round('left', 'Back', () => Go.back(context)), ?button])),
        Padding(padding: const EdgeInsets.fromLTRB(20, 14, 20, 22), child: Semantics(header: true, child: Text(title, style: type(34, 700, const Color(0xFFFFFFFF), 42, -.5)))),
        ...children,
      ])))));
  }
}

class Rule extends StatelessWidget {
  const Rule(this.above, this.below, {super.key});
  final double above, below;
  @override
  Widget build(BuildContext context) => Container(height: 1, margin: EdgeInsets.only(top: above, bottom: below), color: Hue.rule);
}

class Dot extends StatelessWidget {
  const Dot(this.health, {super.key});
  final Health health;
  @override
  Widget build(BuildContext context) => Container(width: 10, height: 10, decoration: BoxDecoration(shape: BoxShape.circle, color: switch (health) { Health.good => Hue.good, Health.wait => Hue.wait, Health.bad => Hue.bad, Health.unknown => Hue.dim }));
}

class Toggle extends StatelessWidget {
  const Toggle(this.on, {super.key});
  final bool on;
  @override
  Widget build(BuildContext context) => AnimatedContainer(
    duration: const Duration(milliseconds: 180), curve: Curves.easeOut, width: 52, height: 32, padding: const EdgeInsets.all(4), alignment: on ? Alignment.centerRight : Alignment.centerLeft,
    decoration: BoxDecoration(color: on ? Hue.purple : const Color(0xFF4A4358), borderRadius: BorderRadius.circular(16)),
    child: Container(width: 24, height: 24, decoration: BoxDecoration(color: on ? Hue.on : const Color(0xFFFFFFFF), shape: BoxShape.circle)));
}

/// A row: icon, name, and a value or a small picture at the right. A [button] in the row can be pressed by itself.
class Line extends StatelessWidget {
  const Line(this.icon, this.name, {super.key, this.value = '', this.lead, this.end, this.button, this.onTap, this.chosen, this.said});

  /// In place of the icon.
  final Widget? lead;
  final String? icon, said;
  final String name, value;
  final Widget? end, button;
  final VoidCallback? onTap;
  final bool? chosen;
  @override
  Widget build(BuildContext context) => Row(children: [
    Expanded(child: Press(label: said ?? (value.isEmpty ? name : '$name, $value'), onTap: onTap, chosen: chosen, radius: 10, child: ConstrainedBox(constraints: const BoxConstraints(minHeight: 56), child: Row(children: [
      if (lead ?? (icon == null ? null : Ic(icon!, color: Hue.soft)) case final l?) ...[l, const SizedBox(width: 16)],
      Expanded(child: Text(name, style: type(17, 600, const Color(0xFFFFFFFF), 22))),
      if (value.isNotEmpty) Padding(padding: const EdgeInsets.only(left: 12), child: ConstrainedBox(constraints: BoxConstraints(maxWidth: MediaQuery.sizeOf(context).width < 360 ? 130 : 200), child: Text(value, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 500, Hue.dim)))),
      if (end != null) Padding(padding: const EdgeInsets.only(left: 12), child: end),
    ])))),
    ?button,
  ]);
}

/// A sheet from below on phones, a card in the middle on bigger screens. [mark] stands behind the title: whose it is.
Future<T?> panel<T>(BuildContext context, String title, WidgetBuilder child, {Widget? mark}) {
  Widget body(BuildContext c) => SingleChildScrollView(padding: EdgeInsets.fromLTRB(24, 28, 24, 24 + MediaQuery.paddingOf(c).bottom), child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    Row(children: [Flexible(child: Semantics(header: true, child: Text(title, style: type(24, 700, const Color(0xFFFFFFFF), 30)))), if (mark != null) Padding(padding: const EdgeInsets.only(left: 12), child: mark)]), const SizedBox(height: 14), child(c)]));
  const dark = Color(0x8C000000);
  if (!Room.of(context).big) {
    return showModalBottomSheet<T>(context: context, useRootNavigator: true, isScrollControlled: true, useSafeArea: true, backgroundColor: Hue.sheet, barrierColor: dark, elevation: 0, clipBehavior: Clip.antiAlias, constraints: const BoxConstraints(maxWidth: 560),
      shape: const RoundedRectangleBorder(borderRadius: BorderRadius.vertical(top: Radius.circular(32))), builder: body);
  }
  return showDialog<T>(context: context, barrierColor: dark, builder: (c) => Center(child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 420, maxHeight: 640), child: Material(color: Hue.sheet, borderRadius: BorderRadius.circular(28), clipBehavior: Clip.antiAlias, child: body(c)))));
}

Future<String?> pick(BuildContext context, String title, List<String> all, String now) => panel<String>(context, title, (c) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
  for (final a in all) Line(null, a, chosen: a == now, onTap: () => Navigator.pop(c, a), end: a == now ? const Ic('check', size: 22, color: Hue.lilac) : null)]));

/// Something to type: each field with its name, what is in it, and whether it is hidden. [use] gets what was typed and says in one sentence why it can't be, or null.
/// [gone] is the button that uses an empty one instead.
Future<void> typed(BuildContext context, String title, List<(String, String, bool)> fields, Future<String?> Function(List<String>) use, {String button = 'Save', String gone = '', String? words, TextInputType keyboard = TextInputType.text, (String, VoidCallback)? other, Widget? mark}) =>
  panel<void>(context, title, (_) => _Typed(fields, use, button, gone, words, keyboard, other), mark: mark);

class _Typed extends StatefulWidget {
  const _Typed(this.fields, this.use, this.button, this.gone, this.words, this.keyboard, this.other);
  final List<(String, String, bool)> fields;
  final Future<String?> Function(List<String>) use;
  final String button, gone;
  final String? words;
  final TextInputType keyboard;
  final (String, VoidCallback)? other;
  @override
  State<_Typed> createState() => _TypedState();
}

class _TypedState extends State<_Typed> {
  late final all = [for (final f in widget.fields) TextEditingController(text: f.$2)];
  final first = FocusNode();
  String? wrong;
  bool busy = false;
  @override
  void initState() { super.initState(); first.requestFocus(); }
  @override
  void dispose() { for (final c in all) { c.dispose(); } first.dispose(); super.dispose(); }

  Future<void> _use(List<String> l) async {
    if (busy) return;
    setState(() { busy = true; wrong = null; });
    String? no;
    try { no = await widget.use(l); } catch (e) { no = whyNot(e); }
    if (!mounted) return;
    if (no == null) return Navigator.pop(context);
    setState(() { busy = false; wrong = no; });
  }

  @override
  Widget build(BuildContext context) {
    void save() => _use([for (final c in all) c.text.trim()]);
    return Padding(padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(context).bottom), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      if (widget.words case final w?) Padding(padding: const EdgeInsets.only(bottom: 18), child: Text(w, style: type(16, 500, Hue.bright, 22))),
      for (final (i, f) in widget.fields.indexed) Padding(padding: const EdgeInsets.only(bottom: 14), child: Entry(f.$1, all[i], focus: i == 0 ? first : null, hidden: f.$3, keyboard: widget.keyboard, enabled: !busy, last: i == all.length - 1,
        error: i == 0 ? wrong : null, onDone: i == all.length - 1 ? save : null)),
      const SizedBox(height: 8),
      busy ? const SizedBox(height: 56, child: Center(child: Turning())) : primary(widget.button, save),
      if (widget.gone.isNotEmpty) Quiet(widget.gone, busy ? null : () => _use([for (final _ in all) ''])),
      if (widget.other case (final n, final go)) Quiet(n, go),
    ]));
  }
}

/// Asks before something is lost.
Future<bool> sure(BuildContext context, String title, String text, String button) async => await panel<bool>(context, title, (c) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
  Text(text, style: type(16, 500, Hue.bright, 22)), const SizedBox(height: 26),
  primary(button, () => Navigator.pop(c, true)), const SizedBox(height: 6),
  Quiet('Keep', () => Navigator.pop(c, false))])) ?? false;

/// The main button; screen readers get its text and its press as one.
Widget primary(String text, VoidCallback? onTap, {String? icon, double height = 56, double size = 17}) =>
  MergeSemantics(child: AnimatedOpacity(opacity: onTap == null ? .4 : 1, duration: const Duration(milliseconds: 150), child: MainButton(text, onTap, icon: icon, height: height, size: size)));

/// The second button of a sheet: words only.
class Quiet extends StatelessWidget {
  const Quiet(this.text, this.onTap, {super.key});
  final String text;
  final VoidCallback? onTap;
  @override
  Widget build(BuildContext context) => Press(label: text, onTap: onTap, radius: 26, child: AnimatedOpacity(opacity: onTap == null ? .4 : 1, duration: const Duration(milliseconds: 150), child: Container(height: 52, alignment: Alignment.center, child: Text(text, style: type(17, 600)))));
}
