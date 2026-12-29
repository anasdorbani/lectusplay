import 'browse.dart';
import 'data.dart';

/// "16 January", with the year when it is another one.
String dayOf(DateTime t, DateTime now) => '${t.day} ${const ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'][t.month - 1]}${t.year == now.year || t.difference(now).inDays < 200 && t.isAfter(now) ? '' : ' ${t.year}'}';

/// The titles of an [Ask], fetched as they are needed.
class Feed {
  Feed(this.lib, this.kind, this.ask, this.changed);
  final Library lib;
  final Kind kind;
  final Ask ask;
  final void Function() changed;
  final items = <Item>[];
  int _at = 0;
  bool busy = false, end = false, gone = false;
  static const _step = 40;
  Future<void> more() async {
    if (busy || end || gone) return;
    busy = true;
    try {
      final p = await lib.pages.page(kind, ask, from: _at, count: _step), had = {for (final i in items) i.id};
      items.addAll(p.items.where((i) => had.add(i.id)));
      _at += p.items.length;
      end = p.items.length < _step || _at >= p.count;
    } catch (_) { end = true; }
    busy = false;
    if (!gone) changed();
  }
}
