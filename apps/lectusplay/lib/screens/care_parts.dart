import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../care.dart';
import '../data.dart';
import '../go.dart';
import '../home_sync.dart';
import '../look.dart';
import '../parts.dart';
import 'devices.dart' show homeOf;
import 'services.dart';
import 'sign_in.dart' show Turning;

/// What the pages that look after LectusPlay Home share (lib/screens/care_*.dart). The calls are in lib/care.dart.

const careWhite = Color(0xFFFFFFFF), careClear = Color(0x00000000);

String careWhy(Object e) => e is NoHome ? e.words : whyNot(e);

/// Opens a page one step further in: beside the subjects of Settings when it stands there on a wide window, else as a page of its own.
class Further extends InheritedWidget {
  const Further({super.key, required this.open, required this.shut, required super.child});
  final void Function(String title, Widget page, Widget? button) open;
  final VoidCallback shut;
  @override
  bool updateShouldNotify(Further old) => false;

  static void to(BuildContext context, String title, Widget page, {Widget? button}) {
    final f = context.getInheritedWidgetOfExactType<Further>();
    f != null ? f.open(title, page, button) : Go.to(context, Plain(title, button: button, children: [page]));
  }
  static bool here(BuildContext context) => context.getInheritedWidgetOfExactType<Further>() != null;
  static void back(BuildContext context) { final f = context.getInheritedWidgetOfExactType<Further>(); f != null ? f.shut() : Go.back(context); }
}

/// Asks Home, shows a turning sign meanwhile and why it did not work, and asks again: after [does], and with [every] by itself.
class CarePane<T> extends StatefulWidget {
  const CarePane({super.key, required this.ask, required this.build, this.every});
  final Future<T> Function(Care care) ask;
  final Duration? every;
  final Widget Function(BuildContext context, T data, CareNow now) build;
  @override
  State<CarePane<T>> createState() => _CarePaneState<T>();
}

/// What a page can do with the calls.
abstract interface class CareNow {
  Care get care;

  /// Something is on its way.
  bool get busy;
  Future<void> again();

  /// Does something, says why it did not work, and asks again. True when it worked.
  Future<bool> does(Future<void> Function(Care care) what, {String done = ''});
}

class _CarePaneState<T> extends State<CarePane<T>> implements CareNow {
  @override
  late final Care care = Care(homeOf(LibraryOf.read(context)));
  @override
  bool busy = false;
  T? data;
  Object? wrong;
  Timer? timer;
  int asked = 0;

  @override
  void initState() {
    super.initState();
    again();
    if (widget.every case final d?) timer = Timer.periodic(d, (_) { if (!busy) again(); });
  }
  @override
  void dispose() { timer?.cancel(); super.dispose(); }

  @override
  Future<void> again() async {
    final n = ++asked;
    try {
      final d = await widget.ask(care);
      if (mounted && n == asked) setState(() { data = d; wrong = null; });
    } catch (e) { if (mounted && n == asked) setState(() => wrong = e); }
  }

  @override
  Future<bool> does(Future<void> Function(Care care) what, {String done = ''}) async {
    if (busy) return false;
    setState(() => busy = true);
    var ok = true;
    try { await what(care); if (done.isNotEmpty && mounted) say(context, done); } catch (e) { ok = false; if (mounted) say(context, careWhy(e)); }
    if (!mounted) return ok;
    await again();
    if (mounted) setState(() => busy = false);
    return ok;
  }

  @override
  Widget build(BuildContext context) {
    if (data case final d?) return widget.build(context, d, this);
    if (wrong == null) return const Padding(padding: EdgeInsets.only(top: 60), child: Center(child: Turning()));
    final e = wrong!, old = e is NoHome && e.code == 'path';
    return Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Words(careWhy(e)), if (!old) ...[const SizedBox(height: 18), Pill('Try again', () { setState(() => wrong = null); again(); })],
    ]));
  }
}

/// The sides of every page here.
class Inside extends StatelessWidget {
  const Inside(this.children, {super.key, this.gap = 0});
  final List<Widget> children;
  final double gap;
  @override
  Widget build(BuildContext context) => Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: gap, children: children));
}

/// A sentence, and the large one that says how things stand.
class Words extends StatelessWidget {
  const Words(this.text, {super.key, this.big = false, this.dim = false});
  final String text;
  final bool big, dim;
  @override
  Widget build(BuildContext context) => Text(text, style: big ? type(22, 700, careWhite, 29, -.2) : type(16, 500, dim ? Hue.dim : Hue.soft, 23));
}

/// The name over a few rows.
class Over extends StatelessWidget {
  const Over(this.text, {super.key, this.above = 28, this.end});
  final String text;
  final double above;
  final Widget? end;
  @override
  Widget build(BuildContext context) => Padding(padding: EdgeInsets.only(top: above, bottom: 6), child: Row(children: [
    Expanded(child: Semantics(header: true, child: Text(text, style: type(16, 600, Hue.soft)))), ?end]));
}

/// A row that leads one step further: its value, a dot when it has a state, and an arrow.
class On extends StatelessWidget {
  const On(this.icon, this.name, this.onTap, {super.key, this.value = '', this.health});
  final String icon, name, value;
  final Health? health;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) => Line(icon, name, value: value, onTap: onTap, end: Row(mainAxisSize: MainAxisSize.min, spacing: 12, children: [if (health case final h?) Dot(h), const Ic('right', size: 20, color: Hue.dim)]));
}

