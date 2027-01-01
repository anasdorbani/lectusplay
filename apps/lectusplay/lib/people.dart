import 'dart:math';

import 'data.dart';
import 'pin_hash.dart';

/// The admin is somebody who is not known here: a browser in which somebody else signed in has only them (lib/web/far.dart).
bool adminElsewhere = false;

/// Who watches here, and what is theirs. In the person's file the first one ('0') keeps the places they always had, so nothing changes for who watches alone:
/// saved, history, recent, searches, bells. Everybody after that has the same under "own" by their id.
mixin People on Library {
  /// The person's file, as it is read and written.
  Map<String, dynamic> get kept;
  void keep();

  /// Somebody else watches, or adult titles opened or closed: what is on the screens is made anew.
  void changed();

  /// More than anybody needs; a page stays quick with so many.
  static const most = 50, first = '0';
  static const _lists = {'saved', 'history', 'bells', 'rated'};
  bool _open = false;

  static const _one = {'id': first, 'name': 'Me', 'face': '', 'color': '', 'kids': false};
  List<Map<String, dynamic>> get _seen => (kept['people'] as List?)?.cast() ?? const [_one];
  List<Map<String, dynamic>> get _rows => ((kept['people'] ??= <dynamic>[<String, dynamic>{..._one}]) as List).cast();
  Person _person(Map<String, dynamic> m) => Person(admin: _admins.contains('${m['id']}'), id: '${m['id']}', name: m['name'] as String? ?? 'Me', face: m['face'] as String? ?? '', color: m['color'] as String? ?? '', kids: m['kids'] == true);

  /// Who is the admin: the one that is marked; nobody, then the first; two after two devices came together, then the smaller number.
  String get _admin {
    if (adminElsewhere) return '';
    final ids = [for (final m in _seen) '${m['id']}'], l = [for (final m in _seen) if (m['admin'] == true) '${m['id']}']..sort((a, b) => (int.tryParse(a) ?? 0).compareTo(int.tryParse(b) ?? 0));
    return l.firstOrNull ?? (ids.contains(first) ? first : ids.first);
  }

  /// All of them: Home may have more than the one that is marked.
  Set<String> get _admins => {_admin, if (!adminElsewhere) for (final id in kept['rules'] as List? ?? const []) '$id'};

  @override
  void handOver(String id) {
    if (id == _admin || !people.any((p) => p.id == id)) return;
    if (kept['pin'] != null) kept['pinOf'] ??= _admin; // it goes on belonging to who chose it
    for (final m in _rows) { m['admin'] = '${m['id']}' == id; }
    _open = false;
    keep(); changed(); notifyListeners();
  }

  /// One of saved, history, bells (by title), recent and searches (lists), of [who].
  dynamic ownOf(String who, String name) {
    final m = who == first ? kept : ((kept['own'] ??= <String, dynamic>{}) as Map<String, dynamic>).putIfAbsent(who, () => <String, dynamic>{}) as Map<String, dynamic>;
    return m[name] ??= _lists.contains(name) ? <String, dynamic>{} : <dynamic>[];
  }

  dynamic own(String name) => ownOf(me.id, name);

  /// The same of everybody, as far as they have it.
  Iterable<Map<String, dynamic>> everybodys(String name) => [for (final p in people) if ((p.id == first ? kept : (kept['own'] as Map?)?[p.id] as Map?)?[name] case final Map<String, dynamic> m) m];

  /// The first colour nobody has. Who has none written down has the one at their id, as in lib/faces.dart.
  String get _free {
    final c = personColors, had = {for (final p in people) c.isEmpty || c.contains(p.color) ? p.color : c[(int.tryParse(p.id) ?? 0) % c.length]};
    return c.where((x) => !had.contains(x)).firstOrNull ?? c.firstOrNull ?? '';
  }

  @override
  List<Person> get people => [for (final m in _seen) _person(m)];
  @override
  Person get me { final l = people; return l.where((p) => p.id == kept['who']).firstOrNull ?? l.first; }

  @override
  void become(String id) {
    if (!people.any((p) => p.id == id)) return;
    kept['who'] = id;
    _open = false;
    keep(); changed(); notifyListeners();
  }

  @override
  Person? savePerson(Person p) {
    final l = _rows, at = l.indexWhere((m) => '${m['id']}' == p.id), name = p.name.trim();
    if (at < 0 && l.length >= most) return null;
    // Never the next free number: two devices that join later would mix two people.
    var id = p.id;
    while (id.isEmpty || at < 0 && people.any((x) => x.id == id)) { id = '${Random.secure().nextInt(2147483647) + 1}'; }
    final m = <String, dynamic>{'id': id, 'name': name.isEmpty ? 'Me' : name, 'face': p.face, 'color': p.color.isNotEmpty || at >= 0 ? p.color : _free, 'kids': p.kids, 'admin': id == _admin};
    final was = at < 0 ? null : l[at]['name'];
    at < 0 ? l.add(m) : l[at] = m;
    // The name of an account that is kept here (lib/home_sync.dart) goes with the name of its person.
    if ((kept['logins'] as Map?)?[id] case final Map l when at >= 0 && l['name'] == was && name.isNotEmpty) l['name'] = name;
    if (p.kids && id == me.id) _open = false;
    keep(); changed(); notifyListeners();
    return _person(m);
  }

  @override
  void removePerson(String id) {
    final l = _rows;
    if (id == _admin || !l.any((m) => '${m['id']}' == id)) return;
    final mine = me.id == id;
    l.removeWhere((m) => '${m['id']}' == id);
    _noOld(id);
    _pins.remove(id);
    for (final k in const ['limits', 'logins', 'used', 'more']) { (kept[k] as Map?)?.remove(id); } // lib/limits.dart
    (kept['channels'] as Map?)?.removeWhere((k, _) => '$k'.split('|')[1] == id && !'$k'.startsWith('chan|')); // what they hid and grouped
    if (id == first) { for (final k in const ['saved', 'history', 'recent', 'searches', 'bells', 'rated', 'rows']) { kept.remove(k); } } else { (kept['own'] as Map?)?.remove(id); }
    if (mine) { kept['who'] = _admin; _open = false; }
    keep(); changed(); notifyListeners();
  }

  // ---- the PINs, as in docs/home.md: "pins" has {salt, hash} by person, and is sent to other devices as it is.
  // One from before was the PIN of the house and is the admin's. It stays under "pin" and "salt", which are never sent, until it was typed once.

  Map<String, dynamic> get _pins => (kept['pins'] ??= <String, dynamic>{}) as Map<String, dynamic>;
  Map<String, dynamic>? _pin(String who) => _pins[who] as Map<String, dynamic>? ?? ((kept['pin'] as String? ?? '').isNotEmpty && who == (kept['pinOf'] ?? _admin) ? {'salt': kept['salt'], 'old': kept['pin']} : null);
  void _noOld(String who) { if (who == (kept['pinOf'] ?? _admin)) kept..remove('pin')..remove('salt')..remove('pinOf'); }

  /// For the sync: a PIN as it is sent, null when there is none. One from before is not sent until it was typed here.
  Map<String, dynamic>? pinRecord(String who) => _pins[who] as Map<String, dynamic>?;
  void takePin(String who, Map<String, dynamic>? record) {
    _noOld(who);
    if (record == null) { _pins.remove(who); } else { _pins[who] = {'salt': record['salt'], 'hash': record['hash']}; }
    if (who == _admin) _open = false;
    keep(); changed(); notifyListeners();
  }

  @override
  bool pinOf(String who) => _pin(who) != null;
  @override
  bool pinIs(String who, String digits) {
    final m = _pin(who);
    if (m == null || !pinRight(m, digits)) return false;
    if (m['old'] != null) { _noOld(who); _pins[who] = hashPin(digits); keep(); notifyListeners(); }
    return true;
  }

  @override
  void setPinOf(String who, String? digits) {
    if (!people.any((p) => p.id == who)) return;
    _noOld(who);
    if (digits == null) { _pins.remove(who); } else { _pins[who] = hashPin(digits); }
    if (who == _admin) _open = digits != null;
    keep(); changed(); notifyListeners();
  }

  @override
  bool get hasPin => pinOf(_admin);
  @override
  bool get unlocked => _open;
  @override
  bool unlock(String digits) {
    if (!pinIs(_admin, digits) && !(me.admin && pinIs(me.id, digits))) return false;
    if (!_open) { _open = true; changed(); notifyListeners(); }
    return true;
  }

  /// The PIN is asked for again.
  void lock() => _open = false;

  @override
  void setPin(String? digits) => setPinOf(_admin, digits);

  /// Adult titles are shown: somebody wanted them, the PIN was typed, and no Kids profile is on.
  bool get adult => _open && hasPin && !me.kids && choice('adult', 'false') == 'true';

  // ----

  List<dynamic> get _searches => own('searches') as List<dynamic>;
  @override
  List<String> get searches => _searches.cast<String>().toList();
  @override
  void searched(String text) {
    final t = text.trim();
    if (t.isEmpty) return;
    final l = _searches..removeWhere((x) => (x as String).toLowerCase() == t.toLowerCase())..insert(0, t);
    if (l.length > 10) l.removeRange(10, l.length);
    keep(); notifyListeners();
  }
  @override
  void forgetSearches() { _searches.clear(); keep(); notifyListeners(); }
}
