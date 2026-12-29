import 'dart:math';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart' hide Step;

import '../data.dart';
import '../faces.dart';
import '../look.dart';
import '../parts.dart';
import '../start.dart';
import 'services.dart' show Toggle, thousands;
import 'sign_in.dart' show Turning;

/// The very first page: what the app is, and the two ways in.
class WelcomePage extends StatelessWidget {
  const WelcomePage({super.key, required this.onBegin, required this.onJoin});
  final VoidCallback onBegin, onJoin;
  static const _black = Color(0xFF000000);

  @override
  Widget build(BuildContext context) {
    final s = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), tall = s.width < s.height, phone = s.shortestSide < 600;
    final k = min(s.width / 1440, s.height / 900), size = tall ? (phone ? 33.0 : 52.0) : (64 * k).clamp(36.0, 104.0), side = tall ? (phone ? 28.0 : 56.0) : max(28.0, s.width * .065);
    final height = tall ? 56.0 : (size * .95).clamp(50.0, 84.0), text = tall ? 17.0 : (size * .33).clamp(16.0, 30.0);
    final buttons = [
      Press(label: 'Get started', onTap: onBegin, radius: height / 2, child: _button('Get started', Hue.purple, height, text)),
      Press(label: 'Sign in to my home', onTap: onJoin, radius: height / 2, child: _button('Sign in to my home', Hue.glass, height, text)),
    ];
    // Large text, but never so large that a word breaks or the title leaves a low window.
    final scaler = MediaQuery.textScalerOf(context).clamp(maxScaleFactor: max(1, tall ? (min(s.width, 520 + side + 28) - side - 28) / (size * 7) : s.height < 480 ? 1.2 : 1.6));
    // Upright, the wall is as high as it can be seen; a wide window is covered by it.
    final wall = tall ? s.height * .76 : max(s.height, s.width * 9 / 16);
    return Scaffold(backgroundColor: _black, body: Stack(fit: StackFit.expand, children: [
      ExcludeSemantics(child: Align(alignment: Alignment.topRight, child: ClipRect(child: SizedBox(width: s.width, height: tall ? wall : s.height, child: OverflowBox(
        alignment: tall ? const Alignment(.3, -1) : Alignment.centerRight, maxWidth: double.infinity, maxHeight: double.infinity,
        child: Opacity(opacity: .75, child: Image.asset('assets/start/wall.webp', height: wall, width: wall * 16 / 9, fit: BoxFit.fill, filterQuality: FilterQuality.medium))))))),
      if (tall) const Fade(LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter, colors: [Color(0x26000000), Color(0x59000000), _black], stops: [0, .4, .74]))
      else ...const [
        Fade(LinearGradient(colors: [_black, Color(0xDB000000), Color(0x1A000000)], stops: [.08, .34, .8])),
        Fade(LinearGradient(begin: Alignment.bottomCenter, end: Alignment.topCenter, colors: [_black, Color(0x00000000)], stops: [0, .4])),
      ],
      Align(alignment: Alignment.bottomLeft, child: SingleChildScrollView(
        reverse: true, padding: EdgeInsets.fromLTRB(side + pad.left, pad.top + 20, 28 + pad.right, tall ? max(54, pad.bottom + 28) : max(24, s.height * .13)),
        child: ConstrainedBox(constraints: BoxConstraints(maxWidth: tall ? 520 : double.infinity), child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: tall ? CrossAxisAlignment.stretch : CrossAxisAlignment.start, children: [
          Align(alignment: Alignment.centerLeft, child: Logo(height: tall ? size : size * .75)),
          SizedBox(height: tall ? 24 : size * .4),
          Semantics(header: true, child: Text(tall ? 'Everything you watch, in one place' : 'Everything you watch,\nin one place', textScaler: scaler, style: type(size, 700, const Color(0xFFFFFFFF), (size * 1.12).roundToDouble(), -.5))),
          SizedBox(height: tall ? 26 : size * .55),
          if (tall) ...[buttons[0], const SizedBox(height: 14), buttons[1]] else Wrap(spacing: 14, runSpacing: 14, children: buttons),
        ])))),
    ]));
  }

  Widget _button(String name, Color color, double height, double text) => Container(
    constraints: BoxConstraints(minHeight: height), padding: EdgeInsets.symmetric(horizontal: text * 1.5, vertical: 8), decoration: BoxDecoration(color: color, borderRadius: BorderRadius.circular(height / 2)),
    child: Center(widthFactor: 1, heightFactor: 1, child: Text(name, textAlign: TextAlign.center, style: type(text, 600, color == Hue.purple ? Hue.on : const Color(0xFFFFFFFF)))));
}

