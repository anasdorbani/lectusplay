import 'package:flutter/widgets.dart';

import '../data.dart';
import '../faces.dart' show RoundChoice;
import '../look.dart';
import '../own_lists.dart';
import '../go.dart' show whyNot;
import '../parts.dart';
import 'channel_own.dart' show myFace;
import 'library.dart' show Choice, choose;
import 'marks.dart' as marks;
import 'own_groups.dart';
import 'services.dart' show panel, primary, sure, typed;
import 'sign_in.dart' show Turning;

/// The sign of a place in front of its line.
class PlaceIcon extends StatelessWidget {
  const PlaceIcon(this.from, {super.key});
  final String from;
  @override
  Widget build(BuildContext context) => SizedBox(width: 44, child: Center(child: switch (from) {
    'trakt' || 'tmdb' => marks.Source(OwnList.places[from]!, height: from == 'tmdb' ? 18 : 24), 'simkl' => const Ic('check_list', color: Hue.soft), _ => const Ic('list', color: Hue.soft),
  }));
}

/// Lists at Trakt, MDBList, Simkl and TMDB: those on Home first, in their order, then what else there is.
class OwnListsScreen extends StatefulWidget {
  const OwnListsScreen({super.key});
  @override
  State<OwnListsScreen> createState() => _OwnListsScreenState();
}

class _OwnListsScreenState extends State<OwnListsScreen> {
  late final Library lib = LibraryOf.read(context);
  late final OwnLists own = ownListsOf(lib)!;
  final there = <String, List<OwnList>>{}, wrong = <String, String>{};
  final busy = <String>{};

  @override
  void initState() { super.initState(); for (final f in const ['trakt', 'mdblist', 'simkl']) { if (own.signedIn(f)) _ask(f); } }

  Future<void> _ask(String from) async {
    busy.add(from); wrong.remove(from);
    try { final l = await own.listsAt(from); if (mounted) setState(() => there[from] = l); } catch (e) { if (mounted) setState(() => wrong[from] = whyNot(e)); } finally { if (mounted) setState(() => busy.remove(from)); }
  }

  void _put(List<OwnList> l) => setState(() => own.putOnHome(l));

  Future<void> _byLink() => typed(context, 'Add a list by its link', const [('Link', '', false)], (l) async {
    if (l[0].isEmpty) return 'Paste the address of a list.';
    try {
      final x = await own.listBehind(l[0]);
      if (mounted && !own.onHome.any((o) => o.key == x.key)) _put([...own.onHome, x]);
      return null;
    } catch (e) { return whyNot(e); }
  }, button: 'Add', words: 'From Trakt, MDBList or TMDB. It can be a list of somebody else, when it is public.', keyboard: TextInputType.url);

  Widget _head(String s) => Padding(padding: const EdgeInsets.fromLTRB(10, 26, 10, 6), child: Semantics(header: true, child: Text(s, style: type(20, 700))));
  Widget _row(OwnList l, Widget lead, Widget button, {String note = ''}) => ConstrainedBox(constraints: const BoxConstraints(minHeight: 60), child: Row(children: [
    lead, const SizedBox(width: 6),
    Expanded(child: Text(l.name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(17, 600, const Color(0xFFFFFFFF), 22))),
    if (note.isNotEmpty) Padding(padding: const EdgeInsets.only(left: 12), child: Text(note, style: type(15, 500, Hue.dim))), button]));

  @override
  Widget build(BuildContext context) {
    LibraryOf.of(context);
    final all = own.onHome, keys = {for (final l in all) l.key};
    final none = all.isEmpty && there.isEmpty && busy.isEmpty && wrong.isEmpty;
    return OwnPage('Your lists', face: myFace(lib, 44), right: [Round('link', 'Add a list by its link', _byLink)],
      child: Align(alignment: Alignment.topLeft, child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 640), child: Ordered(
        names: [for (final l in all) '${l.name}, ${l.place}'], onMove: (from, to) { final l = [...all]; l.insert(to, l.removeAt(from)); _put(l); }, padding: EdgeInsets.only(bottom: 30 + MediaQuery.paddingOf(context).bottom),
        row: (i, grip) => _row(all[i], grip, Round('remove', 'Take ${all[i].name} off Home', () => _put([for (final l in all) if (l.key != all[i].key) l]), color: const Color(0x00000000), ink: Hue.dim, inner: 20), note: all[i].place),
        foot: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          if (none) Padding(padding: const EdgeInsets.fromLTRB(10, 4, 10, 0), child: Text('Your lists from Trakt, MDBList and Simkl can be rows of Home, with the titles that you have. Sign in to one of them in Settings, Connected accounts, or add a list by its link.', style: type(17, 500, Hue.soft, 24)))
          else if (all.isNotEmpty) Padding(padding: const EdgeInsets.fromLTRB(10, 8, 10, 0), child: Text('These are rows of Home, in this order. Only titles that you have are in them.', style: type(15, 500, Hue.dim, 21))),
          for (final f in const ['trakt', 'mdblist', 'simkl']) if (own.signedIn(f)) ...[
            if (wrong[f] != null || busy.contains(f) || (there[f] ?? const []).any((l) => !keys.contains(l.key))) _head(OwnList.places[f]!),
            if (wrong[f] case final w?) Padding(padding: const EdgeInsets.symmetric(horizontal: 10), child: Row(children: [Expanded(child: Text(w, style: type(16, 500, Hue.bright, 22))), Round('reload', 'Try again', () => _ask(f))]))
            else if (busy.contains(f)) const SizedBox(height: 60, child: Align(alignment: Alignment.centerLeft, child: Padding(padding: EdgeInsets.only(left: 10), child: Turning())))
            else for (final l in there[f] ?? const <OwnList>[]) if (!keys.contains(l.key)) _row(l, PlaceIcon(f), Round('plus', 'Put ${l.name} on Home', () => _put([...all, l]), color: const Color(0x00000000), inner: 22), note: l.count > 0 ? '${l.count}' : ''),
          ],
        ])))));
  }
}