/// A row with a second line under its name, and one thing at the right that can be pressed by itself.
class Two extends StatelessWidget {
  const Two(this.lead, this.name, this.under, {super.key, this.end, this.button, this.onTap, this.bad = false});
  final Widget lead;
  final String name, under;
  final Widget? end, button;
  final bool bad;
  final VoidCallback? onTap;
  @override
  Widget build(BuildContext context) => Row(children: [
    Expanded(child: Press(label: under.isEmpty ? name : '$name, $under', onTap: onTap, radius: 12, child: Container(constraints: const BoxConstraints(minHeight: 64), padding: const EdgeInsets.symmetric(vertical: 8), child: Row(children: [
      lead, const SizedBox(width: 16),
      Expanded(child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, spacing: 2, children: [
        Text(name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(17, 600, careWhite, 22)),
        if (under.isNotEmpty) Text(under, maxLines: 3, overflow: TextOverflow.ellipsis, style: type(15, 500, bad ? Hue.wait : Hue.soft, 20)),
      ])),
      if (end != null) Padding(padding: const EdgeInsets.only(left: 12), child: end),
    ])))),
    if (button != null) Padding(padding: const EdgeInsets.only(left: 8), child: button),
  ]);
}

/// A tick in front of a row.
class Tick extends StatelessWidget {
  const Tick(this.on, {super.key});
  final bool on;
  @override
  Widget build(BuildContext context) => Container(width: 26, height: 26, alignment: Alignment.center,
    decoration: BoxDecoration(shape: BoxShape.circle, color: on ? Hue.purple : null, border: on ? null : Border.all(color: const Color(0xFF5A5068), width: 2)), child: on ? const Ic('check', size: 16, color: Hue.on) : null);
}

/// One of several that can be on at the same time.
Widget ticked(String text, bool on, VoidCallback? onTap) => Semantics(checked: on, child: Line(null, text, lead: Tick(on), onTap: onTap));

/// Something to copy: a link, a key, an address.
class ToCopy extends StatelessWidget {
  const ToCopy(this.text, {super.key, this.what = 'Copy'});
  final String text, what;
  @override
  Widget build(BuildContext context) => Container(padding: const EdgeInsets.fromLTRB(16, 6, 6, 6), decoration: BoxDecoration(color: Hue.field, borderRadius: BorderRadius.circular(14)), child: Row(children: [
    Expanded(child: Padding(padding: const EdgeInsets.symmetric(vertical: 8), child: SelectableText(text, style: type(15, 500, Hue.bright, 21)))), const SizedBox(width: 8),
    Round('copy', what, () => copy(context, text), inner: 20, color: careClear),
  ]));
}
void copy(BuildContext context, String text) { unawaited(Clipboard.setData(ClipboardData(text: text)).catchError((_) {})); say(context, 'Copied'); }

/// Asks before something is changed, with a button for each answer in its own words.
Future<bool> askFirst(BuildContext context, String title, String text, String yes, {String no = 'Leave it'}) async => await panel<bool>(context, title, (c) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
  Words(text), const SizedBox(height: 26), primary(yes, () => Navigator.pop(c, true), icon: null), const SizedBox(height: 6), Quiet(no, () => Navigator.pop(c, false))])) ?? false;

// ---- in words

const _days = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];
const _months = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
String shortDay(DateTime t) => _days[t.weekday - 1].substring(0, 3);

/// "Today", "Yesterday", "Tomorrow", "Monday, 28 December".
String dayWords(DateTime t, DateTime now) {
  final n = DateTime.utc(now.year, now.month, now.day).difference(DateTime.utc(t.year, t.month, t.day)).inDays;
  return switch (n) { 0 => 'Today', 1 => 'Yesterday', -1 => 'Tomorrow', _ => '${_days[t.weekday - 1]}, ${t.day} ${_months[t.month - 1]}${t.year == now.year || n.abs() < 60 ? '' : ' ${t.year}'}' };
}
String whenWords(DateTime t, DateTime now) => '${dayWords(t, now)}, ${clock(t)}';

/// "today", "Monday, 28 December": in the middle of a sentence.
String inside(String words) => const {'Today', 'Yesterday', 'Tomorrow'}.any(words.startsWith) ? words[0].toLowerCase() + words.substring(1) : words;

/// The same with "on" where it needs one: "yesterday", "on Monday, 28 December".
String onDay(String words) { final s = inside(words); return s == words ? 'on $s' : s; }

/// "40 minutes", "31 hours", "2½ hours".
String hoursWords(int minutes) => minutes < 60 ? '$minutes minute${minutes == 1 ? '' : 's'}' : minutes < 75 ? '1 hour' : '${hours(minutes)} hours';

/// The same for a small place: "2½".
String hours(int minutes) { final h = (minutes / 30).round(); return '${h > 1 ? h ~/ 2 : ''}${h.isOdd ? '½' : ''}'; }

String bytesWords(int n) {
  final tb = n / 1e12, gb = n / 1e9;
  String short(double x) => x >= 10 ? '${x.round()}' : x.toStringAsFixed(1).replaceFirst(RegExp(r'\.0$'), '');
  return tb >= 1 ? '${short(tb)} TB' : gb >= 1 ? '${short(gb)} GB' : '${(n / 1e6).ceil()} MB';
}
