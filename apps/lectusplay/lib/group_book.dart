import 'dart:convert';

import 'data.dart';

/// How this person put the groups of Live TV: their order, names of one's own, and those that are left out. Kept with the choices of the device. Two with the same name are shown as one.
class GroupBook {
  const GroupBook(this.lib, {this.inside = false});
  final Library lib;

  /// About the categories of the service, and not about the groups above them. Those are hidden with their channels, so nothing is left out here.
  final bool inside;
  String get _key => inside ? 'cats' : 'groups';
  List<String> _list(String key) => [for (final g in lib.choice(key, '').split('\n')) if (g.isNotEmpty) g];

  Set<String> get off => inside ? const {} : _list('${_key}off').toSet();
  Map<String, String> get names { try { return (jsonDecode(lib.choice('${_key}names', '{}')) as Map).cast<String, String>(); } catch (_) { return const {}; } }
  bool get changed => [_key, '${_key}off', '${_key}names'].any((k) => !const ['', '{}'].contains(lib.choice(k, '')));

  void put(List<String> order) => lib.choose(_key, order.join('\n'));
  void turn(String g, bool show) => lib.choose('${_key}off', (show ? ({...off}..remove(g)) : {...off, g}).join('\n'));

  /// Nothing, or what the service says, is its name again.
  void rename(String g, String to) { final l = {...names}, n = to.trim(); n.isEmpty || n == g ? l.remove(g) : l[g] = n; lib.choose('${_key}names', jsonEncode(l)); }
  void clear() { for (final k in [_key, '${_key}off', '${_key}names']) { if (lib.choice(k, '').isNotEmpty) lib.choose(k, ''); } }

  /// In this person's order; those that are new stand behind the one that the service has before them.
  List<String> sorted(List<String> l) {
    final order = _list(_key);
    if (order.isEmpty) return l;
    final there = l.toSet(), known = [for (final g in order) if (there.contains(g)) g], had = known.toSet(), all = [...known];
    for (final (i, g) in l.indexed) { if (!had.contains(g)) all.insert((i == 0 ? -1 : all.indexOf(l[i - 1])) + 1, g); }
    return all;
  }

  /// What is shown, each with the names that the service has for it.
  Map<String, List<String>> shown(List<String> l) {
    final out = off, as = names, all = <String, List<String>>{};
    for (final g in sorted(l)) { if (!out.contains(g)) (all[as[g] ?? g] ??= []).add(g); }
    return all;
  }
}