/// "Who are you?", while the lists load. The line at the bottom says how far they are.
class PersonPage extends StatefulWidget {
  const PersonPage({super.key, required this.me, required this.arriving, required this.ready, required this.onKeep, required this.onDone, required this.onLogin, this.picture, this.gone = false});
  final Person me;
  final Arriving arriving;

  /// There is something to watch.
  final bool ready;

  /// What is filled in so far, when the app goes away.
  final ValueChanged<Person> onKeep, onDone;

  /// Back to the login that did not work.
  final VoidCallback onLogin;

  /// Marks the picture that flies to Home, and [gone] while it does.
  final GlobalKey? picture;
  final bool gone;
  @override
  State<PersonPage> createState() => _PersonState();
}

class _PersonState extends State<PersonPage> {
  static const unnamed = 'Me';
  late final name = TextEditingController(text: widget.me.name == unnamed ? '' : widget.me.name);
  final field = FocusNode(), picks = FocusNode(debugLabel: 'pictures'), paints = FocusNode(debugLabel: 'colours');
  final row = ScrollController();
  String? picked, painted;
  String get face => picked ?? faceOf(widget.me);
  String get color => painted ?? colorOf(widget.me);
  late bool kids = widget.me.kids;
  bool missing = false, waiting = false;
  int columns = 6;

  /// From one colour to the next.
  double dot = 56;
  late final AppLifecycleListener life;

  @override
  void initState() {
    super.initState();
    life = AppLifecycleListener(onInactive: _keep, onHide: _keep);
    for (final n in [field, picks, paints]) { n.addListener(_draw); }
    WidgetsBinding.instance.addPostFrameCallback((_) => _see(Duration.zero));
  }

  @override
  void dispose() { life.dispose(); name.dispose(); field.dispose(); picks.dispose(); paints.dispose(); row.dispose(); super.dispose(); }

  void _draw() { if (mounted) setState(() {}); }
  String get _name => name.text.trim().isEmpty && kids ? 'Kids' : name.text.trim();
  Person get _me => widget.me.but(name: _name, face: face, color: color, kids: kids);
  void _keep() { if (_name.isNotEmpty && !waiting) widget.onKeep(_me); }

  void _start() {
    if (waiting) return;
    if (_name.isEmpty) { setState(() => missing = true); field.requestFocus(); return; }
    FocusScope.of(context).unfocus();
    setState(() => waiting = true);
    widget.onDone(_me);
  }

  /// The arrows choose a picture; from the first row up and the last row down they leave.
  KeyEventResult _arrows(FocusNode _, KeyEvent k) {
    if (k is KeyUpEvent) return KeyEventResult.ignored;
    final by = switch (k.logicalKey) { LogicalKeyboardKey.arrowLeft => -1, LogicalKeyboardKey.arrowRight => 1, LogicalKeyboardKey.arrowUp => -columns, LogicalKeyboardKey.arrowDown => columns, _ => 0 };
    final to = faces.indexOf(face) + by;
    if (by == 0) return KeyEventResult.ignored;
    if (to < 0 || to >= faces.length) {
      if (by == -columns) { paints.requestFocus(); return KeyEventResult.handled; }
      return by == columns ? KeyEventResult.ignored : KeyEventResult.handled;
    }
    setState(() => picked = faces[to]);
    return KeyEventResult.handled;
  }

