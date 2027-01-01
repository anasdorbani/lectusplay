import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/widgets.dart';

import '../channels.dart';
import '../data.dart';
import '../live_data.dart';
import '../look.dart';
import '../parts.dart';
import 'channel_own.dart' show myFace, ownOf;
import 'matches.dart' show matchesOf;
import '../tapes.dart';

/// A place in the first level of Live TV: a group, a smaller one inside it, or a category of the service.
class Place {
  const Place(this.name, {this.inside, this.count = 0, this.whole = '', this.own = '', this.door = false});
  static const recent = Place('Recently watched'), categories = Place('Categories'), recordings = Place('Recordings', door: true), sport = Place('Sport today', door: true), newGroup = Place('New group', door: true), hidden = Place('Hidden', door: true);
  final String name;
  final LiveGroup? inside;
  final int count;

  /// "All sports": the group itself, first among its smaller ones.
  final String whole;

  /// The id of a group of one's own.
  final String own;

  bool get view => isView(own);

  /// Opens a page of its own.
  final bool door;
  bool get deep => inside != null || whole.isNotEmpty;
  @override
  bool operator ==(Object other) => other is Place && other.inside == inside && other.whole == whole && other.own == own && other.door == door && (own.isNotEmpty || other.name == name);
  @override
  int get hashCode => Object.hash(own.isEmpty ? name : '', inside, whole, own, door);

  Future<List<Channel>> channels(Library lib) async {
    if (inside case final g?) return (lib as LiveLibrary).inside(g);
    if (own.isNotEmpty) return ownOf(lib)!.ownChannels(own);
    if (this == recent) return (lib as LiveLibrary).recent();
    return lib.channels(group: whole.isEmpty ? name : whole);
  }
}

/// The groups of the service as this person put them; those that are new stand where the service has them, and favourites and all channels stay at the top.
List<String> groupsInOrder(Library lib) {
  final l = lib.groups('live'), order = [for (final g in lib.choice('groups', '').split('\n')) if (g.isNotEmpty) g];
  if (order.isEmpty || l.length < 4) return l;
  final rest = l.sublist(2), known = [for (final g in order) if (rest.contains(g)) g];
  final all = [...known];
  for (final (i, g) in rest.indexed) { if (!known.contains(g)) { final before = i == 0 ? -1 : all.indexOf(rest[i - 1]); all.insert(before + 1, g); } }
  return [...l.take(2), ...all];
}

/// The groups in the order of the TV, with what opens inside them.
class Places extends ChangeNotifier {
  Places(this.lib);
  final Library lib;
  final _inside = <Place, List<Place>>{};
  bool _watched = false, _sport = false, _gone = false;
  Place? open;

  /// What is one's own stands first.
  List<Place> get all {
    final own = ownOf(lib);
    return [
      for (final p in [
        for (final (i, g) in groupsInOrder(lib).indexed) ...[Place(g), if (i == 0) ...[if (_watched) Place.recent, if (own != null) ...[for (final x in own.ownGroups) Place(x.name, own: x.id), Place.newGroup]]],
        if (_inside[Place.categories]?.isNotEmpty ?? false) Place.categories, if (_sport) Place.sport, if (!kIsWeb || tapes.on) Place.recordings,
        if (own != null && own.hiddenCount > 0) Place.hidden,
      ]) ...[p, if (p == open) ...?_inside[p]],
    ];
  }

  /// A thin line stands over this one: here begin the service's own groups, and at the end what is hidden.
  bool lined(List<Place> all, int i) => all[i] == Place.hidden || i > 0 && all[i - 1] == Place.newGroup;
  bool mine(List<Place> all, int i) => all[i].own.isNotEmpty || ownOf(lib) != null && (i == 0 || all[i] == Place.recent);
  bool opens(Place p) => !p.deep && (_inside[p]?.isNotEmpty ?? false);
  void turn(Place p) { open = open == p ? null : p; notifyListeners(); }

  /// Shows where [p] is.
  void reveal(Place p) { if (p.deep) open = _inside.entries.where((e) => e.value.contains(p)).firstOrNull?.key ?? open; }

