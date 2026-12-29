import 'dart:async';
import 'dart:math';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart' hide Step;

import '../data.dart';
import '../look.dart';
import '../parts.dart';

/// Asks for the PIN of the house. True once it was right, and at once when there is none or it was typed before.
Future<bool> askPin(BuildContext context) async {
  final lib = LibraryOf.read(context);
  return !lib.hasPin || lib.unlocked || await _open(context, PinPage(check: lib.unlock));
}

/// Chooses a new one, typed twice. True when it was kept.
Future<bool> makePin(BuildContext context) => _open(context, PinPage(keep: LibraryOf.read(context).setPin));

Future<bool> _open(BuildContext context, Widget page) async => await Navigator.of(context, rootNavigator: true).push(PageRouteBuilder<bool>(
  pageBuilder: (_, _, _) => page, transitionDuration: const Duration(milliseconds: 200), transitionsBuilder: (_, a, _, child) => FadeTransition(opacity: a, child: child))) ?? false;

/// Four dots. Fingers get a number pad, computers type on the keyboard.
class PinPage extends StatefulWidget {
  const PinPage({super.key, this.check, this.keep}) : assert((check == null) != (keep == null));
  final bool Function(String)? check;
  final void Function(String)? keep;
  @override
  State<PinPage> createState() => _PinState();
}

class _PinState extends State<PinPage> with SingleTickerProviderStateMixin {
  static const _keys = [
    LogicalKeyboardKey.digit0, LogicalKeyboardKey.digit1, LogicalKeyboardKey.digit2, LogicalKeyboardKey.digit3, LogicalKeyboardKey.digit4, LogicalKeyboardKey.digit5, LogicalKeyboardKey.digit6, LogicalKeyboardKey.digit7, LogicalKeyboardKey.digit8, LogicalKeyboardKey.digit9,
    LogicalKeyboardKey.numpad0, LogicalKeyboardKey.numpad1, LogicalKeyboardKey.numpad2, LogicalKeyboardKey.numpad3, LogicalKeyboardKey.numpad4, LogicalKeyboardKey.numpad5, LogicalKeyboardKey.numpad6, LogicalKeyboardKey.numpad7, LogicalKeyboardKey.numpad8, LogicalKeyboardKey.numpad9,
  ];
  late final no = AnimationController(vsync: this, duration: const Duration(milliseconds: 320));
  String typed = '', first = '', why = '';
  Timer? soon;

  @override
  void dispose() { soon?.cancel(); no.dispose(); super.dispose(); }

  void _digit(int d) {
    if (typed.length >= 4) return;
    setState(() { typed += '$d'; why = ''; });
    if (typed.length == 4) soon = Timer(const Duration(milliseconds: 150), _full); // so that the last dot is seen
  }

  void _erase() { if (typed.isNotEmpty && typed.length < 4) setState(() => typed = typed.substring(0, typed.length - 1)); }

  void _full() {
    final t = typed;
    if (widget.check?.call(t) ?? first == t) {
      widget.keep?.call(t);
      Navigator.pop(context, true);
      return;
    }
    final again = widget.keep != null && first.isEmpty;
    setState(() { typed = ''; first = again ? t : ''; why = again ? '' : widget.keep != null ? 'Those two were not the same.' : 'That is not it. Try again.'; });
    if (!again && !MediaQuery.disableAnimationsOf(context)) no.forward(from: 0);
  }

  KeyEventResult _key(FocusNode _, KeyEvent k) {
    final d = _keys.indexOf(k.logicalKey);
    if (k is KeyUpEvent || d < 0 && k.logicalKey != LogicalKeyboardKey.backspace) return KeyEventResult.ignored;
    d < 0 ? _erase() : k is KeyDownEvent ? _digit(d % 10) : null;
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) {
    final s = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), touch = FocusManager.instance.highlightMode == FocusHighlightMode.touch, row = touch && s.height < 560;
    final title = widget.check != null ? 'Enter your PIN' : first.isEmpty ? 'Choose a PIN' : 'Type it again', k = min(s.width / 1440, s.height / 900);
    final head = Column(mainAxisSize: MainAxisSize.min, children: [
      const Ic('padlock', size: 32), const SizedBox(height: 16),
      Semantics(header: true, child: FittedBox(fit: BoxFit.scaleDown, child: Text(title, maxLines: 1, style: type(s.shortestSide < 600 ? 32 : (52 * k).clamp(40.0, 80.0), 700, const Color(0xFFFFFFFF), null, -.5)))),
      const SizedBox(height: 26),
      Semantics(label: '${typed.length} of 4 digits', liveRegion: true, child: AnimatedBuilder(animation: no, builder: (_, dots) => Transform.translate(offset: Offset(sin(no.value * pi * 5) * 10 * (1 - no.value), 0), child: dots), child: Row(mainAxisSize: MainAxisSize.min, spacing: 18, children: [
        for (var i = 0; i < 4; i++) AnimatedContainer(duration: const Duration(milliseconds: 120), width: 18, height: 18, decoration: BoxDecoration(shape: BoxShape.circle, color: i < typed.length ? const Color(0xFFFFFFFF) : const Color(0x00FFFFFF), border: Border.all(color: const Color(0xFFFFFFFF), width: 2))),
      ]))),
      const SizedBox(height: 16),
      Semantics(liveRegion: true, child: Text(why.isNotEmpty ? why : touch ? '' : 'Type four digits', textAlign: TextAlign.center, style: type(16, 600, why.isEmpty ? Hue.soft : const Color(0xFFFFFFFF)))),
    ]);
    return Focus(autofocus: true, onKeyEvent: _key, child: Scaffold(body: Stack(fit: StackFit.expand, children: [
      Center(child: SingleChildScrollView(padding: EdgeInsets.fromLTRB(28 + pad.left, 16 + pad.top, 28 + pad.right, 16 + pad.bottom), child: row
        ? Row(mainAxisAlignment: MainAxisAlignment.center, children: [Flexible(child: head), const SizedBox(width: 64), _pad(min(70, (s.height - pad.vertical - 68) / 4))])
        : Column(mainAxisSize: MainAxisSize.min, children: [head, if (touch) ...[const SizedBox(height: 22), _pad(76)]]))),
      Positioned(left: 12 + pad.left, top: 12 + pad.top, child: Round('remove', 'Close', () => Navigator.pop(context, false), color: const Color(0x00000000))),
    ])));
  }

  Widget _pad(double size) {
    Widget key(int d) => Press(label: '$d', onTap: () => _digit(d), radius: size / 2, child: Container(width: size, height: size, alignment: Alignment.center, decoration: const BoxDecoration(color: Hue.glass, shape: BoxShape.circle), child: Text('$d', textScaler: TextScaler.noScaling, style: type(size * .4, 600))));
    return Column(mainAxisSize: MainAxisSize.min, spacing: size < 70 ? 10 : 14, children: [
      for (var r = 0; r < 3; r++) Row(mainAxisSize: MainAxisSize.min, spacing: size * .28, children: [for (var d = 1; d <= 3; d++) key(r * 3 + d)]),
      Row(mainAxisSize: MainAxisSize.min, spacing: size * .28, children: [SizedBox(width: size), key(0), Round('erase', 'Erase', _erase, size: size, inner: size * .36, color: const Color(0x00000000), named: false)]),
    ]);
  }
}
