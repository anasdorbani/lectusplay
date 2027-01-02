import 'dart:async';
import 'dart:math';

import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart' show whyNot;
import '../look.dart';
import '../parts.dart';
import 'down_page.dart';
import 'library.dart' show Choice, choose;
import 'services.dart' show panel, primary;

const _white = Color(0xFFFFFFFF);

/// What stands on the button: one film, one episode, or several of them together.
class _Now {
  const _Now(this.icon, this.words, {this.part, this.color = _white});
  final String icon, words;
  final double? part;
  final Color color;
}

/// The button to take something along: an arrow, a ring while it comes, a tick when it is here, a clock while it waits.
/// For a show it keeps the next episodes, for a season ([episodes]) all of them. There is none where nothing can be kept: ask [Downs.there] before leaving room for it.
class DownButton extends StatelessWidget {
  const DownButton(this.item, {super.key, this.episode, this.episodes, this.version, this.from, this.size = 50, this.inner, this.color = Hue.glass, this.wide = false, this.node, this.lit});
  final Item item;
  final Episode? episode;
  final List<Episode>? episodes;
  final Version? version;

  /// Of a show: the episode that is next.
  final Episode? from;
  final double size;
  final double? inner;
  final Color color;

  /// With its words, as wide as it may be.
  final bool wide;
  final FocusNode? node;
  final ValueChanged<bool>? lit;

  bool get _show => item.kind == Kind.show && episode == null && episodes == null;

  @override
  Widget build(BuildContext context) {
    final d = LibraryOf.of(context).downs;
    return !d.may(item) ? const SizedBox.shrink() : ListenableBuilder(listenable: d, builder: (context, _) {
      final n = _now(d, thisDevice(context)), i = inner ?? size * .44, ring = n.part == null ? null : DownRing(n.part!, size: i * 1.16);
      final label = [if (n.part == null) n.words else '${n.words}, stop', if (episode case final e?) '${e.number}. ${e.name}'].join(', ');
      final Widget child = wide
        ? Container(height: size, padding: const EdgeInsets.symmetric(horizontal: 12), decoration: BoxDecoration(color: color, borderRadius: BorderRadius.circular(size / 2)), child: Row(mainAxisAlignment: MainAxisAlignment.center, spacing: 10, children: [ring ?? Ic(n.icon, size: 20, color: n.color), Flexible(child: Text(n.words, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 600)))]))
        : Container(width: size, height: size, alignment: Alignment.center, decoration: BoxDecoration(color: color, shape: BoxShape.circle), child: ring ?? Ic(n.icon, size: i, color: n.color));
      return Named(n.words, off: wide, child: Press(label: label, onTap: () => _press(context, d), radius: size / 2, node: node, lit: lit, lift: lit != null, child: child));
    });
  }

  List<Down> _these(Downs d) => episodes != null ? [for (final e in episodes!) ?d.of(item, e)] : _show ? d.ofShow(item) : [?d.of(item, episode)];

  _Now _now(Downs d, String device) {
    final l = _these(d), many = episodes != null || _show;
    if (l.isEmpty && !(_show && d.next(item) != null)) return _Now('download', _show && !wide ? 'Keep the next episodes' : episodes != null ? 'Download the season' : 'Download');
    if (l.any((x) => x.state == DownState.failed)) return const _Now('alert', 'It did not work', color: Hue.wait);
    if (l.any((x) => x.moves)) {
      final p = many ? l.fold(0.0, (a, x) => a + (x.here ? 1 : x.state == DownState.coming ? x.part : 0)) / l.length : l.first.part;
      return _Now('', l.every((x) => x.here || x.state == DownState.made) && !many ? 'Home makes it smaller' : percent(p), part: p);
    }
    if (l.every((x) => x.here)) return episodes != null && l.length < episodes!.length ? _Now('download', '${l.length} of ${episodes!.length} are here') : _Now('check', 'On this $device', color: Hue.good);
    final w = l.firstWhere((x) => !x.here);
    return _Now('clock', whyWaits(w, device));
  }

  Future<void> _press(BuildContext context, Downs d) async {
    final l = _these(d);
    if (_show) return d.next(item) != null || l.isNotEmpty ? showDowns(context, item) : _keepNext(context, d);
    if (episodes case final all?) {
      final open = [for (final e in all) if (d.of(item, e) == null) e];
      if (open.isEmpty || l.any((x) => !x.here)) return _several(context, d, l);
      return takeAlong(context, item, episodes: open, version: version);
    }
    final one = l.firstOrNull;
    if (one == null) return takeAlong(context, item, episodes: [?episode], version: version);
    if (one.moves) { await d.away(one); return; }
    await downMenu(context, one);
  }

  Future<void> _keepNext(BuildContext context, Downs d) async {
    final size = await _size(context, item, episode: from, version: version);
    if (size == null || !context.mounted) return;
    if (size >= 0) await d.take(item, episodes: [?from], version: version, size: size);
    await d.keep(item, 3, from: from, version: version);
    if (context.mounted) say(context, 'The next 3 episodes are always here now. Seen ones go.');
  }

  Future<void> _several(BuildContext context, Downs d, List<Down> l) async {
    final n = l.length, i = await choose(context, title: item.name, text: '$n episode${n == 1 ? '' : 's'}', choices: [Choice(l.any((x) => !x.here) ? 'Stop' : 'Take away from this ${thisDevice(context)}', icon: l.any((x) => !x.here) ? 'stop' : 'trash')]);
    if (i == null) return;
    for (final x in l) { if (l.every((x) => x.here) || !x.here) await d.away(x); }
  }
}

