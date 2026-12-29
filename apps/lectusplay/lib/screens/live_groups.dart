import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/widgets.dart';

import '../data.dart';
import '../live_data.dart';
import '../look.dart';
import '../parts.dart';

/// A place in the first level of Live TV: a group, a smaller one inside it, or a category of the service.
class Place {
  const Place(this.name, {this.inside, this.count = 0, this.whole = ''});
  static const recent = Place('Recently watched'), categories = Place('Categories'), recordings = Place('Recordings');
  final String name;
  final LiveGroup? inside;
  final int count;

  /// "All sports": the group itself, first among its smaller ones.
  final String whole;
  bool get deep => inside != null || whole.isNotEmpty;
  @override
  bool operator ==(Object other) => other is Place && other.name == name && other.inside == inside && other.whole == whole;
  @override
  int get hashCode => Object.hash(name, inside, whole);

  Future<List<Channel>> channels(Library lib) async {
    if (inside case final g?) return (lib as LiveLibrary).inside(g);
    if (this == recent) return (lib as LiveLibrary).recent();
    return lib.channels(group: whole.isEmpty ? name : whole);
  }
}

/// The groups in the order of the TV, with what opens inside them.
class Places extends ChangeNotifier {
  Places(this.lib);
  final Library lib;
  final _inside = <Place, List<Place>>{};
  bool _watched = false, _gone = false;
  Place? open;

  List<Place> get all => [
    for (final p in [
      for (final (i, g) in lib.groups('live').indexed) ...[Place(g), if (i == 0 && _watched) Place.recent],
      if (_inside[Place.categories]?.isNotEmpty ?? false) Place.categories, if (!kIsWeb) Place.recordings,
    ]) ...[p, if (p == open) ...?_inside[p]],
  ];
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
    } catch (_) { /* the groups themselves are there */ }
  }

  void _tell() { if (!_gone) notifyListeners(); }
  @override
  void dispose() { _gone = true; super.dispose(); }
}

/// The list of the groups: a column on wide windows, inside a panel on the others.
class PlaceList extends StatelessWidget {
  const PlaceList(this.places, {super.key, required this.chosen, required this.onTap, this.row, this.scroll, this.k = 1, this.padding = EdgeInsets.zero});
  final Places places;
  final Place chosen;

  /// Where the keyboard is; null when it is elsewhere.
  final int? row;
  final ValueChanged<Place> onTap;
  final ScrollController? scroll;
  final double k;
  final EdgeInsets padding;
  static double step(double k) => (52 * k).clamp(48, 60).roundToDouble();

  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: places, builder: (_, _) {
    final all = places.all, high = step(k);
    return ListView.builder(controller: scroll, shrinkWrap: scroll == null, padding: padding, itemExtent: high, itemCount: all.length, itemBuilder: (_, i) {
      final p = all[i], here = i == row, on = p == chosen, white = here || on || !p.deep;
      return Padding(padding: const EdgeInsets.only(bottom: 4), child: Press(
        label: [p.name, if (p.count > 0) '${p.count} channels'].join(', '), chosen: on, onTap: () => onTap(p), radius: 14,
        child: Container(
          padding: EdgeInsets.only(left: p.deep ? 36 : 18, right: 14), decoration: BoxDecoration(color: here ? Hue.purple : on ? Hue.here : null, borderRadius: BorderRadius.circular(14)),
          child: Row(children: [
            Expanded(child: Text(p.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type((p.deep ? 17 : 20) * k.clamp(.9, 1.2), 600, white ? const Color(0xFFFFFFFF) : Hue.soft))),
            if (places.opens(p)) Ic(places.open == p ? 'down' : 'right', size: 18, color: here || on ? const Color(0xFFFFFFFF) : Hue.dim)
            else if (p.count > 0) Text('${p.count}', style: type(15, 500, here || on ? const Color(0xE6FFFFFF) : Hue.dim)),
          ]))));
    });
  });
}