/// What can be done with an account at Trakt or Simkl.
Future<void> placeMenu(BuildContext context, String from, VoidCallback leave) async {
  final own = ownListsOf(LibraryOf.read(context)), name = OwnList.places[from]!;
  if (own == null) return leave();
  final i = await choose(context, title: name, choices: const [Choice('Bring what you have seen', icon: 'eye'), Choice('Sign out', icon: 'unplug')]);
  if (i == null || !context.mounted) return;
  if (i == 0) return panel<void>(context, 'What you have seen', (_) => _Bring(own, from, name));
  if (await sure(context, 'Sign out of $name?', 'What you watch is no longer told there, and its lists stay as they are.', 'Sign out')) leave();
}

/// Brings it and says how far it is. It goes on when the sheet is closed.
class _Bring extends StatefulWidget {
  const _Bring(this.own, this.from, this.name);
  final OwnLists own;
  final String from, name;
  @override
  State<_Bring> createState() => _BringState();
}

class _BringState extends State<_Bring> {
  (int, int)? far;
  String? said;
  bool failed = false;
  @override
  void initState() { super.initState(); _go(); }
  Future<void> _go() async {
    setState(() { said = null; failed = false; });
    try {
      final n = await widget.own.bringSeen(widget.from, tell: (a, b) { if (mounted) setState(() => far = (a, b)); });
      if (mounted) setState(() => said = switch (n) { 0 => 'Nothing new. What you have here and saw there is marked already.', 1 => 'One title is marked as watched now.', _ => '$n titles are marked as watched now.' });
    } catch (e) { if (mounted) setState(() { said = whyNot(e); failed = true; }); }
  }

  @override
  Widget build(BuildContext context) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    Semantics(liveRegion: true, child: said == null
      ? Row(children: [const Turning(), const SizedBox(width: 16), Expanded(child: Text(far == null ? 'Asking ${widget.name}' : 'Title ${far!.$1 + 1} of ${far!.$2}', style: type(17, 500, Hue.bright, 24)))])
      : Text(said!, style: type(17, 500, Hue.bright, 24))),
    const SizedBox(height: 26),
    failed ? primary('Try again', _go, icon: 'reload') : primary(said == null ? 'Go on in the background' : 'Done', () => Navigator.pop(context)),
  ]);
}

/// Ten numbers; the chosen one again takes it back.
Future<void> rateIt(BuildContext context, Item item) {
  final own = ownListsOf(LibraryOf.read(context))!;
  final to = [for (final f in const ['trakt', 'simkl', 'mdblist']) if (own.signedIn(f)) OwnList.places[f]!];
  return panel<void>(context, item.name, (c) {
    final now = own.rated(item);
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Text(to.isEmpty ? 'How was it, out of ten?' : 'How was it, out of ten? ${to.length == 1 ? to.single : '${to.take(to.length - 1).join(', ')} and ${to.last}'} will hear it too.', style: type(16, 500, Hue.bright, 22)),
      const SizedBox(height: 20),
      for (final row in const [[1, 2, 3, 4, 5], [6, 7, 8, 9, 10]]) Padding(padding: const EdgeInsets.only(bottom: 12), child: Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, children: [
        for (final n in row) RoundChoice(label: '$n of 10', size: 54, chosen: n == now, onTap: () { own.rate(item, n == now ? 0 : n); Navigator.pop(c); },
          child: (_) => Container(width: 54, height: 54, alignment: Alignment.center, decoration: BoxDecoration(shape: BoxShape.circle, color: n == now ? Hue.purple : Hue.glass), child: Text('$n', textScaler: TextScaler.noScaling, style: type(20, 700)))),
      ])),
    ]);
  });
}
