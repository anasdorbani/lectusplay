import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../data.dart';
import '../look.dart';

const _months = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];

/// What the player says about what plays: a picture, a name, the facts and the story.
class About {
  const About({required this.title, this.facts = '', this.shortly = '', this.rating, this.story = '', this.picture = '', this.wide = false, this.channel, this.asking = false});
  final String title, facts, shortly, story, picture;
  final double? rating;

  /// The picture lies: the still of an episode, when its show has no poster.
  final bool wide;
  final Channel? channel;

  /// The story may still come, so its place is kept.
  final bool asking;

  factory About.of(Playing p, {Programme? now, Item? item, Episode? episode, bool asking = false}) {
    if (p.live) {
      final c = p.channel, times = now == null ? '' : '${clock(now.start)} to ${clock(now.end)}', name = now == null ? '' : p.title;
      return About(title: now?.name ?? p.title, facts: [if (name.isNotEmpty) name, if (times.isNotEmpty) times].join(', '), story: now?.plot ?? '', channel: c, asking: asking);
    }
    final i = item ?? p.item, e = episode ?? p.episode;
    if (i == null) return About(title: p.title, facts: p.note, channel: p.channel);
    if (e == null) {
      return About(title: i.name, facts: [if (i.year != null) '${i.year}', if (i.genre.isNotEmpty) i.genre.toLowerCase(), if (i.minutes case final m?) spell(m)].join(', '), rating: i.rating, story: i.plot, picture: i.poster, asking: asking);
    }
    final d = e.date, rest = [if (d != null) '${d.day} ${_months[d.month - 1]} ${d.year}', if (e.minutes case final m?) spell(m)];
    return About(
      title: e.name, facts: [if (i.name.isNotEmpty) i.name, 'season ${e.season}, episode ${e.number}', ...rest].join(', '), shortly: [if (i.name.isNotEmpty) i.name, 'S${e.season} E${e.number}'].join(', '),
      rating: e.rating, story: clear(e), picture: i.poster.isEmpty ? e.picture : i.poster, wide: i.poster.isEmpty && e.picture.isNotEmpty, asking: asking);
  }
}

/// The name and the facts, at the top left of the picture.
class PlayerHead extends StatelessWidget {
  const PlayerHead(this.about, {super.key, this.large = true});
  final About about;
  final bool large;

  @override
  Widget build(BuildContext context) {
    final a = about, title = large ? 28.0 : 16.0, words = large ? 16.0 : 13.0, facts = large || a.shortly.isEmpty ? a.facts : a.shortly;
    const dark = [Shadow(blurRadius: 10, color: Color(0x99000000))];
    // What comes late appears in its place.
    Widget soft(Widget child) => AnimatedSwitcher(duration: const Duration(milliseconds: 220), layoutBuilder: (now, before) => Stack(alignment: Alignment.topLeft, children: [...before, ?now]), child: child);
    return Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
      Semantics(header: true, child: soft(Text(a.title, key: ValueKey(a.title), maxLines: 1, overflow: TextOverflow.ellipsis, style: type(title, 700, const Color(0xFFFFFFFF), (title * 1.25).roundToDouble()).copyWith(shadows: dark)))),
      SizedBox(height: large ? 4 : 1),
      soft(Row(key: ValueKey('$facts${a.rating}'), mainAxisSize: MainAxisSize.min, children: [
        Flexible(child: Text(facts, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(words, 500, Hue.bright).copyWith(shadows: dark))),
        if (a.rating case final r?) Padding(padding: EdgeInsets.only(left: facts.isEmpty ? 0 : words * .7), child: Rated(r, size: words)),
      ])),
    ]);
  }
}

/// A star and what people gave it.
class Rated extends StatelessWidget {
  const Rated(this.mark, {super.key, this.size = 15});
  final double mark, size;
  @override
  Widget build(BuildContext context) => Semantics(label: 'Rated $mark', excludeSemantics: true, child: Row(mainAxisSize: MainAxisSize.min, children: [
    CustomPaint(size: Size.square(size * 1.05), painter: const _Star()), SizedBox(width: size * .35), Text('$mark', style: type(size, 600)),
  ]));
}

class _Star extends CustomPainter {
  const _Star();
  @override
  void paint(Canvas canvas, Size size) {
    final r = size.width / 2, p = Path()..addPolygon([for (var i = 0; i < 10; i++) Offset(r, r * 1.06) + Offset.fromDirection(-math.pi / 2 + i * math.pi / 5, i.isEven ? r * .92 : r * .44)], true);
    canvas.drawPath(p, Paint()..color = Hue.wait);
    canvas.drawPath(p, Paint()..color = Hue.wait..style = PaintingStyle.stroke..strokeWidth = r * .18..strokeJoin = StrokeJoin.round);
  }

  @override
  bool shouldRepaint(_Star old) => false;
}