  /// Along the colours; all the characters are repainted at once.
  KeyEventResult _along(FocusNode _, KeyEvent k) {
    if (k is KeyUpEvent) return KeyEventResult.ignored;
    switch (k.logicalKey) {
      case LogicalKeyboardKey.arrowUp: field.requestFocus();
      case LogicalKeyboardKey.arrowDown: picks.requestFocus();
      case LogicalKeyboardKey.arrowLeft || LogicalKeyboardKey.arrowRight:
        final to = colors.indexOf(color) + (k.logicalKey == LogicalKeyboardKey.arrowLeft ? -1 : 1);
        if (to >= 0 && to < colors.length) _paint(colors[to]);
      default: return KeyEventResult.ignored;
    }
    return KeyEventResult.handled;
  }

  void _paint(String c) { setState(() => painted = c); _see(const Duration(milliseconds: 200)); }

  /// The row runs off the edges of a phone: the chosen colour comes to its middle.
  void _see(Duration time) {
    if (!row.hasClients) return;
    final at = (dot * colors.indexOf(color) + dot / 2 - row.position.viewportDimension / 2 + (row.position.maxScrollExtent + row.position.viewportDimension - dot * colors.length) / 2).clamp(0.0, row.position.maxScrollExtent);
    time == Duration.zero || MediaQuery.disableAnimationsOf(context) ? row.jumpTo(at) : row.animateTo(at, duration: time, curve: Curves.easeOut);
  }