/// Asks once how large, and then never again. -1 for the size of the rules, null when nobody wants it any more.
Future<int?> _size(BuildContext context, Item item, {Episode? episode, Version? version}) async {
  final d = LibraryOf.read(context).downs;
  if (d.asked) return -1;
  var l = const <DownOffer>[];
  // Without an answer the size of the rules is right, and it waits for its turn.
  try { l = await d.sizes(item, episode: episode, version: version).timeout(const Duration(seconds: 6)); } catch (_) {}
  // One that is hardly smaller than the one before is no choice.
  l = [for (final (i, o) in l.indexed) if (i == 0 || o.bytes <= 0 || l[i - 1].bytes <= 0 || o.bytes < l[i - 1].bytes * .9) o];
  if (l.length < 2) return -1;
  return context.mounted ? askSize(context, l, now: d.rules.size) : null;
}

/// Takes a film or some episodes along.
Future<void> takeAlong(BuildContext context, Item item, {List<Episode> episodes = const [], Version? version}) async {
  final d = LibraryOf.read(context).downs, size = await _size(context, item, episode: episodes.firstOrNull, version: version);
  if (size == null) return;
  try { await d.take(item, episodes: episodes, version: version, size: size < 0 ? null : size); } catch (e) { if (context.mounted) say(context, whyNot(e)); }
}

const downSizes = [('Best', 'As it is at home'), ('Good', 'Looks the same on a phone'), ('Small', 'For a long trip')];

/// The three sizes, each with what this film needs.
Future<int?> askSize(BuildContext context, List<DownOffer> offers, {required int now}) => panel<int>(context, 'How large?', (_) => _Sizes(offers, now));

class _Sizes extends StatefulWidget {
  const _Sizes(this.offers, this.now);
  final List<DownOffer> offers;
  final int now;
  @override
  State<_Sizes> createState() => _SizesState();
}

class _SizesState extends State<_Sizes> {
  late int on = widget.offers.any((o) => o.size == widget.now) ? widget.now : widget.offers.first.size;
  @override
  Widget build(BuildContext context) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    for (final o in widget.offers) SizeLine(o.size, on: o.size == on, bytes: o.bytes, onTap: () => setState(() => on = o.size)),
    const SizedBox(height: 18), primary('Download', () => Navigator.pop(context, on)), const SizedBox(height: 14),
    Text('Used from now on. Change it in Downloads.', textAlign: TextAlign.center, style: type(14, 500, Hue.soft)),
  ]);
}

class SizeLine extends StatelessWidget {
  const SizeLine(this.size, {super.key, required this.on, this.bytes = 0, required this.onTap});
  final int size, bytes;
  final bool on;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) {
    final (name, note) = downSizes[size];
    return Press(label: [name, note, if (bytes > 0) gigs(bytes)].join(', '), chosen: on, radius: 16, onTap: onTap, child: Container(
      padding: const EdgeInsets.symmetric(vertical: 11), child: Row(children: [
        Container(width: 26, height: 26, alignment: Alignment.center, decoration: BoxDecoration(shape: BoxShape.circle, color: on ? Hue.purple : null, border: on ? null : Border.all(color: Hue.dim, width: 2)), child: on ? const Ic('check', size: 16, color: Hue.on) : null),
        const SizedBox(width: 16),
        Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Text(name, style: type(17, 600)), Text(note, style: type(14, 500, Hue.soft))])),
        if (bytes > 0) Padding(padding: const EdgeInsets.only(left: 12), child: Text(gigs(bytes), style: type(16, 600))),
      ])));
  }
}

/// What can be done with one that is here, waits or did not work.
Future<void> downMenu(BuildContext context, Down d, {VoidCallback? play}) async {
  final downs = LibraryOf.read(context).downs, device = thisDevice(context);
  final l = [
    if (d.here && play != null) (const Choice('Play', icon: 'play'), () async => play()),
    if (d.state == DownState.waits) (const Choice('Load this one first', icon: 'next'), () => downs.first(d)),
    if (d.state == DownState.failed) (const Choice('Try again', icon: 'reload'), downs.again),
    (d.here ? Choice('Take away from this $device', icon: 'trash') : const Choice('Stop', icon: 'stop'), () async { if (!await downs.away(d) && context.mounted) say(context, 'It plays at the moment.'); }),
  ];
  final i = await choose(context, title: d.episode == null ? d.item.name : '${d.episode!.number}. ${d.episode!.name}', text: howFar(d, device), choices: [for (final (c, _) in l) c]);
  if (i != null) await l[i].$2();
}

/// How far something is, with the square that stops it.
class DownRing extends StatelessWidget {
  const DownRing(this.part, {super.key, this.size = 26, this.stop = true});
  final double part, size;
  final bool stop;
  @override
  Widget build(BuildContext context) => SizedBox.square(dimension: size, child: CustomPaint(painter: _Ring(part), child: !stop ? null : Center(child: Container(width: size * .32, height: size * .32, decoration: BoxDecoration(color: _white, borderRadius: BorderRadius.circular(1.5))))));
}

class _Ring extends CustomPainter {
  const _Ring(this.part);
  final double part;
  @override
  void paint(Canvas canvas, Size s) {
    final p = Paint()..style = PaintingStyle.stroke..strokeWidth = max(2.2, s.width * .1)..strokeCap = StrokeCap.round..color = const Color(0x3DFFFFFF), r = (Offset.zero & s).deflate(p.strokeWidth / 2);
    canvas.drawArc(r, 0, 2 * pi, false, p);
    canvas.drawArc(r, -pi / 2, 2 * pi * part.clamp(.03, 1), false, p..color = Hue.lilac);
  }
  @override
  bool shouldRepaint(_Ring old) => old.part != part;
}