  /// What is inside is asked for when the groups are first seen, and again after an update.
  Future<void> load() async {
    final l = lib;
    if (l is! LiveLibrary) return;
    final live = l as LiveLibrary;
    try {
      _watched = (await live.recent()).isNotEmpty;
      _inside[Place.categories] = [for (final g in await live.categories()) Place(g.name, inside: g, count: g.count)];
      _tell();
      for (final g in lib.groups('live').skip(2)) {
        final s = await live.smaller(g);
        _inside[Place(g)] = s.length < 2 ? const [] : [Place('All ${g.toLowerCase()}', whole: g, count: s.fold(0, (a, x) => a + x.count)), for (final x in s) Place(x.name, inside: x, count: x.count)];
        _tell();
      }
      if (matchesOf(lib) case final s?) { final t = lib.now, end = DateTime(t.year, t.month, t.day + 1, 5); _sport = (await s.matches()).any((m) => m.start == null || m.start!.isBefore(end)); _tell(); }
    } catch (_) { /* the groups themselves are there */ }
  }

  void _tell() { if (!_gone) notifyListeners(); }
  @override
  void dispose() { _gone = true; super.dispose(); }
}

/// The list of the groups: a column on wide windows, inside a panel on the others.
class PlaceList extends StatelessWidget {
  const PlaceList(this.places, {super.key, required this.chosen, required this.onTap, this.row, this.scroll, this.hold, this.k = 1, this.padding = EdgeInsets.zero});
  final Places places;
  final Place chosen;

  /// Where the keyboard is; null when it is elsewhere.
  final int? row;
  final ValueChanged<Place> onTap;

  /// Held, or pressed with the other button.
  final ValueChanged<Place>? hold;
  final ScrollController? scroll;
  final double k;
  final EdgeInsets padding;
  static double step(double k) => (52 * k).clamp(48, 60).roundToDouble();
  static const _line = 17.0;

  /// Where row [i] begins.
  static double top(Places places, int i, double k) { final all = places.all; return i * step(k) + _line * [for (var n = 0; n < i; n++) if (places.lined(all, n)) n].length; }

  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: places, builder: (_, _) {
    final all = places.all, high = step(k);
    return ListView.builder(controller: scroll, shrinkWrap: scroll == null, padding: padding, itemExtentBuilder: (i, _) => i >= all.length ? null : high + (places.lined(all, i) ? _line : 0), itemCount: all.length, itemBuilder: (_, i) {
      final p = all[i], here = i == row, on = p == chosen, white = here || on || !p.deep, lined = places.lined(all, i);
      final icon = p == Place.newGroup ? 'plus' : p == Place.hidden ? 'eye_off' : p.view ? 'grid' : null, count = p == Place.hidden ? ownOf(places.lib)!.hiddenCount : p.count;
      final row_ = Padding(padding: const EdgeInsets.only(bottom: 4), child: Press(
        label: [p.name, if (count > 0) p == Place.hidden ? '$count' : '$count channels'].join(', '), chosen: on, onTap: () => onTap(p), hold: hold == null ? null : () => hold!(p), radius: 14,
        child: Container(
          padding: EdgeInsets.only(left: p.deep ? 36 : 18, right: 14), decoration: BoxDecoration(color: here ? Hue.purple : on ? Hue.here : null, borderRadius: BorderRadius.circular(14)),
          child: Row(children: [
            if (icon != null) Padding(padding: const EdgeInsets.only(right: 14), child: Ic(icon, size: 20, color: here ? const Color(0xFFFFFFFF) : Hue.soft)),
            Expanded(child: Text(p.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type((p.deep ? 17 : 20) * k.clamp(.9, 1.2), 600, white ? const Color(0xFFFFFFFF) : Hue.soft))),
            if (places.opens(p)) Ic(places.open == p ? 'down' : 'right', size: 18, color: here || on ? const Color(0xFFFFFFFF) : Hue.dim)
            else if (places.mine(all, i)) myFace(places.lib, 24)
            else if (count > 0) Text('$count', style: type(15, 500, here || on ? const Color(0xE6FFFFFF) : Hue.dim)),
          ]))));
      return !lined ? row_ : Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [Container(height: 1, margin: const EdgeInsets.fromLTRB(18, 6, 14, _line - 7), color: Hue.rule), Expanded(child: row_)]);
    });
  });
}
