import 'dart:async';

import 'package:flutter/widgets.dart';

import '../channels.dart';
import '../data.dart';
import '../engine.dart';
import '../look.dart';
import '../parts.dart';
import 'channel_own.dart';
import 'live_guide.dart';
import 'player_panel.dart';

/// How loud a channel is for everybody here, or with [past] when its earlier programmes begin.
Future<void> tune(BuildContext context, Library lib, Channel c, {bool past = false, Rect? beside}) async {
  final own = ownOf(lib)!, s = await own.said(c.id).catchError((_) => null);
  if (s == null || !context.mounted) return;
  await panel<void>(context, label: past ? 'When earlier programmes start' : 'Louder or quieter', beside: beside, build: (_) => TunePanel(lib, c, s, past: past));
}

String gainWords(int db) => db == 0 ? 'As it comes' : '${db > 0 ? '+' : '-'}${db.abs()} dB';

class TunePanel extends StatefulWidget {
  const TunePanel(this.lib, this.channel, this.said, {super.key, this.past = false});
  final Library lib;
  final Channel channel;
  final ChannelSaid said;
  final bool past;
  static const most = 12, longest = 30;
  @override
  State<TunePanel> createState() => _TunePanelState();
}

class _TunePanelState extends State<TunePanel> {
  late int gain = widget.said.gain, past = widget.said.past;
  Timer? wait;
  int get _at => widget.past ? past : gain;

  /// It is heard at once, and kept a moment later.
  void _to(int v) {
    final most = widget.past ? TunePanel.longest : TunePanel.most;
    setState(() { final n = v.clamp(-most, most); widget.past ? past = n : gain = n; });
    if (!widget.past && deck.playing?.channel?.id == widget.channel.id) deck.engine?.gain = gain;
    wait?.cancel();
    wait = Timer(const Duration(milliseconds: 600), _keep);
  }
  void _keep() {
    wait = null;
    final s = widget.said, kept = ownOf(widget.lib)!.say(widget.channel.id, name: s.name, guide: s.guide, shift: s.shift, gain: gain, past: past);
    mounted ? unawaited(did(context, kept)) : kept.ignore();
  }
  @override
  void dispose() { if (wait != null) { wait!.cancel(); scheduleMicrotask(_keep); } super.dispose(); }

  @override
  Widget build(BuildContext context) {
    final most = widget.past ? TunePanel.longest : TunePanel.most, step = widget.past ? 1 : 2;
    return SingleChildScrollView(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Padding(padding: const EdgeInsets.fromLTRB(14, 6, 14, 14), child: Row(children: [
        MarkOf(widget.channel, size: 46), const SizedBox(width: 16),
        Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Semantics(header: true, child: Text(widget.past ? 'When earlier programmes start' : 'Louder or quieter', maxLines: 2, style: type(20, 700))),
          Text(widget.channel.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 500, Hue.soft)),
        ])), const SizedBox(width: 12), house,
      ])),
      ExcludeSemantics(child: Padding(padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10), child: SizedBox(height: 20, child: TweenAnimationBuilder(tween: Tween(end: _at / most), duration: MediaQuery.disableAnimationsOf(context) ? Duration.zero : const Duration(milliseconds: 160), curve: Curves.easeOut,
        builder: (_, v, _) => CustomPaint(painter: _Level(v)))))),
      SideShift(widget.past ? 'Start' : 'Sound', widget.past ? pastWords(past) : gainWords(gain), (by) => _to(_at + by * step), wide: 128),
      if (_at != 0) Press(label: widget.past ? 'As the guide says' : 'As it comes', onTap: () => _to(0), radius: 16, child: Container(constraints: const BoxConstraints(minHeight: 50), padding: const EdgeInsets.symmetric(horizontal: 14), alignment: Alignment.centerLeft,
        child: Text(widget.past ? 'As the guide says' : 'As it comes', style: type(17, 600)))),
    ]));
  }
}

/// From the middle to one side.
class _Level extends CustomPainter {
  const _Level(this.at);
  final double at;
  @override
  void paint(Canvas canvas, Size s) {
    final y = s.height / 2, half = s.width / 2, x = half + half * at;
    void line(double a, double b, Color c) => canvas.drawLine(Offset(a, y), Offset(b, y), Paint()..color = c..strokeWidth = 4..strokeCap = StrokeCap.round);
    line(2, s.width - 2, const Color(0x3DFFFFFF));
    line(half, x, Hue.lilac);
    canvas.drawLine(Offset(half, y - 8), Offset(half, y + 8), Paint()..color = Hue.soft..strokeWidth = 2);
    canvas.drawCircle(Offset(x.clamp(10, s.width - 10), y), 10, Paint()..color = const Color(0xFFFFFFFF));
  }
  @override
  bool shouldRepaint(_Level old) => old.at != at;
}
