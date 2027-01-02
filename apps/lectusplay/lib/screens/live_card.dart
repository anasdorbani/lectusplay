import 'dart:async';

import 'package:flutter/widgets.dart';

import '../data.dart';
import '../engine.dart' show deck;
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../record.dart';
import '../start.dart';
import '../tapes.dart';
import 'multi.dart';

/// Says that a programme begins, or that a recording needs the screen that is in use. Over every page; it goes by itself.
class LiveCard extends StatefulWidget {
  const LiveCard(this.pages, {super.key});
  final GlobalKey<NavigatorState> pages;
  @override
  State<LiveCard> createState() => _LiveCardState();
}

class _LiveCardState extends State<LiveCard> {
  Timer? _off;
  Plan? _seen;
  @override
  void dispose() { _off?.cancel(); super.dispose(); }

  Future<void> _watch(Plan p) async {
    plans.word.value = null;
    final n = widget.pages.currentState;
    if (n == null) return;
    n.popUntil((r) => r.isFirst);
    if (MultiScreen.closed case final closing?) await closing;
    if (n.mounted && n.overlay != null) await Go.play(n.overlay!.context, channel: p.channel);
  }

  /// Before somebody has come in it would lead past the PIN, and what is hidden from who watches is not named: a reminder of it is not shown, a recording says only that it is one.
  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: Listenable.merge([plans.word, tapes, deck, Start.came, LibraryOf.of(context)]), builder: (context, _) {
    final plays = deck.playing, need = plays == null || !Start.inside ? null : tapes.need(plays.channel?.id ?? plays.item?.id ?? '');
    final due = plans.word.value, named = due != null && plans.mayName(due.channel), p = due == null || !Start.inside || !named && !due.record || !due.record && !due.stop.isAfter(LibraryOf.read(context).now) ? null : due;
    if (!identical(p, _seen)) { _seen = p; _off?.cancel(); if (p != null) _off = Timer(const Duration(seconds: 40), () => plans.word.value = null); }
    final safe = MediaQuery.paddingOf(context), wide = MediaQuery.sizeOf(context).width;
    final now = p != null && p.running, title = p == null ? '' : !named ? (now ? 'A recording has started' : 'A recording starts in a minute') : !p.record ? p.start.isAfter(LibraryOf.read(context).now) ? '${p.title} starts at ${clock(p.start)}' : '${p.title} is starting' : now ? '${p.title} is being recorded' : '${p.title} will be recorded';
    final note = p == null ? '' : !p.record ? 'On ${p.channel.name}' : now ? 'Your TV service allows no other screen meanwhile.' : named ? 'On ${p.channel.name}, in a minute. It needs the screen you are using.' : 'It needs the screen you are using.';
    Widget button(String text, VoidCallback tap, {bool main = false}) => Press(label: text, onTap: tap, radius: 22, child: Container(height: 44, padding: const EdgeInsets.symmetric(horizontal: 18), decoration: BoxDecoration(color: main ? Hue.purple : Hue.glass, borderRadius: BorderRadius.circular(22)), child: Center(widthFactor: 1, child: Text(text, style: type(16, 600)))));
    return Align(alignment: Alignment.topRight, child: Padding(padding: EdgeInsets.fromLTRB(16, 16 + safe.top, 16 + safe.right, 0), child: AnimatedSwitcher(
      duration: const Duration(milliseconds: 220), child: need != null ? _card(ValueKey(need.id), wide, 'record', Hue.bad, 'A recording begins', need.words, [
        button('Stop watching', () { widget.pages.currentState?.popUntil((r) => r.isFirst); deck.close(); unawaited(tapes.chose(need, record: true)); }, main: true),
        button('Go on watching', () => unawaited(tapes.chose(need, record: false).catchError((_) {}))),
      ]) : p == null ? const SizedBox.shrink() : _card(ValueKey(p.id), wide, p.record ? 'record' : 'bell', p.record ? Hue.bad : Hue.lilac, title, note, [
        if (!p.record) ...[button('Watch', () => _watch(p), main: true), button('Not now', () => plans.word.value = null)]
        else ...[button('OK', () => plans.word.value = null, main: true), if (named && plans.canRecord) button(now ? 'Stop recording' : 'Don’t record', () { plans.word.value = null; plans.cancel(p); })],
      ]))));
  });

  Widget _card(Key key, double wide, String icon, Color ink, String title, String note, List<Widget> buttons) => Semantics(liveRegion: true, container: true, child: Container(
    key: key, width: wide < 480 ? wide - 32 : 420, padding: const EdgeInsets.all(18), decoration: BoxDecoration(color: const Color(0xF21C1626), borderRadius: BorderRadius.circular(24)),
    child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
      Row(children: [Ic(icon, size: 24, color: ink), const SizedBox(width: 14), Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(title, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(18, 700)), Text(note, maxLines: 4, overflow: TextOverflow.ellipsis, style: type(15, 500, Hue.soft)),
      ]))]), const SizedBox(height: 14),
      Wrap(spacing: 10, runSpacing: 8, children: buttons),
    ])));
}
