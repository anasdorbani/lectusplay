import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

/// Scrolls a page whose rows come one after the other. What somebody looks at stays where it is, also when something comes in above it.
class Held extends ScrollController {
  @override
  ScrollPosition createScrollPosition(ScrollPhysics physics, ScrollContext context, ScrollPosition? oldPosition) => _HeldPosition(physics: physics, context: context, initialPixels: initialScrollOffset, keepScrollOffset: keepScrollOffset, oldPosition: oldPosition);

  /// Call it before the rows change. [now] says for each place in the list where its row will be, or null when it goes.
  void hold(int? Function(int was) now) {
    if (positions.length == 1 && position.hasPixels && position.pixels > 0) (position as _HeldPosition)._hold(now);
  }
}

class _HeldPosition extends ScrollPositionWithSingleContext {
  _HeldPosition({required super.physics, required super.context, super.initialPixels, super.keepScrollOffset, super.oldPosition});
  RenderSliverMultiBoxAdaptor? _list;
  int _row = 0, _tries = 0;
  double _from = 0; // so far below the upper edge it was

  void _hold(int? Function(int) now) {
    void look(RenderObject o) { if (o is RenderSliverMultiBoxAdaptor) { _list ??= o; } else if (_list == null) { o.visitChildren(look); } }
    _list = null;
    context.notificationContext?.findRenderObject()?.visitChildren(look);
    final l = _list;
    if (l == null) return;
    for (var c = l.firstChild; c != null; c = l.childAfter(c)) {
      final at = l.childScrollOffset(c), to = now(l.indexOf(c));
      // The first one that begins on the screen, or the one that fills it.
      if (at == null || to == null || at < pixels && at + c.size.height < pixels + viewportDimension * .5) continue;
      _row = to; _from = at - pixels; _tries = 0;
      WidgetsBinding.instance.addPostFrameCallback((_) => _list = null);
      return;
    }
    _list = null;
  }

  @override
  bool applyContentDimensions(double minScrollExtent, double maxScrollExtent) {
    final l = _list;
    // Not while the page goes somewhere by itself.
    if (l != null && _tries < 8 && activity is! DrivenScrollActivity) {
      var c = l.firstChild;
      while (c != null && l.indexOf(c) != _row) { c = l.childAfter(c); }
      // Too far away to be there yet: a step in its direction.
      final at = c == null ? null : l.childScrollOffset(c), far = l.firstChild != null && l.indexOf(l.firstChild!) > _row ? -400 : 400;
      final to = (at == null ? pixels + far : at - _from).clamp(minScrollExtent, maxScrollExtent).toDouble();
      _tries++;
      // Said no, the page is laid out again from there, before anything is drawn.
      if ((to - pixels).abs() > .5) { correctPixels(to); return false; }
    }
    return super.applyContentDimensions(minScrollExtent, maxScrollExtent);
  }
}
