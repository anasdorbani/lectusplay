import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../data.dart';
import '../look.dart';
import '../parts.dart';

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
      title: e.name, facts: ['Season ${e.season}, episode ${e.number}', ...rest].join(', '), shortly: ['S${e.season} E${e.number}', ...rest].join(', '),
      rating: e.rating, story: clear(e), picture: i.poster.isEmpty ? e.picture : i.poster, wide: i.poster.isEmpty && e.picture.isNotEmpty, asking: asking);
  }
}

/// How large the block is and what of it fits. The story goes first, then the picture; the name and the facts stay as long as there is any room.
class HeadFit {
  const HeadFit._(this.height, this.title, this.words, this.lines, this.tall, this.across, this.story, this.gap);
  final double height, title, words, across, gap;
  final int lines;

  /// The height of the picture, 0 without one.
  final double tall;
  final bool story;
  bool get nothing => height == 0;

  /// [small] beside the back arrow of a phone on its side, [narrow] on one that stands. [scale] is that of the letters.
  static HeadFit of(double room, double width, {bool small = false, bool narrow = false, bool wide = false, bool picture = true, bool story = true, double scale = 1}) {
    final title = small ? 20.0 : narrow ? 24.0 : 42.0, words = small ? 13.0 : narrow ? 14.0 : 17.0, lines = narrow ? 3 : 2, gap = (words * .4).roundToDouble();
    final base = (title * 1.14 + gap + words * 1.4) * scale + 2, more = gap + words * 1.45 * scale * lines + 2;
    final poster = small ? 87.0 : narrow ? 111.0 : 198.0, still = small ? 66.0 : narrow ? 72.0 : 144.0, tall = wide ? still : poster, across = wide ? tall * 16 / 9 : tall * 2 / 3;
    final fits = picture && width - across > (small ? 200 : 180);
    for (final (s, p) in [(story, fits), (false, fits), (false, false)]) {
      final high = math.max(base + (s ? more : 0), p ? tall : 0.0);
      if (high <= room) return HeadFit._(high, title, words, lines, p ? tall : 0, p ? across : 0, s, small ? 10 : narrow ? 14 : 24);
    }
    return HeadFit._(0, title, words, lines, 0, 0, false, 0);
  }
}

class PlayerHead extends StatelessWidget {
  const PlayerHead(this.about, this.fit, {super.key, this.top = false});
  final About about;
  final HeadFit fit;

  /// It hangs from the top of the screen; otherwise it stands on the line.
  final bool top;

  @override
  Widget build(BuildContext context) => fit.nothing ? const SizedBox.shrink() : LayoutBuilder(builder: _block);

  Widget _block(BuildContext context, BoxConstraints room) {
    // Beside the back arrow, "Next episode" stands to the right of the first two lines.
    final most = top ? math.max(120.0, room.maxWidth - fit.across - fit.gap - 250) : double.infinity;
    Widget short(Widget child) => ConstrainedBox(constraints: BoxConstraints(maxWidth: most), child: child);
    final a = about, c = a.channel, facts = (top || fit.title < 30) && a.shortly.isNotEmpty ? a.shortly : a.facts;
    // What comes late appears in its place.
    Widget soft(Widget? child, [Alignment at = Alignment.topLeft]) => AnimatedSwitcher(
      duration: const Duration(milliseconds: 220), layoutBuilder: (now, before) => Stack(alignment: at, children: [...before, ?now]), child: child);
    final words = Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
      short(Semantics(header: true, child: soft(Text(a.title, key: ValueKey(a.title), maxLines: 1, overflow: TextOverflow.ellipsis, style: type(fit.title, 700, const Color(0xFFFFFFFF), (fit.title * 1.12).roundToDouble()))))),
      SizedBox(height: (fit.words * .4).roundToDouble()),
      short(SizedBox(height: fit.words * 1.4 * MediaQuery.textScalerOf(context).scale(fit.words) / fit.words, child: soft(Row(key: ValueKey('$facts${a.rating}'), mainAxisSize: MainAxisSize.min, children: [
        Flexible(child: Text(facts, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(fit.words, 600))),
        if (a.rating case final r?) Semantics(label: 'Rated $r', excludeSemantics: true, child: Padding(padding: EdgeInsets.only(left: facts.isEmpty ? 0 : fit.words * .8), child: Row(mainAxisSize: MainAxisSize.min, children: [
          CustomPaint(size: Size.square(fit.words * 1.1), painter: const _Star()), SizedBox(width: fit.words * .35), Text('$r', style: type(fit.words, 600)),
        ]))),
      ])))),
      if (fit.story) Padding(padding: EdgeInsets.only(top: (fit.words * .4).roundToDouble()), child: SizedBox(
        height: fit.words * 1.45 * MediaQuery.textScalerOf(context).scale(fit.words) / fit.words * fit.lines + 1,
        child: soft(a.story.isEmpty ? null : Text(a.story, key: ValueKey(a.story), maxLines: fit.lines, overflow: TextOverflow.ellipsis, style: type(fit.words, 500, const Color(0xFFDAD5E4), fit.words * 1.45))))),
    ]);
    return SizedBox(height: fit.height, child: Row(crossAxisAlignment: top ? CrossAxisAlignment.start : CrossAxisAlignment.end, mainAxisSize: MainAxisSize.min, children: [
      if (fit.tall > 0) Padding(padding: EdgeInsets.only(right: fit.gap), child: c != null
        ? ChannelMark(c, size: math.min(fit.tall, top ? 66 : fit.title < 30 ? 80 : 144))
        : Container(
            width: fit.across, height: fit.tall, clipBehavior: Clip.antiAlias, decoration: BoxDecoration(borderRadius: BorderRadius.circular(top ? 6 : 10), boxShadow: const [BoxShadow(color: Color(0x73000000), blurRadius: 32, offset: Offset(0, 10))]),
            child: Pic(a.picture, width: fit.across))),
      Flexible(child: ConstrainedBox(constraints: BoxConstraints(maxWidth: top ? 440 : 700), child: words)),
    ]));
  }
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