  KeyEventResult _down(FocusNode _, KeyEvent k) {
    if (k is! KeyDownEvent || k.logicalKey != LogicalKeyboardKey.arrowDown) return KeyEventResult.ignored;
    paints.requestFocus();
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) {
    final s = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), row = s.width > s.height && s.width >= 640, low = s.height < 480;
    final k = min(s.width / 1440, s.height / 900).clamp(.4, 1.7), side = pad.left + (row ? 90 * k : s.width < 600 ? 28.0 : 56.0);
    return Scaffold(body: Column(children: [
      Expanded(child: Center(child: SingleChildScrollView(
        keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag, padding: EdgeInsets.fromLTRB(side, pad.top + 16, side, 16),
        child: row ? _row(s, k, low) : _column(s, pad)))),
      Padding(padding: EdgeInsets.fromLTRB(side, 4, side, max(pad.bottom + 8, low ? 14 : row ? s.height * .045 : 30)), child: ListenableBuilder(listenable: widget.arriving, builder: (context, _) => _line(row && !low ? (16 * k).clamp(14.0, 24.0) : 14))),
    ]));
  }

  Widget _row(Size s, double k, bool low) {
    final big = 270 * k, size = (52 * k).clamp(26.0, 88.0), pick = (big * .36).clamp(44.0, 170.0);
    columns = 6;
    return Row(mainAxisAlignment: MainAxisAlignment.center, mainAxisSize: MainAxisSize.min, children: [
      _big(big), SizedBox(width: big * .35),
      Flexible(child: _form(size, pick, low, false)),
    ]);
  }

  Widget _column(Size s, EdgeInsets pad) {
    final phone = s.width < 600, wide = min(s.width - (phone ? 56 : 112), 480.0), room = s.height - pad.vertical - (phone ? 772 : 830);
    final big = phone ? (112 + room).clamp(0.0, 112.0) : (150 + room).clamp(0.0, 200.0);
    columns = phone ? 4 : 6;
    final pick = min(phone ? (s.height < 700 ? 60.0 : 68.0) : 66.0, (wide - (columns - 1) * 14) / columns);
    return Column(mainAxisSize: MainAxisSize.min, children: [
      if (big >= 60) ...[_big(big), const SizedBox(height: 22)],
      SizedBox(width: wide, child: _form(phone ? 34 : 42, pick, s.height < 700, true)),
    ]);
  }

  Widget _big(double size) => Opacity(key: widget.picture, opacity: widget.gone ? 0 : 1, child: AnimatedSwitcher(
    duration: Duration(milliseconds: MediaQuery.disableAnimationsOf(context) ? 0 : 180), child: Face(face, color: color, key: ValueKey(face), size: size)));

  Widget _form(double size, double pick, bool low, bool middle) {
    final gap = SizedBox(height: low ? 12 : size * .52), at = middle ? CrossAxisAlignment.center : CrossAxisAlignment.start, white = const Color(0xFFFFFFFF), space = pick * .2;
    final text = (size * .46).clamp(17.0, 40.0), small = (size * .36).clamp(16.0, 32.0), here = field.hasFocus, grid = columns * pick + (columns - 1) * space;
    final child = MergeSemantics(child: Semantics(toggled: kids, child: Press(label: 'For a child', onTap: waiting ? null : () => setState(() => kids = !kids), radius: 20, child: Padding(padding: const EdgeInsets.symmetric(vertical: 4), child: Row(mainAxisSize: MainAxisSize.min, children: [
        SizedBox(height: max(28, small * 1.5), child: FittedBox(child: Toggle(kids))), const SizedBox(width: 14), Flexible(child: Text('For a child', style: type(small, 600)))])))));
    final go = Press(label: 'Start watching', onTap: _start, radius: 60, child: Container(
        width: middle ? double.infinity : null, constraints: BoxConstraints(minHeight: max(50, size * 1.1)), padding: EdgeInsets.symmetric(horizontal: max(24, size * .72), vertical: 8), decoration: BoxDecoration(color: Hue.purple, borderRadius: BorderRadius.circular(60)),
        child: Row(mainAxisSize: MainAxisSize.min, mainAxisAlignment: MainAxisAlignment.center, children: [
          if (waiting && !widget.ready && widget.arriving.why == null) const Padding(padding: EdgeInsets.only(right: 12), child: Turning()),
          Flexible(child: Text('Start watching', textAlign: TextAlign.center, style: type((size * .4).clamp(17.0, 34.0), 600, Hue.on))),
        ])));
    return Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: at, children: [
      Semantics(header: true, child: FittedBox(fit: BoxFit.scaleDown, child: Text('Who are you?', maxLines: 1, style: type(size, 700, white, null, -.5)))),
      gap,
      Focus(canRequestFocus: false, skipTraversal: true, onKeyEvent: _down, child: Container(
        width: middle ? double.infinity : grid * .76, constraints: BoxConstraints(minHeight: max(48, size * 1.35)), alignment: Alignment.center, padding: EdgeInsets.symmetric(horizontal: max(20, text * .9)),
        decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(16), border: Border.all(width: 2, color: missing ? Hue.bad : here ? const Color(0xB3FFFFFF) : const Color(0x00FFFFFF))),
        child: Semantics(label: 'Your name', child: TextField(
          controller: name, focusNode: field, autofocus: _keys, enabled: !waiting, textCapitalization: TextCapitalization.words, textInputAction: TextInputAction.done, autofillHints: const [AutofillHints.givenName], inputFormatters: [LengthLimitingTextInputFormatter(20)],
          onChanged: (_) { if (missing) setState(() => missing = false); }, onSubmitted: (_) => _keys ? _start() : field.unfocus(),
          style: type(text, 600), decoration: InputDecoration.collapsed(hintText: 'Your name', hintStyle: type(text, 600, Hue.dim)))))),
      if (missing) Padding(padding: const EdgeInsets.only(top: 8), child: Semantics(liveRegion: true, child: Text('Type your name', style: type(14, 600, Hue.bad, 18)))),
      gap,
      _colors(middle ? 44 : pick * .5, grid, middle),
      gap,
      Focus(focusNode: picks, descendantsAreFocusable: false, onKeyEvent: _arrows, child: SizedBox(width: grid, child: Wrap(spacing: space, runSpacing: space, children: [
        for (final f in faces) RoundChoice(label: '${f[0].toUpperCase()}${f.substring(1)}', size: pick, chosen: f == face, high: picks.hasFocus && f == face, onTap: waiting ? null : () => setState(() => picked = f), child: (on) => Face(f, color: color, size: pick, on: on)),
      ]))),
      SizedBox(height: (low ? 14 : size * .6) - 4),
      // A phone on its side has room beside, not below.
      if (low && !middle) Wrap(spacing: 28, runSpacing: 10, crossAxisAlignment: WrapCrossAlignment.center, children: [child, go]) else ...[child, SizedBox(height: (low ? 14 : size * .6) - 4), go],
    ]);
  }

  /// In one line. Where it is too long it runs to both edges of the screen and scrolls.
  Widget _colors(double size, double grid, bool middle) {
    final d = min(size, 80.0), box = max(44.0, d), gap = middle ? 12.0 : max(4.0, d * 1.42 - box), all = dot = box + gap;
    Widget one(String c) => RoundChoice(label: c, size: d, chosen: c == color, high: paints.hasFocus && c == color, onTap: waiting ? null : () => _paint(c), child: (on) => Tint(c, size: d, on: on));
    final line = Row(mainAxisSize: MainAxisSize.min, children: [for (final c in colors) Padding(padding: EdgeInsets.symmetric(horizontal: gap / 2), child: one(c))]), width = MediaQuery.sizeOf(context).width;
    return Focus(focusNode: paints, descendantsAreFocusable: false, onKeyEvent: _along, child: middle
      ? SizedBox(height: box + 16, child: OverflowBox(minWidth: 0, maxWidth: width, child: SingleChildScrollView(controller: row, scrollDirection: Axis.horizontal, padding: EdgeInsets.symmetric(horizontal: 28 - gap / 2, vertical: 8), child: line)))
      : SizedBox(width: grid + gap, height: box, child: FittedBox(fit: BoxFit.scaleDown, alignment: Alignment.centerLeft, child: Transform.translate(offset: Offset(-gap / 2 - (box - d) / 2, 0), child: SizedBox(width: all * colors.length, child: line)))));
  }

  /// With a keyboard the cursor is in the field at once. A finger would only see the keys of the screen cover the pictures.
  static bool get _keys => defaultTargetPlatform != TargetPlatform.iOS && defaultTargetPlatform != TargetPlatform.android;

  Widget _line(double text) {
    final a = widget.arriving;
    if (a.why case final why?) {
      final words = Row(children: [
        const Ic('alert', size: 22, color: Hue.bad), const SizedBox(width: 12),
        Expanded(child: Semantics(liveRegion: true, child: Text(why, maxLines: 5, overflow: TextOverflow.ellipsis, textScaler: MediaQuery.textScalerOf(context).clamp(maxScaleFactor: 1.5), style: type(max(15, text), 600)))),
      ]);
      final buttons = Row(mainAxisSize: MainAxisSize.min, spacing: 8, children: [Pill('Try again', a.again), Round('pencil', 'Change login', widget.onLogin)]);
      return MediaQuery.sizeOf(context).width < 600 ? Column(crossAxisAlignment: CrossAxisAlignment.end, spacing: 8, children: [words, buttons]) : Row(spacing: 12, children: [Expanded(child: words), buttons]);
    }
    return Semantics(label: a.titles == 0 ? 'Loading' : '${thousands(a.titles)} titles', excludeSemantics: true, child: Row(children: [
      Expanded(child: TweenAnimationBuilder(tween: Tween(end: a.part), duration: const Duration(milliseconds: 400), curve: Curves.easeOut, builder: (_, part, _) => Far(part, height: 4))),
      if (a.titles > 0) Padding(padding: const EdgeInsets.only(left: 14), child: Text('${thousands(a.titles)} title${a.titles == 1 ? '' : 's'}', style: type(text, 600, Hue.soft))),
    ]));
  }
}
