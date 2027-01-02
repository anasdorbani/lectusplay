import 'package:material_ui/material_ui.dart';

import '../care.dart';
import '../data.dart';
import '../home_sync.dart';
import '../look.dart';
import '../parts.dart';
import 'care_copies.dart' show primaryBusy;
import 'care_parts.dart';
import 'devices.dart' show QrPicture, homeOf;
import 'services.dart';

/// The number of a title in the library of LectusPlay Home, or of one of its versions; null when it is only elsewhere. Then there can be no link to it.
String? sharedOf(Library lib, Item item) {
  if (!homeOf(lib).joined || lib.me.kids) return null;
  final own = {for (final s in lib.services) if (s.kind == 'home') '${s.id}'};
  for (final id in [item.id, for (final v in item.versions) v.id]) {
    final p = id.split(':');
    if (p.length >= 3 && own.contains(p[0])) return p.sublist(2).join(':');
  }
  return null;
}

String _until(DateTime t, DateTime now) => 'Until ${inside(dayWords(t, now))}';
String _been(GuestLink g) => g.now > 0 ? g.now == 1 ? 'Somebody watches now' : '${g.now} watch now' : g.opened == null ? 'Not opened yet' : g.seen == 0 ? 'Opened' : g.seen == 1 ? 'Seen once' : 'Seen ${g.seen} times';

Widget _row(BuildContext context, GuestLink g, bool busy, void Function() drop) => Two(Ic('link', color: g.now > 0 ? Hue.lilac : Hue.soft), g.name, '${_until(g.until, LibraryOf.of(context).now)}. ${_been(g)}',
  button: Round('remove', 'Take back the link to ${g.name}', busy ? null : drop, color: careClear, inner: 20));

/// All links that are out.
class GuestsPane extends StatelessWidget {
  const GuestsPane({super.key});
  @override
  Widget build(BuildContext context) => CarePane<List<GuestLink>>(ask: (c) => c.guests(), every: const Duration(seconds: 20), build: (context, all, now) => Inside([
    Words(all.isEmpty ? 'Nobody has a link.' : 'With such a link anybody can watch this one title in a browser.', big: all.isEmpty),
    SizedBox(height: all.isEmpty ? 8 : 16),
    for (final g in all) _row(context, g, now.busy, () async {
      if (await askFirst(context, 'Take this link back?', 'Whoever has it cannot watch ${g.name} any more, from this moment on.', 'Take it back')) await now.does((c) => c.takeBack(g));
    }),
    const Words('To make one: open a movie or a show, then More, then “A link for a guest”.', dim: true),
  ]));
}

/// Makes a link to one title for somebody without an account.
Future<void> shareTitle(BuildContext context, Item item, String shared) => panel<void>(context, 'A link to ${item.name}', (_) => _Share(item, shared));

class _Share extends StatefulWidget {
  const _Share(this.item, this.shared);
  final Item item;
  final String shared;
  @override
  State<_Share> createState() => _ShareState();
}

class _ShareState extends State<_Share> {
  late final Homes home = homeOf(LibraryOf.read(context));
  late final Care care = Care(home);
  int days = 3, most = 3;
  bool busy = false;
  String wrong = '';
  ({String link, bool outside})? made;
  List<bool> squares = const [];
  List<GuestLink> all = const [];

  @override
  void initState() { super.initState(); _look(); }
  Future<void> _look() async { try { final l = await care.guests(); if (mounted) setState(() => all = l); } catch (_) { /* the list is only told on the side */ } }

  Future<void> _do(Future<void> Function() f) async {
    if (busy) return;
    setState(() { busy = true; wrong = ''; });
    try { await f(); } catch (e) { wrong = careWhy(e); }
    if (!mounted) return;
    setState(() => busy = false);
    await _look();
  }

  @override
  Widget build(BuildContext context) {
    final m = made, one = widget.item.kind == Kind.movie ? 'only this movie' : 'only this show';
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      if (m == null) ...[
        Words('In any browser, $one. Only for what you may share.'),
        const Over('How long', above: 20),
        _picks([for (final (n, words) in const [(1, '1 day'), (3, '3 days'), (7, '1 week'), (30, '1 month')]) (words, n == days, () => setState(() => days = n))]),
        const Over('How many at the same time', above: 20),
        _picks([for (final n in const [1, 3, 5, 10]) ('$n', n == most, () => setState(() => most = n))]),
        if (wrong.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 14), child: Text(wrong, style: type(15, 600, Hue.wait, 21))),
        const SizedBox(height: 24),
        primaryBusy('Make the link', busy, () => _do(() async { final x = await care.invite(widget.shared, days: days, most: most); squares = home.squares(x.link); made = x; }), icon: 'share'),
      ] else ...[
        Words('It is good for ${days == 1 ? 'one day' : days == 7 ? 'a week' : days == 30 ? 'a month' : '$days days'}, for ${most == 1 ? 'one person' : '$most people'} at the same time. It is shown only now.'),
        const SizedBox(height: 20),
        if (squares.isNotEmpty) Center(child: QrPicture(squares, 220)),
        const SizedBox(height: 20),
        ToCopy(m.link, what: 'Copy the link'),
        if (!m.outside) Padding(padding: const EdgeInsets.only(top: 14), child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          const Ic('info', size: 20, color: Hue.wait), const SizedBox(width: 10), Expanded(child: Words(LibraryOf.of(context).me.admin ? 'It works only at home. For everywhere: Settings, Away from home, An address of your own.' : 'It works only at home.'))])),
        const SizedBox(height: 22),
        primary('Copy link', () => copy(context, m.link), icon: 'link'),
      ],
      if (all.isNotEmpty) const Over('Out now', above: 26),
      for (final g in all.take(8)) _row(context, g, busy, () => _do(() => care.takeBack(g))),
    ]);
  }

  static Widget _picks(List<(String, bool, VoidCallback)> all) => Row(spacing: 8, children: [for (final (words, on, tap) in all) Expanded(child: Press(label: words, chosen: on, onTap: tap, radius: 24, child: Container(
    height: 48, alignment: Alignment.center, padding: const EdgeInsets.symmetric(horizontal: 6), decoration: BoxDecoration(color: on ? careWhite : Hue.glass, borderRadius: BorderRadius.circular(24)),
    child: FittedBox(fit: BoxFit.scaleDown, child: Text(words, maxLines: 1, style: type(16, 600, on ? Hue.ink : careWhite))))))]);
}
